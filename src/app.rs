use std::{error::Error, path::PathBuf, time::Duration};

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
    config::{Config, ConfigError, ConfigRevision, ConfigTransaction, PROFILE_COUNT},
    controller::{ConnectionState, LightingController, UnavailableKind},
    hotkey_lock::{FnSyncState, HotkeyLock},
    lighting::{Brightness, Effect, LightingState, Rgb, ZONE_COUNT},
    paths, startup, sync,
};

const ZONE_LABELS: [&str; ZONE_COUNT] = ["1  Left", "2  Mid left", "3  Mid right", "4  Numpad"];

const FEATURED_COLORS: [u32; 8] = [
    0x8b7cff, 0x22d3ee, 0x34d399, 0xfbbf24, 0xfb7185, 0xf472b6, 0x60a5fa, 0xffffff,
];

pub fn run() -> Result<(), Box<dyn Error>> {
    ensure_display()?;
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

fn ensure_display() -> Result<(), Box<dyn Error>> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        return Err(
            "No Wayland or X11 display is available. Start the GUI from a graphical session."
                .into(),
        );
    }
    Ok(())
}

fn platform_application() -> gpui::Application {
    if std::env::var_os("DISPLAY").is_some() {
        gpui_kit::platform::linux(gpui::WindowingModes::X11)
    } else {
        gpui_kit::application()
    }
}

struct AppView {
    config: Config,
    config_path: Option<PathBuf>,
    config_revision: Option<ConfigRevision>,
    controller: LightingController,
    storage_error: Option<String>,
    startup_error: Option<String>,
    zone_pickers: [gpui::Entity<ColorPickerState>; ZONE_COUNT],
    selected_zone: usize,
    visual_colors: [Hsla; ZONE_COUNT],
    visual_brightness: f32,
    effect_phase: f32,
    fn_sync: FnSyncState,
    transition_id: u64,
    _listener: Option<sync::WindowListener>,
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let controller = LightingController::connect();
        let (config_path, mut config, mut storage_error) = load_config();
        config.normalize();
        let startup_error = startup::register_appimage()
            .err()
            .map(|error| error.to_string());
        let listener = config_path
            .as_deref()
            .map(sync::WindowListener::start)
            .transpose();
        let (listener, initial_status) = match listener {
            Ok(listener) => (listener.flatten(), HotkeyLock::status()),
            Err(error) => (None, FnSyncState::Unavailable(error.to_string())),
        };
        let mut config_revision = None;
        if let Some(path) = config_path.as_deref() {
            match ConfigTransaction::open(path) {
                Ok(transaction) => {
                    config = transaction.config.clone();
                    config_revision = ConfigRevision::read(path).ok();
                }
                Err(error) => storage_error = Some(error.to_string()),
            }
        }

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
                move |this, _, event: &ColorPickerEvent, window, cx| {
                    if let ColorPickerEvent::Change(Some(color)) = event {
                        this.set_zone_color(zone, *color, window, cx);
                    }
                },
            ));
        }
        let visual_colors = config.effective_state().display_colors().map(hsla_from_rgb);
        let visual_brightness = visual_level(config.effective_state());

        let view = Self {
            config,
            config_path,
            config_revision,
            controller,
            storage_error,
            startup_error,
            zone_pickers,
            selected_zone: 0,
            visual_colors,
            visual_brightness,
            effect_phase: 0.0,
            fn_sync: initial_status,
            transition_id: 0,
            _listener: listener,
            _subscriptions: subscriptions,
        };
        Self::start_effect_animation(cx);
        Self::start_config_watch(cx);
        view
    }

    fn start_config_watch(cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
                let updated = weak.update_in(cx, |this, window, cx| {
                    let status = HotkeyLock::status();
                    if this.fn_sync != status {
                        this.fn_sync = status;
                        cx.notify();
                    }
                    let Some(path) = this.config_path.clone() else {
                        return false;
                    };
                    let Ok(revision) = ConfigRevision::read(&path) else {
                        return true;
                    };
                    if Some(revision) == this.config_revision {
                        return true;
                    }
                    let Ok(transaction) = ConfigTransaction::open(&path) else {
                        return true;
                    };
                    this.config = transaction.config.clone();
                    this.config_revision = ConfigRevision::read(&path).ok();
                    drop(transaction);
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
        self.change_config(
            |config| {
                let _ = config.select(index);
            },
            window,
            cx,
        );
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
                    let running = this.config.effective_state().enabled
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

    fn set_zone_color(
        &mut self,
        zone: usize,
        color: Hsla,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_zone = zone;
        self.edit_profile(|state| state.zones[zone] = rgb_from_hsla(color), window, cx);
    }

    fn set_brightness(
        &mut self,
        brightness: Brightness,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_profile(|state| state.brightness = brightness, window, cx);
    }

    fn set_effect(&mut self, effect: Effect, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_profile(|state| state.effect = effect, window, cx);
    }

    fn set_speed(&mut self, speed: u8, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_profile(|state| state.speed = speed, window, cx);
    }

    fn edit_profile(
        &mut self,
        edit: impl FnOnce(&mut LightingState),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.config.active;
        let displayed_off = self.config.off;
        self.change_config(
            |config| config.edit_profile(index, displayed_off, edit),
            window,
            cx,
        );
    }

    fn toggle_power(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change_config(
            |config| {
                if config.effective_state().enabled {
                    config.off = true;
                } else {
                    config.off = false;
                    config.state_mut().enabled = true;
                }
            },
            window,
            cx,
        );
    }

    fn retry_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.controller.reconnect();
        self.change_config(|_| {}, window, cx);
    }

    fn change_config(
        &mut self,
        change: impl FnOnce(&mut Config),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let transaction = self
            .config_path
            .as_deref()
            .ok_or_else(|| "No configuration directory is available.".to_string())
            .and_then(|path| ConfigTransaction::open(path).map_err(|error| error.to_string()));
        match transaction {
            Ok(mut transaction) => {
                let revision = self
                    .config_path
                    .as_deref()
                    .and_then(|path| ConfigRevision::read(path).ok());
                if self.storage_error.is_some() && revision == self.config_revision {
                    transaction.config = self.config.clone();
                }
                change(&mut transaction.config);
                self.storage_error = transaction.save().err().map(|error| error.to_string());
                self.config_revision = self
                    .config_path
                    .as_deref()
                    .and_then(|path| ConfigRevision::read(path).ok());
                if self
                    .controller
                    .apply(&transaction.config.effective_state())
                    .is_ok()
                    && self.storage_error.is_none()
                    && let Some(revision) = self.config_revision
                {
                    let _ = transaction.record_applied(revision);
                }
                self.config = transaction.config;
            }
            Err(error) => {
                change(&mut self.config);
                self.storage_error = Some(error);
                let _ = self.controller.apply(&self.config.effective_state());
            }
        }
        self.sync_profile_controls(window, cx);
        let (colors, brightness) = visual_target(self.config.effective_state());
        self.animate_to(colors, brightness, cx);
        cx.notify();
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
                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.retry_connection(window, cx)
                            }),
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
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.toggle_power(window, cx)
                        }),
                    )),
            )
    }

    fn render_notice(&self) -> Option<AnyElement> {
        if let ConnectionState::Unavailable { message, kind } = self.controller.state() {
            let (title, detail) = match kind {
                UnavailableKind::DeviceNotFound => (
                    "Keyboard not found",
                    "Check `lsusb -d 048d:` and the supported four-zone PIDs.".to_string(),
                ),
                UnavailableKind::PermissionDenied => (
                    "Permission denied",
                    "Install the udev rule, then reconnect.".to_string(),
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
        if let Some((title, error)) = match &self.fn_sync {
            FnSyncState::Unavailable(error) => Some(("Fn sync off", error)),
            FnSyncState::Unsaved(error) => Some(("Preset selection unsaved", error)),
            _ => None,
        } {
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
                            .child(title),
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
        self.startup_error.as_ref().map(|error| {
            div()
                .text_xs()
                .text_color(rgb(theme::WARNING))
                .child(error.clone())
                .into_any_element()
        })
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
            FnSyncState::Unsaved(_) => (rgb(theme::WARNING), "Fn+Space"),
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
                                        rgb(theme::TEXT)
                                    } else {
                                        rgb(theme::TEXT_DIM)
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
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.set_brightness(Brightness::Low, window, cx)
                        }),
                    ))
                    .child(segment(
                        "brightness-high",
                        "High",
                        brightness == Brightness::High,
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.set_brightness(Brightness::High, window, cx)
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
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.set_effect(candidate, window, cx)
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
                                cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.set_speed(candidate, window, cx)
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
                    .when(self.config.state().effect.uses_zone_colors(), |this| {
                        this.child(self.render_color_row(cx))
                    })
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
    let default = Config::default();
    let path = match paths::config_file() {
        Ok(path) => path,
        Err(error) => return (None, default, Some(error.to_string())),
    };
    match Config::load(&path) {
        Ok(config) => (Some(path), config, None),
        Err(ConfigError::NotFound { .. }) => {
            match ConfigTransaction::open(&path).and_then(|mut transaction| {
                transaction.save()?;
                Ok(transaction.config.clone())
            }) {
                Ok(config) => (Some(path), config, None),
                Err(error) => (Some(path), default, Some(error.to_string())),
            }
        }
        Err(error) => (Some(path), default, Some(error.to_string())),
    }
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
