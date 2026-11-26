use std::{
    collections::hash_map::DefaultHasher,
    error::Error,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, Bounds, ClickEvent, Context, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions, div, px, rgb, size,
};
use gpui_kit::AppContext as _;
use gpui_kit::component::{
    Icon, IconName,
    color_picker::{ColorPickerEvent, ColorPickerState, ColorSelect},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::theme;
use crate::ui::keyboard::KeyboardView;
use loq_rgb::{
    config::{Config, ConfigError, PROFILE_COUNT},
    controller::{ConnectionState, LightingController, UnavailableKind},
    hotkey::{self, HotkeyEvent},
    hotkey_lock::HotkeyLock,
    lighting::{Brightness, Effect, LightingState, Rgb, ZONE_COUNT},
    paths,
};

const ZONE_LABELS: [&str; ZONE_COUNT] = ["1  Left", "2  Mid left", "3  Mid right", "4  Numpad"];
#[derive(Clone, Debug)]
enum FnSyncState {
    Starting,
    Ready,
    Unavailable(String),
}

const FEATURED_COLORS: [u32; 8] = [
    0x8b7cff, 0x22d3ee, 0x34d399, 0xfbbf24, 0xfb7185, 0xf472b6, 0x60a5fa, 0xffffff,
];

pub fn run() -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "linux")]
    ensure_display()?;
    #[cfg(target_os = "windows")]
    detach_console();
    let application = platform_application();
    application.with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
        let bounds = Bounds::centered(None, size(px(1080.), px(640.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("LOQ RGB Control")),
                ..Default::default()
            }),
            window_background: WindowBackgroundAppearance::Opaque,
            window_min_size: Some(size(px(900.), px(600.))),
            window_decorations: Some(WindowDecorations::Server),
            is_resizable: true,
            is_minimizable: true,
            is_movable: true,
            app_id: Some("loq-rgb".to_string()),
            ..Default::default()
        };
        if let Err(error) = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| AppView::new(window, cx))
        }) {
            eprintln!("Could not open the LOQ RGB Control window: {error}");
            cx.quit();
        }
    });
    Ok(())
}

#[cfg(target_os = "linux")]
fn ensure_display() -> Result<(), Box<dyn Error>> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        return Err(
            "No Wayland or X11 display is available. Start the GUI from a graphical session."
                .into(),
        );
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn platform_application() -> gpui::Application {
    if std::env::var_os("DISPLAY").is_some() {
        gpui_kit::platform::linux(gpui::WindowingModes::X11)
    } else {
        gpui_kit::application()
    }
}

#[cfg(not(target_os = "linux"))]
fn platform_application() -> gpui::Application {
    gpui_kit::application()
}

#[cfg(target_os = "windows")]
fn detach_console() {
    use windows::Win32::System::Console::FreeConsole;
    unsafe {
        let _ = FreeConsole();
    }
}

struct AppView {
    config: Config,
    config_path: Option<PathBuf>,
    config_signature: u64,
    controller: LightingController,
    storage_error: Option<String>,
    zone_pickers: [gpui::Entity<ColorPickerState>; ZONE_COUNT],
    selected_zone: usize,
    visual_colors: [Hsla; ZONE_COUNT],
    visual_brightness: f32,
    effect_phase: f32,
    fn_sync: FnSyncState,
    transition_id: u64,
    _hotkey_lock: Option<HotkeyLock>,
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (config_path, mut config, storage_error) = load_config();
        config.normalize();
        let mut controller = LightingController::connect();
        let _ = controller.apply(&config.effective_state());

        let (hotkey_lock, owns_hotkeys) = match HotkeyLock::try_acquire() {
            Ok(Some(lock)) => (Some(lock), true),
            Ok(None) => (None, false),
            Err(_) => (None, true),
        };
        let config_signature = config_path.as_deref().and_then(signature_of).unwrap_or(0);

        let zone_pickers = [
            new_picker(window, cx, config.state().zones[0]),
            new_picker(window, cx, config.state().zones[1]),
            new_picker(window, cx, config.state().zones[2]),
            new_picker(window, cx, config.state().zones[3]),
        ];
        let mut subscriptions = Vec::new();
        for (zone, picker) in zone_pickers.iter().enumerate() {
            subscriptions.push(cx.subscribe_in(
                picker,
                window,
                move |this, _, event: &ColorPickerEvent, _, cx| {
                    if let ColorPickerEvent::Change(Some(color)) = event {
                        this.set_zone_color(zone, *color, cx);
                    }
                },
            ));
        }
        let visual_colors = config.state().display_colors().map(hsla_from_rgb);
        let visual_brightness = visual_level(*config.state());

        let view = Self {
            config,
            config_path,
            config_signature,
            controller,
            storage_error,
            zone_pickers,
            selected_zone: 0,
            visual_colors,
            visual_brightness,
            effect_phase: 0.0,
            fn_sync: if owns_hotkeys {
                FnSyncState::Starting
            } else {
                FnSyncState::Ready
            },
            transition_id: 0,
            _hotkey_lock: hotkey_lock,
            _subscriptions: subscriptions,
        };
        Self::start_effect_animation(cx);
        if owns_hotkeys {
            Self::start_hotkey_sync(cx);
        } else {
            Self::start_config_watch(cx);
        }
        view
    }

    fn start_hotkey_sync(cx: &mut Context<Self>) {
        let (sender, receiver) = std::sync::mpsc::channel();
        hotkey::spawn(sender);
        cx.spawn(async move |weak, cx| {
            let mut last_change: Option<Instant> = None;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                while let Ok(event) = receiver.try_recv() {
                    match event {
                        HotkeyEvent::Ready => {
                            let _ = weak.update(cx, |this, cx| {
                                this.fn_sync = FnSyncState::Ready;
                                cx.notify();
                            });
                        }
                        HotkeyEvent::Unavailable(error) => {
                            let _ = weak.update(cx, |this, cx| {
                                this.fn_sync = FnSyncState::Unavailable(error);
                                cx.notify();
                            });
                        }
                        HotkeyEvent::LightProfileChanged => {
                            let now = Instant::now();
                            if last_change.is_some_and(|last| {
                                now.duration_since(last) < Duration::from_millis(250)
                            }) {
                                continue;
                            }
                            last_change = Some(now);
                            let _ = weak.update_in(cx, |this, window, cx| {
                                this.advance_profile(window, cx);
                            });
                        }
                        HotkeyEvent::AcpiEvent { .. } => {}
                    }
                }
            }
        })
        .detach();
    }

    fn start_config_watch(cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
                let updated = weak.update_in(cx, |this, window, cx| {
                    let Some(path) = this.config_path.clone() else {
                        return false;
                    };
                    let Some(signature) = signature_of(&path) else {
                        return true;
                    };
                    if signature == this.config_signature {
                        return true;
                    }
                    let Ok(mut config) = Config::load(&path) else {
                        return true;
                    };
                    config.normalize();
                    this.config = config;
                    this.config_signature = signature;
                    this.sync_profile_controls(window, cx);
                    let (colors, brightness) = visual_target(this.config.effective_state());
                    this.animate_to(colors, brightness, cx);
                    cx.notify();
                    true
                });
                if !matches!(updated, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn sync_profile_controls(&self, window: &mut Window, cx: &mut Context<Self>) {
        for (picker, color) in self.zone_pickers.iter().zip(self.config.state().zones) {
            picker.update(cx, |state, cx| {
                state.set_value(hsla_from_rgb(color), window, cx);
            });
        }
    }

    fn select_profile(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.config.select(index).is_ok() {
            self.controller.take_ownership();
            self.sync_profile_controls(window, cx);
            self.after_change(cx);
        }
    }

    fn advance_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.controller.take_ownership();
        self.config.advance();
        self.sync_profile_controls(window, cx);
        self.after_change(cx);
    }

    fn start_effect_animation(cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            let mut running = false;
            loop {
                let delay = if running {
                    Duration::from_millis(40)
                } else {
                    Duration::from_millis(250)
                };
                cx.background_executor().timer(delay).await;
                let updated = weak.update(cx, |this, cx| {
                    let running = this.config.state().enabled
                        && !matches!(this.config.state().effect, Effect::Static);
                    if running {
                        this.effect_phase = (this.effect_phase + 0.06) % std::f32::consts::TAU;
                        cx.notify();
                    }
                    running
                });
                match updated {
                    Ok(next) => running = next,
                    Err(_) => break,
                }
            }
        })
        .detach();
    }

    fn set_zone_color(&mut self, zone: usize, color: Hsla, cx: &mut Context<Self>) {
        self.selected_zone = zone;
        self.config.set_zone(zone, rgb_from_hsla(color));
        self.after_change(cx);
    }

    fn set_brightness(&mut self, brightness: Brightness, cx: &mut Context<Self>) {
        self.config.set_brightness(brightness);
        self.after_change(cx);
    }

    fn set_effect(&mut self, effect: Effect, cx: &mut Context<Self>) {
        self.config.set_effect(effect);
        self.after_change(cx);
    }

    fn set_speed(&mut self, speed: u8, cx: &mut Context<Self>) {
        self.config.set_speed(speed);
        self.after_change(cx);
    }

    fn toggle_power(&mut self, cx: &mut Context<Self>) {
        if self.config.effective_state().enabled {
            self.config.off = true;
        } else {
            self.config.off = false;
            self.config.state_mut().enabled = true;
        }
        self.after_change(cx);
    }

    fn retry_connection(&mut self, cx: &mut Context<Self>) {
        if self.controller.reconnect() {
            let _ = self.controller.apply(self.config.state());
        }
        cx.notify();
    }

    fn after_change(&mut self, cx: &mut Context<Self>) {
        let normalized = self.config.state().normalized();
        *self.config.state_mut() = normalized;
        let state = self.config.effective_state();
        let _ = self.controller.apply(&state);
        self.persist();
        let (colors, brightness) = visual_target(state);
        self.animate_to(colors, brightness, cx);
        cx.notify();
    }

    fn persist(&mut self) {
        let Some(path) = &self.config_path else {
            self.storage_error = Some(if cfg!(target_os = "linux") {
                "No configuration directory is available. Set HOME or XDG_CONFIG_HOME.".to_string()
            } else {
                "No configuration directory is available. Set APPDATA or USERPROFILE.".to_string()
            });
            return;
        };
        match self.config.save(path) {
            Ok(()) => {
                self.storage_error = None;
                self.config_signature = signature_of(path).unwrap_or(0);
            }
            Err(error) => self.storage_error = Some(error.to_string()),
        }
    }

    fn animate_to(
        &mut self,
        target_colors: [Hsla; ZONE_COUNT],
        target_brightness: f32,
        cx: &mut Context<Self>,
    ) {
        self.transition_id = self.transition_id.wrapping_add(1);
        let transition_id = self.transition_id;
        let start_colors = self.visual_colors;
        let start_brightness = self.visual_brightness;

        cx.spawn(async move |weak, cx| {
            let frames = 18u32;
            for frame in 1..=frames {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let progress = frame as f32 / frames as f32;
                let eased = 1.0 - (1.0 - progress).powi(3);
                let colors = std::array::from_fn(|zone| {
                    mix_hsla(start_colors[zone], target_colors[zone], eased)
                });
                let brightness = start_brightness + (target_brightness - start_brightness) * eased;
                let updated = weak.update(cx, |this, cx| {
                    if this.transition_id != transition_id {
                        return false;
                    }
                    this.visual_colors = colors;
                    this.visual_brightness = brightness;
                    cx.notify();
                    true
                });
                if !matches!(updated, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let connected = self.controller.is_connected();
        let device = match self.controller.state() {
            ConnectionState::Connected(info) => {
                format!("{} · {}", info.id_label(), info.display)
            }
            ConnectionState::Unavailable { .. } => "No controller".to_string(),
        };
        h_flex()
            .h(px(56.))
            .px(px(32.))
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .bg(rgb(theme::BACKGROUND))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::TEXT))
                    .child("LOQ RGB"),
            )
            .child(
                h_flex()
                    .gap(px(16.))
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(device),
                    )
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .items_center()
                            .child(div().size(px(6.)).rounded_full().bg(if connected {
                                rgb(theme::SUCCESS)
                            } else {
                                rgb(theme::DANGER)
                            }))
                            .child(div().text_xs().text_color(rgb(theme::TEXT_MUTED)).child(
                                if connected {
                                    "Connected"
                                } else {
                                    "Unavailable"
                                },
                            )),
                    )
                    .when(!connected, |this| {
                        this.child(icon_button(
                            "reconnect",
                            "Reconnect controller",
                            Icon::new(IconName::RefreshCw)
                                .size(px(14.))
                                .text_color(rgb(theme::TEXT_MUTED))
                                .into_any_element(),
                            cx.listener(|this, _: &ClickEvent, _, cx| this.retry_connection(cx)),
                        ))
                    })
                    .child(icon_button(
                        "power",
                        "Toggle keyboard lighting",
                        power_icon(if self.config.effective_state().enabled {
                            rgb(theme::TEXT).into()
                        } else {
                            rgb(theme::TEXT_DIM).into()
                        }),
                        cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_power(cx)),
                    )),
            )
    }

    fn render_notice(&self) -> Option<AnyElement> {
        if let ConnectionState::Unavailable { message, kind } = self.controller.state() {
            let (title, detail) = match kind {
                UnavailableKind::DeviceNotFound => (
                    "Keyboard not found",
                    if cfg!(target_os = "linux") {
                        "Check `lsusb -d 048d:` and the supported four-zone PIDs.".to_string()
                    } else {
                        "Check Device Manager for the Lenovo HID lighting device.".to_string()
                    },
                ),
                UnavailableKind::PermissionDenied => (
                    "Permission denied",
                    if cfg!(target_os = "linux") {
                        "Install the udev rule, then reconnect.".to_string()
                    } else {
                        "Close Lenovo Vantage or Legion Toolkit, then reconnect.".to_string()
                    },
                ),
                UnavailableKind::MalformedResponse => (
                    "Invalid controller response",
                    "Reconnect or power-cycle the keyboard controller.".to_string(),
                ),
                UnavailableKind::Other => ("Controller error", message.clone()),
            };
            return Some(
                h_flex()
                    .gap(px(12.))
                    .items_center()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::DANGER))
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(detail),
                    )
                    .into_any_element(),
            );
        }
        if let FnSyncState::Unavailable(error) = &self.fn_sync {
            return Some(
                h_flex()
                    .gap(px(12.))
                    .items_center()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::WARNING))
                            .child("Fn sync off"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(error.clone()),
                    )
                    .into_any_element(),
            );
        }
        if let Some(error) = &self.storage_error {
            return Some(
                h_flex()
                    .gap(px(12.))
                    .items_center()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::WARNING))
                            .child("Config error"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(error.clone()),
                    )
                    .into_any_element(),
            );
        }
        None
    }

    fn render_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .min_h(px(0.))
            .child(KeyboardView::new(
                self.visual_colors,
                self.visual_brightness,
                self.selected_zone,
                self.config.state().effect,
                self.effect_phase,
                cx.listener(|this, zone: &usize, _, cx| {
                    this.selected_zone = *zone;
                    cx.notify();
                }),
            ))
            .into_any_element()
    }

    fn render_profiles(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (sync_color, sync_label) = match &self.fn_sync {
            FnSyncState::Ready => (rgb(theme::SUCCESS), "Fn+Space"),
            FnSyncState::Starting => (rgb(theme::TEXT_DIM), "Fn sync"),
            FnSyncState::Unavailable(_) => (rgb(theme::DANGER), "Fn sync off"),
        };
        h_flex()
            .gap(px(16.))
            .items_center()
            .child(
                div()
                    .w(px(54.))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child("Profiles"),
            )
            .child(
                h_flex()
                    .flex_1()
                    .gap(px(8.))
                    .children((0..PROFILE_COUNT).map(|index| self.profile_button(index, cx))),
            )
            .child(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .child(div().size(px(6.)).rounded_full().bg(sync_color))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(sync_label),
                    ),
            )
    }

    fn profile_button(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let profile = &self.config.profiles[index];
        let active = !self.config.off && index == self.config.active;
        div()
            .id(("profile", index))
            .flex_1()
            .h(px(36.))
            .px(px(12.))
            .rounded(px(5.))
            .border_1()
            .border_color(if active {
                rgb(theme::TEXT)
            } else {
                rgb(theme::BORDER)
            })
            .bg(if active {
                rgb(theme::SURFACE)
            } else {
                rgb(theme::BACKGROUND)
            })
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::SURFACE_HOVER)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.select_profile(index, window, cx)
            }))
            .child(
                div()
                    .truncate()
                    .text_xs()
                    .text_color(if active {
                        rgb(theme::TEXT)
                    } else {
                        rgb(theme::TEXT_MUTED)
                    })
                    .child(profile.name.clone()),
            )
            .into_any_element()
    }

    fn render_color_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap(px(16.))
            .items_end()
            .child(
                div()
                    .w(px(54.))
                    .pb(px(9.))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child("Color"),
            )
            .child(
                h_flex()
                    .flex_1()
                    .gap(px(12.))
                    .children((0..ZONE_COUNT).map(|zone| {
                        let selected = zone == self.selected_zone;
                        let zone_color = hsla_from_rgb(self.config.state().zones[zone]);
                        v_flex()
                            .id(("color-field", zone))
                            .flex_1()
                            .gap(px(6.))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.selected_zone = zone;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if selected {
                                        zone_color
                                    } else {
                                        rgb(theme::TEXT_DIM).into()
                                    })
                                    .child(ZONE_LABELS[zone]),
                            )
                            .child(
                                ColorSelect::new(&self.zone_pickers[zone])
                                    .w_full()
                                    .bg(rgb(theme::SURFACE))
                                    .border_color(if selected {
                                        zone_color.opacity(0.75)
                                    } else {
                                        Hsla::from(rgb(theme::BORDER))
                                    })
                                    .featured_colors(
                                        FEATURED_COLORS
                                            .iter()
                                            .map(|hex| rgb(*hex).into())
                                            .collect(),
                                    ),
                            )
                    })),
            )
    }

    fn render_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let brightness = self.config.state().brightness;
        let effect = self.config.state().effect;
        let speed = self.config.state().speed;

        h_flex()
            .flex_wrap()
            .gap(px(18.))
            .items_center()
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(control_label("Brightness"))
                    .child(segment(
                        "brightness-low",
                        "Low",
                        brightness == Brightness::Low,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.set_brightness(Brightness::Low, cx)
                        }),
                    ))
                    .child(segment(
                        "brightness-high",
                        "High",
                        brightness == Brightness::High,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.set_brightness(Brightness::High, cx)
                        }),
                    )),
            )
            .child(divider())
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(control_label("Effect"))
                    .children(Effect::ALL.into_iter().map(|candidate| {
                        segment(
                            ("effect", candidate.index()),
                            candidate.short_label(),
                            candidate == effect,
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.set_effect(candidate, cx)
                            }),
                        )
                    })),
            )
            .when(effect.uses_speed(), |this| {
                this.child(divider()).child(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .child(control_label("Speed"))
                        .children((1..=4).map(|candidate| {
                            segment(
                                ("speed", candidate as usize),
                                candidate.to_string(),
                                candidate == speed,
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.set_speed(candidate, cx)
                                }),
                            )
                        })),
                )
            })
    }
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(rgb(theme::BACKGROUND))
            .text_color(rgb(theme::TEXT))
            .child(self.render_header(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_h(px(0.))
                    .gap(px(16.))
                    .p(px(24.))
                    .when_some(self.render_notice(), |this, notice| this.child(notice))
                    .child(self.render_preview(cx))
                    .child(self.render_profiles(cx))
                    .child(self.render_color_row(cx))
                    .child(self.render_controls(cx)),
            )
    }
}

fn new_picker(
    window: &mut Window,
    cx: &mut Context<AppView>,
    color: Rgb,
) -> gpui::Entity<ColorPickerState> {
    cx.new(|cx| ColorPickerState::new(window, cx).default_value(hsla_from_rgb(color)))
}

fn control_label(label: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .text_color(rgb(theme::TEXT_DIM))
        .child(label)
}

fn divider() -> impl IntoElement {
    div().w(px(1.)).h(px(20.)).bg(rgb(theme::BORDER))
}

fn icon_button(
    id: impl Into<ElementId>,
    label: &'static str,
    content: AnyElement,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(28.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::SURFACE_HOVER)))
        .on_click(on_click)
        .aria_label(label)
        .child(content)
}

fn power_icon(color: Hsla) -> AnyElement {
    div()
        .relative()
        .size(px(14.))
        .child(
            div()
                .absolute()
                .left(px(1.))
                .top(px(3.))
                .size(px(12.))
                .rounded_full()
                .border_1()
                .border_color(color),
        )
        .child(
            div()
                .absolute()
                .left(px(6.25))
                .top(px(0.))
                .w(px(1.5))
                .h(px(7.))
                .bg(color),
        )
        .into_any_element()
}

fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .h(px(28.))
        .px(px(10.))
        .rounded(px(5.))
        .border_1()
        .border_color(if active {
            rgb(theme::TEXT)
        } else {
            rgb(theme::BORDER)
        })
        .bg(if active {
            rgb(theme::TEXT)
        } else {
            rgb(theme::SURFACE)
        })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_xs()
        .text_color(if active {
            rgb(theme::BACKGROUND)
        } else {
            rgb(theme::TEXT_MUTED)
        })
        .when(!active, |this| {
            this.hover(|style| {
                style
                    .bg(rgb(theme::SURFACE_HOVER))
                    .text_color(rgb(theme::TEXT))
            })
        })
        .on_click(on_click)
        .child(label.into())
        .into_any_element()
}

fn load_config() -> (Option<PathBuf>, Config, Option<String>) {
    let path = match paths::config_file() {
        Ok(path) => path,
        Err(error) => return (None, Config::default(), Some(error.to_string())),
    };
    match Config::load(&path) {
        Ok(config) => (Some(path), config, None),
        Err(ConfigError::NotFound { .. }) => {
            let config = Config::default();
            let error = config.save(&path).err().map(|error| error.to_string());
            (Some(path), config, error)
        }
        Err(error) => (Some(path), Config::default(), Some(error.to_string())),
    }
}

fn signature_of(path: &Path) -> Option<u64> {
    let bytes = std::fs::read(path).ok()?;
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    Some(hasher.finish())
}

fn visual_target(state: LightingState) -> ([Hsla; ZONE_COUNT], f32) {
    (
        state.display_colors().map(hsla_from_rgb),
        visual_level(state),
    )
}

fn visual_level(state: LightingState) -> f32 {
    if state.enabled {
        state.brightness.level()
    } else {
        0.0
    }
}

fn hsla_from_rgb(color: Rgb) -> Hsla {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: 1.0,
    }
    .into()
}

fn rgb_from_hsla(color: Hsla) -> Rgb {
    let rgba = Rgba::from(color);
    Rgb::new(channel(rgba.r), channel(rgba.g), channel(rgba.b))
}

fn channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn mix_hsla(from: Hsla, to: Hsla, progress: f32) -> Hsla {
    let mut hue_delta = to.h - from.h;
    if hue_delta > 0.5 {
        hue_delta -= 1.0;
    } else if hue_delta < -0.5 {
        hue_delta += 1.0;
    }
    Hsla {
        h: (from.h + hue_delta * progress).rem_euclid(1.0),
        s: from.s + (to.s - from.s) * progress,
        l: from.l + (to.l - from.l) * progress,
        a: 1.0,
    }
}
