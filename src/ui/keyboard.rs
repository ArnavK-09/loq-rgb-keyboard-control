use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};
use gpui_kit::component::{h_flex, v_flex};

use crate::theme::{BACKGROUND, BORDER, KEY_BACKGROUND, TEXT_DIM};
use loq_rgb::lighting::Effect;

type ZoneSelectHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

#[derive(Clone, Copy)]
struct KeyDef {
    label: &'static str,
    span: u16,
    zone: usize,
}

#[derive(Clone, Copy)]
struct NumpadKey {
    label: &'static str,
    row: u16,
    col: u16,
    span: u16,
    row_span: u16,
}

const fn key(label: &'static str, span: u16, zone: usize) -> KeyDef {
    KeyDef { label, span, zone }
}

const fn gap(span: u16) -> KeyDef {
    KeyDef {
        label: "",
        span,
        zone: 0,
    }
}

const MAIN_ROWS: [&[KeyDef]; 5] = [
    &[
        key("`", 4, 0),
        key("1", 4, 0),
        key("2", 4, 0),
        key("3", 4, 0),
        key("4", 4, 0),
        key("5", 4, 1),
        key("6", 4, 1),
        key("7", 4, 1),
        key("8", 4, 1),
        key("9", 4, 1),
        key("0", 4, 2),
        key("-", 4, 2),
        key("=", 4, 2),
        key("Backspace", 8, 2),
    ],
    &[
        key("Tab", 6, 0),
        key("Q", 4, 0),
        key("W", 4, 0),
        key("E", 4, 0),
        key("R", 4, 1),
        key("T", 4, 1),
        key("Y", 4, 1),
        key("U", 4, 1),
        key("I", 4, 1),
        key("O", 4, 2),
        key("P", 4, 2),
        key("[", 4, 2),
        key("]", 4, 2),
        key("\\", 6, 2),
    ],
    &[
        key("Caps", 7, 0),
        key("A", 4, 0),
        key("S", 4, 0),
        key("D", 4, 0),
        key("F", 4, 1),
        key("G", 4, 1),
        key("H", 4, 1),
        key("J", 4, 1),
        key("K", 4, 1),
        key("L", 4, 2),
        key(";", 4, 2),
        key("'", 4, 2),
        key("Enter", 9, 2),
    ],
    &[
        key("Shift", 9, 0),
        key("Z", 4, 0),
        key("X", 4, 0),
        key("C", 4, 1),
        key("V", 4, 1),
        key("B", 4, 1),
        key("N", 4, 1),
        key("M", 4, 1),
        key(",", 4, 1),
        key(".", 4, 2),
        key("/", 4, 2),
        key("Shift", 11, 2),
    ],
    &[
        key("Ctrl", 5, 0),
        key("Fn", 4, 0),
        key("Win", 5, 0),
        key("Alt", 5, 0),
        key("Space", 31, 1),
        key("Alt", 5, 1),
        key("Ctrl", 5, 2),
    ],
];

const ARROW_ROWS: [&[KeyDef]; 5] = [
    &[gap(12)],
    &[gap(12)],
    &[gap(12)],
    &[gap(4), key("Up", 4, 2), gap(4)],
    &[key("Left", 4, 2), key("Down", 4, 2), key("Right", 4, 2)],
];

const NUMPAD_KEYS: [NumpadKey; 18] = [
    NumpadKey {
        label: "Num",
        row: 1,
        col: 1,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "/",
        row: 1,
        col: 5,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "*",
        row: 1,
        col: 9,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "-",
        row: 1,
        col: 13,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "7",
        row: 2,
        col: 1,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "8",
        row: 2,
        col: 5,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "9",
        row: 2,
        col: 9,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "+",
        row: 2,
        col: 13,
        span: 4,
        row_span: 2,
    },
    NumpadKey {
        label: "4",
        row: 3,
        col: 1,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "5",
        row: 3,
        col: 5,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "6",
        row: 3,
        col: 9,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "1",
        row: 4,
        col: 1,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "2",
        row: 4,
        col: 5,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "3",
        row: 4,
        col: 9,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "Enter",
        row: 4,
        col: 13,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "0",
        row: 5,
        col: 1,
        span: 8,
        row_span: 1,
    },
    NumpadKey {
        label: "Ins",
        row: 5,
        col: 9,
        span: 4,
        row_span: 1,
    },
    NumpadKey {
        label: "Del",
        row: 5,
        col: 13,
        span: 4,
        row_span: 1,
    },
];

#[derive(IntoElement)]
pub struct KeyboardView {
    colors: [Hsla; 4],
    brightness: f32,
    selected_zone: usize,
    effect: Effect,
    phase: f32,
    on_select: ZoneSelectHandler,
}

impl KeyboardView {
    pub fn new(
        colors: [Hsla; 4],
        brightness: f32,
        selected_zone: usize,
        effect: Effect,
        phase: f32,
        on_select: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            colors,
            brightness,
            selected_zone,
            effect,
            phase,
            on_select: Rc::new(on_select),
        }
    }

    fn effective_brightness(&self, zone: usize) -> f32 {
        let brightness = self.brightness.clamp(0.0, 1.0);
        if brightness <= 0.01 {
            return 0.0;
        }
        match self.effect {
            Effect::Static => brightness,
            Effect::Breath => {
                let pulse = 0.5 + 0.5 * self.phase.sin();
                brightness * (0.45 + 0.55 * pulse)
            }
            Effect::WaveLeft => {
                let wave = 0.5 + 0.5 * (self.phase + zone as f32 * 1.1).sin();
                brightness * (0.35 + 0.65 * wave)
            }
            Effect::WaveRight => {
                let wave = 0.5 + 0.5 * (self.phase - zone as f32 * 1.1).sin();
                brightness * (0.35 + 0.65 * wave)
            }
            Effect::Hue => brightness,
        }
    }

    fn effective_color(&self, color: Hsla, zone: usize) -> Hsla {
        let phase = self.phase / std::f32::consts::TAU;
        match self.effect {
            Effect::WaveLeft => Hsla {
                h: (phase + zone as f32 * 0.16).rem_euclid(1.0),
                s: 0.9,
                l: 0.58,
                a: 1.0,
            },
            Effect::WaveRight => Hsla {
                h: (phase - zone as f32 * 0.16).rem_euclid(1.0),
                s: 0.9,
                l: 0.58,
                a: 1.0,
            },
            Effect::Hue => Hsla {
                h: (phase + zone as f32 * 0.07).rem_euclid(1.0),
                s: 0.9,
                l: 0.58,
                a: 1.0,
            },
            _ => color,
        }
    }

    fn border_color(&self, color: Hsla, zone: usize) -> Hsla {
        let brightness = self.effective_brightness(zone);
        if brightness <= 0.01 {
            rgb(BORDER).into()
        } else {
            let color = self.effective_color(color, zone);
            let selected = zone == self.selected_zone;
            Hsla {
                h: color.h,
                s: color.s,
                l: if selected {
                    color.l.max(0.62)
                } else {
                    color.l.max(0.4)
                },
                a: if selected {
                    0.55 + brightness * 0.45
                } else {
                    0.18 + brightness * 0.42
                },
            }
        }
    }

    fn label_color(&self, color: Hsla, zone: usize) -> Hsla {
        let brightness = self.effective_brightness(zone);
        if brightness <= 0.01 {
            rgb(TEXT_DIM).into()
        } else {
            let color = self.effective_color(color, zone);
            Hsla {
                h: color.h,
                s: color.s,
                l: color.l.max(0.55),
                a: 0.55 + brightness * 0.45,
            }
        }
    }

    fn keycap(
        &self,
        label: &'static str,
        span: u16,
        zone: usize,
        unique_id: usize,
        row: Option<(i16, i16)>,
        column: Option<(i16, i16)>,
    ) -> AnyElement {
        let color = self.colors[zone];
        let select = self.on_select.clone();
        let mut keycap = div()
            .id(("key", unique_id))
            .h_full()
            .min_w(px(0.))
            .rounded(px(3.))
            .border_color(self.border_color(color, zone))
            .bg(rgb(KEY_BACKGROUND))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.label_color(color, zone))
            .text_size(px(10.))
            .child(label);

        keycap = keycap.border_1();

        if span == 0 {
            keycap = keycap.flex_grow(1.0).flex_basis(px(0.));
        } else {
            keycap = keycap.col_span(span);
        }

        if let Some((start, end)) = row {
            keycap = keycap.row_start(start).row_end(end);
        }
        if let Some((start, end)) = column {
            keycap = keycap.col_start(start).col_end(end);
        }

        keycap
            .on_click(move |_, window, cx| select(&zone, window, cx))
            .into_any_element()
    }

    fn flex_key(&self, label: &'static str, zone: usize, start_id: &mut usize) -> AnyElement {
        let id = *start_id;
        *start_id += 1;
        self.keycap(label, 0, zone, id, None, None)
    }

    fn top_row(&self, start_id: &mut usize) -> AnyElement {
        let mut main_keys = Vec::new();
        main_keys.push(self.flex_key("Esc", 0, start_id));
        for label in ["F1", "F2", "F3", "F4"] {
            main_keys.push(self.flex_key(label, 0, start_id));
        }
        for label in ["F5", "F6", "F7", "F8"] {
            main_keys.push(self.flex_key(label, 1, start_id));
        }
        for label in ["F9", "F10", "F11", "F12"] {
            main_keys.push(self.flex_key(label, 2, start_id));
        }
        let mut nav_keys = Vec::new();
        for (label, zone) in [("Ins", 2), ("PrtSc", 2), ("Del", 2)] {
            nav_keys.push(self.flex_key(label, zone, start_id));
        }
        let mut numpad_keys = Vec::new();
        for (label, zone) in [("Home", 3), ("End", 3), ("PgUp", 3), ("PgDn", 3)] {
            numpad_keys.push(self.flex_key(label, zone, start_id));
        }
        h_flex()
            .h_full()
            .gap(px(8.))
            .child(
                h_flex()
                    .flex_grow(15.0)
                    .flex_basis(px(0.))
                    .h_full()
                    .gap(px(3.))
                    .children(main_keys),
            )
            .child(
                h_flex()
                    .flex_grow(3.0)
                    .flex_basis(px(0.))
                    .h_full()
                    .gap(px(3.))
                    .children(nav_keys),
            )
            .child(
                h_flex()
                    .flex_grow(4.0)
                    .flex_basis(px(0.))
                    .h_full()
                    .gap(px(3.))
                    .children(numpad_keys),
            )
            .into_any_element()
    }

    fn section(
        &self,
        columns: u16,
        rows: &[&'static [KeyDef]],
        row_count: u16,
        start_id: &mut usize,
    ) -> AnyElement {
        let mut children = Vec::new();
        for row in rows {
            for definition in row.iter() {
                if definition.label.is_empty() {
                    children.push(div().col_span(definition.span).into_any_element());
                    continue;
                }
                let id = *start_id;
                *start_id += 1;
                children.push(self.keycap(
                    definition.label,
                    definition.span,
                    definition.zone,
                    id,
                    None,
                    None,
                ));
            }
        }
        div()
            .grid()
            .grid_cols(columns)
            .grid_rows(row_count)
            .gap(px(3.))
            .h_full()
            .children(children)
            .into_any_element()
    }
}

impl RenderOnce for KeyboardView {
    fn render(self, _: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut next_id = 0usize;
        let top = self.top_row(&mut next_id);
        let main = self.section(60, &MAIN_ROWS, 5, &mut next_id);
        let arrows = self.section(12, &ARROW_ROWS, 5, &mut next_id);

        v_flex()
            .size_full()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BACKGROUND))
            .p(px(12.))
            .gap(px(3.))
            .child(div().flex_grow(0.6).flex_basis(px(0.)).child(top))
            .child(
                h_flex()
                    .flex_grow(5.0)
                    .flex_basis(px(0.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_grow(15.0)
                            .flex_basis(px(0.))
                            .h_full()
                            .child(main),
                    )
                    .child(
                        div()
                            .flex_grow(3.0)
                            .flex_basis(px(0.))
                            .h_full()
                            .child(arrows),
                    )
                    .child(
                        div()
                            .flex_grow(4.0)
                            .flex_basis(px(0.))
                            .h_full()
                            .grid()
                            .grid_cols(16)
                            .grid_rows(5)
                            .gap(px(3.))
                            .children(NUMPAD_KEYS.iter().map(|key| {
                                let id = next_id;
                                next_id += 1;
                                self.keycap(
                                    key.label,
                                    key.span,
                                    key.zone(),
                                    id,
                                    Some((key.row as i16, (key.row + key.row_span) as i16)),
                                    Some((key.col as i16, (key.col + key.span) as i16)),
                                )
                            })),
                    ),
            )
    }
}

impl NumpadKey {
    const fn zone(&self) -> usize {
        3
    }
}
