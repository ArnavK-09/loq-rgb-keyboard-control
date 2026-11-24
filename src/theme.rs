use gpui::{px, rgb};
use gpui_kit::component::{Theme, ThemeMode};

pub const BACKGROUND: u32 = 0x0a0a0b;
pub const SURFACE: u32 = 0x111113;
pub const SURFACE_RAISED: u32 = 0x17171a;
pub const SURFACE_HOVER: u32 = 0x1d1d20;
pub const KEY_BACKGROUND: u32 = 0x0d0d10;
pub const BORDER: u32 = 0x27272b;
pub const BORDER_STRONG: u32 = 0x3a3a40;
pub const TEXT: u32 = 0xf4f4f5;
pub const TEXT_MUTED: u32 = 0x9a9aa2;
pub const TEXT_DIM: u32 = 0x68686f;
pub const ACCENT: u32 = 0xffffff;
pub const SUCCESS: u32 = 0x6ee7a8;
pub const WARNING: u32 = 0xf2c14e;
pub const DANGER: u32 = 0xf07a7a;

pub fn apply(cx: &mut gpui_kit::App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.colors.background = rgb(BACKGROUND).into();
        theme.colors.foreground = rgb(TEXT).into();
        theme.colors.border = rgb(BORDER).into();
        theme.colors.input = rgb(BORDER_STRONG).into();
        theme.colors.muted = rgb(SURFACE_RAISED).into();
        theme.colors.muted_foreground = rgb(TEXT_MUTED).into();
        theme.colors.primary = rgb(ACCENT).into();
        theme.colors.primary_hover = rgb(0xe8e8ea).into();
        theme.colors.primary_active = rgb(0xd6d6d9).into();
        theme.colors.primary_foreground = rgb(BACKGROUND).into();
        theme.colors.accent = rgb(SURFACE_RAISED).into();
        theme.colors.accent_foreground = rgb(TEXT).into();
        theme.colors.ring = rgb(0x4a4a52).into();
        theme.colors.popover = rgb(SURFACE_RAISED).into();
        theme.colors.popover_foreground = rgb(TEXT).into();
        theme.colors.list = rgb(SURFACE_RAISED).into();
        theme.colors.list_hover = rgb(SURFACE_HOVER).into();
        theme.colors.list_active = rgb(SURFACE_HOVER).into();
        theme.colors.list_active_border = rgb(ACCENT).into();
        theme.colors.button = rgb(SURFACE_RAISED).into();
        theme.colors.button_hover = rgb(SURFACE_HOVER).into();
        theme.colors.button_active = rgb(0x222225).into();
        theme.colors.button_foreground = rgb(TEXT).into();
        theme.colors.slider_bar = rgb(ACCENT).into();
        theme.colors.slider_thumb = rgb(ACCENT).into();
        theme.colors.scrollbar = rgb(BORDER).into();
        theme.colors.scrollbar_thumb = rgb(BORDER_STRONG).into();
        theme.colors.success = rgb(SUCCESS).into();
        theme.colors.warning = rgb(WARNING).into();
        theme.colors.danger = rgb(DANGER).into();
        theme.colors.info = rgb(TEXT_MUTED).into();
        theme.radius = px(6.);
        theme.radius_lg = px(8.);
        theme.font_family = "Adwaita Sans".into();
    });
}
