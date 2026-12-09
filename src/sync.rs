use std::{
    cell::RefCell,
    error::Error,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    config::{Config, ConfigError, ConfigRevision, ConfigTransaction},
    controller::LightingController,
    hotkey::{self, HotkeyEvent},
    hotkey_lock::{FnSyncState, HotkeyLock},
    lighting::LightingState,
    paths,
};

pub fn run() -> Result<(), Box<dyn Error>> {
    let path = paths::config_file()?;
    let stop = StopRequest::new(path.with_file_name("sync.stop"));
    let Some(_instance) = HotkeyLock::try_acquire_background()? else {
        return Ok(());
    };
    let hotkey_lock = loop {
        if stop.requested() {
            return Ok(());
        }
        if let Some(lock) = HotkeyLock::try_acquire()? {
            break lock;
        }
        thread::sleep(Duration::from_millis(250));
    };
    listen(&path, &stop, &hotkey_lock);
    Ok(())
}

pub struct WindowListener(Arc<AtomicBool>);

impl WindowListener {
    pub fn start(path: &Path) -> std::io::Result<Option<Self>> {
        let Some(lock) = HotkeyLock::try_acquire()? else {
            return Ok(None);
        };
        let path = path.to_owned();
        let stop = StopRequest::new(path.with_file_name("sync.stop"));
        let listener = Self(stop.closed.clone());
        thread::Builder::new()
            .name("loq-window-sync".into())
            .spawn(move || listen(&path, &stop, &lock))?;
        Ok(Some(listener))
    }
}

impl Drop for WindowListener {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

struct StopRequest {
    path: PathBuf,
    initial: Option<ConfigRevision>,
    closed: Arc<AtomicBool>,
}

impl StopRequest {
    fn new(path: PathBuf) -> Self {
        Self {
            closed: Arc::default(),
            initial: ConfigRevision::read(&path).ok(),
            path,
        }
    }

    fn requested(&self) -> bool {
        self.closed.load(Ordering::Acquire) || ConfigRevision::read(&self.path).ok() != self.initial
    }
}

fn listen(path: &Path, stop: &StopRequest, lock: &HotkeyLock) {
    let controller = RefCell::new(LightingController::connect());
    synchronize(
        path,
        stop,
        |state| {
            let mut controller = controller.borrow_mut();
            if !controller.is_connected()
                && controller.reconnect()
                && controller.keyboard_active() != Ok(true)
            {
                return Err("Keyboard seat changed during reconnect".into());
            }
            controller.apply(state).map_err(Into::into)
        },
        hotkey::spawn,
        || controller.borrow().keyboard_active(),
        |status| lock.publish(&status),
    );
}

fn synchronize(
    path: &Path,
    stop: &StopRequest,
    mut apply: impl FnMut(&LightingState) -> Result<(), Box<dyn Error>>,
    spawn: impl Fn(mpsc::Sender<HotkeyEvent>),
    active: impl Fn() -> Result<bool, String>,
    publish: impl Fn(FnSyncState),
) {
    let (sender, receiver) = mpsc::channel();
    spawn(sender.clone());
    let mut listener_retry = None;
    let mut presets = SavedPresets::new(path.to_path_buf());
    let mut applied = None;
    let mut revision = None;
    let mut pending = true;
    let mut next_attempt = Instant::now();
    let mut last_error = None;
    let mut listener_status = FnSyncState::Starting;
    let mut published = None;
    loop {
        if stop.requested() {
            return;
        }
        let now = Instant::now();
        if listener_retry.is_some_and(|retry| now >= retry) {
            spawn(sender.clone());
            listener_retry = None;
        }
        let activity = active();
        let status = match (&activity, &listener_status) {
            (Err(error), _) => FnSyncState::Unavailable(error.clone()),
            (_, FnSyncState::Unavailable(_)) => listener_status.clone(),
            (Ok(false), _) => FnSyncState::Unavailable(
                "Waiting for your user to become active on the keyboard seat".into(),
            ),
            (Ok(true), FnSyncState::Ready) if let Some(error) = &presets.save_error => {
                FnSyncState::Unsaved(error.clone())
            }
            _ => listener_status.clone(),
        };
        if published.as_ref() != Some(&status) {
            publish(status.clone());
            published = Some(status);
        }
        if activity != Ok(true) {
            pending = true;
        } else if now >= next_attempt {
            let result = (|| -> Result<(), Box<dyn Error>> {
                let current = ConfigRevision::read(path).ok();
                if !pending && revision == current && presets.unsaved.is_none() {
                    return Ok(());
                }
                if current.is_none() && presets.unsaved.is_none() {
                    ConfigRevision::read(path)?;
                }
                let (mut transaction, mut config) = presets.load()?;
                let current = ConfigRevision::read(path).ok();
                if active() != Ok(true) {
                    pending = true;
                    return Ok(());
                }
                let recovering = presets.restore_selection(&mut config, current);
                if recovering {
                    presets.persist(transaction.as_mut(), &config, current);
                }
                let state = config.effective_state();
                if pending || applied != Some(state) {
                    let acknowledged = !pending
                        && !recovering
                        && transaction
                            .as_ref()
                            .zip(current)
                            .is_some_and(|(txn, rev)| txn.already_applied(rev));
                    if !acknowledged {
                        if active() != Ok(true) {
                            pending = true;
                            return Ok(());
                        }
                        apply(&state)?;
                    }
                    applied = Some(state);
                }
                revision = ConfigRevision::read(path).ok();
                if presets.unsaved.is_some() {
                    next_attempt = now + Duration::from_secs(1);
                }
                pending = false;
                Ok(())
            })();
            match result {
                Ok(()) => last_error = None,
                Err(error) => {
                    pending = true;
                    next_attempt = now + Duration::from_secs(1);
                    report_error(&mut last_error, error.to_string());
                }
            }
        }
        match receiver.recv_timeout(Duration::from_millis(250)) {
            Ok(HotkeyEvent::Ready) => {
                listener_status = FnSyncState::Ready;
                eprintln!("loq-rgb: background Fn+Space listener ready");
            }
            Ok(HotkeyEvent::LightProfileChanged) if active() != Ok(true) => {}
            Ok(HotkeyEvent::LightProfileChanged) => {
                match presets.advance_if(Instant::now(), || active() == Ok(true)) {
                    Ok(true) => {
                        pending = true;
                        next_attempt = Instant::now();
                    }
                    Ok(false) => {}
                    Err(error) => report_error(&mut last_error, error.to_string()),
                }
            }
            Ok(HotkeyEvent::Unavailable(error)) => {
                listener_status = FnSyncState::Unavailable(error);
                listener_retry = Some(Instant::now() + Duration::from_secs(2));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

fn report_error(previous: &mut Option<String>, error: String) {
    if previous.as_ref() != Some(&error) {
        eprintln!("loq-rgb: background sync: {error}");
        *previous = Some(error);
    }
}

struct SavedPresets {
    path: PathBuf,
    last_press: Option<Instant>,
    unsaved: Option<(Option<ConfigRevision>, usize, bool)>,
    save_error: Option<String>,
}

impl SavedPresets {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            last_press: None,
            unsaved: None,
            save_error: None,
        }
    }

    fn load(&self) -> Result<(Option<ConfigTransaction>, Config), ConfigError> {
        match ConfigTransaction::open(&self.path) {
            Ok(txn) => {
                let config = txn.config.clone();
                Ok((Some(txn), config))
            }
            Err(ConfigError::Lock { .. } | ConfigError::CreateDirectory { .. }) => {
                Ok((None, Config::load(&self.path)?))
            }
            Err(error) => Err(error),
        }
    }

    fn restore_selection(&mut self, config: &mut Config, revision: Option<ConfigRevision>) -> bool {
        if let Some((base, active, off)) = self.unsaved.take()
            && base == revision
        {
            config.active = active;
            config.off = off;
            return true;
        }
        self.save_error = None;
        false
    }

    fn persist(
        &mut self,
        txn: Option<&mut ConfigTransaction>,
        config: &Config,
        revision: Option<ConfigRevision>,
    ) {
        let result = match txn {
            Some(txn) => {
                txn.config = config.clone();
                txn.save().map_err(|error| error.to_string())
            }
            None => Err("Could not lock the configuration for writing".into()),
        };
        match result {
            Ok(()) => self.save_error = None,
            Err(error) => {
                self.unsaved = Some((revision, config.active, config.off));
                report_error(&mut self.save_error, error);
            }
        }
    }

    #[cfg(test)]
    fn advance(&mut self, now: Instant) -> Result<bool, Box<dyn Error>> {
        self.advance_if(now, || true)
    }

    fn advance_if(
        &mut self,
        now: Instant,
        active: impl FnOnce() -> bool,
    ) -> Result<bool, Box<dyn Error>> {
        if self
            .last_press
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(250))
        {
            return Ok(false);
        }
        let (mut transaction, mut config) = self.load()?;
        if !active() {
            return Ok(false);
        }
        let revision = ConfigRevision::read(&self.path).ok();
        self.restore_selection(&mut config, revision);
        config.advance();
        self.persist(transaction.as_mut(), &config, revision);
        self.last_press = Some(now);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Config,
        lighting::{Effect, Rgb},
    };

    #[test]
    fn failed_seat_lookup_blocks_restore_and_advance_even_when_listener_is_ready() {
        let directory = std::env::temp_dir().join(format!("loq-seat-error-{}", std::process::id()));
        let path = directory.join("config.json");
        Config::default().save(&path).unwrap();
        let stop = StopRequest::new(directory.join("sync.stop"));
        let (events, listener) = mpsc::channel();
        let (status, observed) = mpsc::channel();
        let (writes, reports) = mpsc::channel();
        let closed = stop.closed.clone();
        thread::scope(|scope| {
            let path = &path;
            scope.spawn(move || {
                synchronize(
                    path,
                    &stop,
                    |state| {
                        writes.send(*state).unwrap();
                        Ok(())
                    },
                    |sender| events.send(sender).unwrap(),
                    || Err("seat lookup failed".into()),
                    |value| status.send(value).unwrap(),
                )
            });
            let sender = listener.recv_timeout(Duration::from_secs(2)).unwrap();
            sender.send(HotkeyEvent::Ready).unwrap();
            sender.send(HotkeyEvent::LightProfileChanged).unwrap();
            assert_eq!(
                observed.recv_timeout(Duration::from_secs(2)).unwrap(),
                FnSyncState::Unavailable("seat lookup failed".into())
            );
            assert!(reports.recv_timeout(Duration::from_millis(350)).is_err());
            closed.store(true, Ordering::Release);
        });
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn inactive_session_ignores_presses_and_restores_on_activation() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        let directory =
            std::env::temp_dir().join(format!("loq-session-switch-{}", std::process::id()));
        let path = directory.join("config.json");
        Config::default().save(&path).unwrap();
        let stop_path = directory.join("sync.stop");
        let stop = StopRequest::new(stop_path.clone());
        let active = Arc::new(AtomicBool::new(false));
        let session = active.clone();
        let (events, listener) = mpsc::channel();
        let (reports, writes) = mpsc::channel();
        let (status, observed) = mpsc::channel();
        let worker_path = path.clone();
        let worker = thread::spawn(move || {
            synchronize(
                &worker_path,
                &stop,
                |state| {
                    reports.send(*state).unwrap();
                    Ok(())
                },
                |sender| events.send(sender).unwrap(),
                || Ok(session.load(Ordering::SeqCst)),
                |value| status.send(value).unwrap(),
            )
        });
        let sender = listener.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(
            observed.recv_timeout(Duration::from_secs(3)).unwrap(),
            FnSyncState::Unavailable(
                "Waiting for your user to become active on the keyboard seat".into()
            )
        );
        sender.send(HotkeyEvent::LightProfileChanged).unwrap();
        sender
            .send(HotkeyEvent::Unavailable("offline".into()))
            .unwrap();
        assert_eq!(
            observed.recv_timeout(Duration::from_secs(3)).unwrap(),
            FnSyncState::Unavailable("offline".into())
        );
        assert_eq!(Config::load(&path).unwrap().active, 0);
        assert!(writes.try_recv().is_err());
        active.store(true, Ordering::SeqCst);
        sender.send(HotkeyEvent::Ready).unwrap();
        assert_eq!(
            observed.recv_timeout(Duration::from_secs(3)).unwrap(),
            FnSyncState::Ready
        );
        assert_eq!(
            writes.recv_timeout(Duration::from_secs(3)).unwrap(),
            Config::default().effective_state()
        );
        std::fs::write(stop_path, "stop").unwrap();
        worker.join().unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn stale_gui_edit_preserves_hotkey_selection_and_other_edits() {
        let directory = std::env::temp_dir().join(format!("loq-sync-stale-{}", std::process::id()));
        let path = directory.join("config.json");
        Config::default().save(&path).unwrap();
        let displayed = Config::load(&path).unwrap().active;
        let mut presets = SavedPresets::new(path.clone());
        presets.advance(Instant::now()).unwrap();
        {
            let mut transaction = ConfigTransaction::open(&path).unwrap();
            transaction
                .config
                .edit_profile(displayed, false, |state| state.speed = 4);
            transaction.save().unwrap();
        }
        {
            let mut transaction = ConfigTransaction::open(&path).unwrap();
            transaction
                .config
                .edit_profile(displayed, false, |state| state.zones[0] = Rgb::new(5, 6, 7));
            transaction.save().unwrap();
        }
        let saved = Config::load(&path).unwrap();
        assert_eq!(saved.active, 1);
        assert_eq!(saved.profiles[displayed].state.speed, 4);
        assert_eq!(saved.profiles[displayed].state.zones[0], Rgb::new(5, 6, 7));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn restores_and_follows_edits_while_hotkey_setup_retries() {
        let directory =
            std::env::temp_dir().join(format!("loq-sync-unavailable-{}", std::process::id()));
        let path = directory.join("config.json");
        Config::default().save(&path).unwrap();
        let stop_path = directory.join("sync.stop");
        std::fs::write(&stop_path, "old request").unwrap();
        let stop = StopRequest::new(stop_path.clone());
        let (writes, received) = mpsc::channel();
        let (attempts, retried) = mpsc::channel();
        let sync_path = path.clone();
        let worker = std::thread::spawn(move || {
            synchronize(
                &sync_path,
                &stop,
                |state| {
                    writes.send(*state).unwrap();
                    Ok(())
                },
                |sender| {
                    attempts.send(()).unwrap();
                    sender
                        .send(HotkeyEvent::Unavailable("ACPI unavailable".into()))
                        .unwrap();
                },
                || Ok(true),
                |_| {},
            );
        });
        let first = received.recv_timeout(Duration::from_secs(3));
        {
            let mut transaction = ConfigTransaction::open(&path).unwrap();
            transaction
                .config
                .edit_profile(0, false, |state| state.zones[0] = Rgb::new(11, 22, 33));
            transaction.save().unwrap();
        }
        let edited = received.recv_timeout(Duration::from_secs(3));
        let initial_attempt = retried.recv_timeout(Duration::from_secs(3));
        let retry = retried.recv_timeout(Duration::from_secs(3));
        std::fs::write(&stop_path, "new shutdown request").unwrap();
        worker.join().unwrap();
        assert_eq!(first.unwrap(), Config::default().effective_state());
        assert_eq!(edited.unwrap().zones[0], Rgb::new(11, 22, 33));
        assert!(initial_attempt.is_ok() && retry.is_ok());
        assert!(received.try_recv().is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn closed_window_cycles_while_saving_fails_and_recovers_without_another_press() {
        let directory =
            std::env::temp_dir().join(format!("loq-unsaved-cycle-{}", std::process::id()));
        let path = directory.join("config.json");
        let original = Config::default();
        original.save(&path).unwrap();
        let blocker = path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::create_dir(&blocker).unwrap();
        let stop = StopRequest::new(directory.join("sync.stop"));
        let (events, listener) = mpsc::channel();
        let (writes, reports) = mpsc::channel();
        let (statuses, observed) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                synchronize(
                    &path,
                    &stop,
                    |state| {
                        writes.send(*state).unwrap();
                        Ok(())
                    },
                    |sender| events.send(sender).unwrap(),
                    || Ok(true),
                    |status| statuses.send(status).unwrap(),
                )
            });
            let _shutdown = WindowListener(stop.closed.clone());
            let sender = listener.recv_timeout(Duration::from_secs(2)).unwrap();
            sender.send(HotkeyEvent::Ready).unwrap();
            let mut expected = original.clone();
            assert_eq!(
                reports.recv_timeout(Duration::from_secs(2)).unwrap(),
                expected.effective_state()
            );
            for _ in 0..2 {
                expected.advance();
                sender.send(HotkeyEvent::LightProfileChanged).unwrap();
                assert_eq!(
                    reports.recv_timeout(Duration::from_secs(2)).unwrap(),
                    expected.effective_state()
                );
                assert_eq!(Config::load(&path).unwrap(), original);
                thread::sleep(Duration::from_millis(300));
            }
            assert!(
                observed
                    .try_iter()
                    .any(|status| matches!(status, FnSyncState::Unsaved(_)))
            );
            std::fs::remove_dir(&blocker).unwrap();
            assert_eq!(
                observed.recv_timeout(Duration::from_secs(3)).unwrap(),
                FnSyncState::Ready
            );
            assert_eq!(Config::load(&path).unwrap(), expected);
            {
                let mut transaction = ConfigTransaction::open(&path).unwrap();
                transaction.config.advance();
                transaction.save().unwrap();
                transaction
                    .record_applied(ConfigRevision::read(&path).unwrap())
                    .unwrap();
            }
            assert!(reports.recv_timeout(Duration::from_millis(650)).is_err());
        });
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cycles_saved_custom_presets_and_off_without_a_window() {
        let directory = std::env::temp_dir().join(format!("loq-sync-cycle-{}", std::process::id()));
        let path = directory.join("config.json");
        let mut config = Config::default();
        for index in 0..4 {
            config.select(index).unwrap();
            config.edit_profile(index, false, |state| {
                state.effect = Effect::Breath;
                state.speed = index as u8 + 1;
                state.zones[0] = Rgb::new(index as u8, 31, 63);
            });
        }
        config.off = true;
        config.save(&path).unwrap();
        let mut presets = SavedPresets::new(path.clone());
        let now = Instant::now();
        for step in 0..6 {
            assert!(
                presets
                    .advance(now + Duration::from_millis(step * 500))
                    .unwrap()
            );
            let saved = Config::load(&path).unwrap();
            assert_eq!(saved.profiles, config.profiles);
            assert_eq!(saved.off, step == 4);
            if !saved.off {
                assert_eq!(saved.active, (step % 5) as usize);
                assert_eq!(saved.state().speed, saved.active as u8 + 1);
            }
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reloads_gui_edits_and_ignores_duplicate_notifications() {
        let directory = std::env::temp_dir().join(format!("loq-sync-edits-{}", std::process::id()));
        let path = directory.join("config.json");
        let mut config = Config::default();
        config.save(&path).unwrap();
        let mut presets = SavedPresets::new(path.clone());
        let now = Instant::now();
        assert!(presets.advance(now).unwrap());
        assert!(!presets.advance(now + Duration::from_millis(100)).unwrap());
        assert_eq!(Config::load(&path).unwrap().active, 1);
        config.select(3).unwrap();
        config.edit_profile(3, false, |state| state.zones[2] = Rgb::new(20, 40, 60));
        config.save(&path).unwrap();
        assert!(presets.advance(now + Duration::from_secs(1)).unwrap());
        let saved = Config::load(&path).unwrap();
        assert!(saved.off);
        assert_eq!(saved.profiles, config.profiles);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
