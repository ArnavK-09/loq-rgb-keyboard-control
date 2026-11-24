use crate::lighting::{Effect, LightingState, ZONE_COUNT};

pub const REPORT_ID: u8 = 0xcc;
pub const REPORT_LEN: usize = 33;

const EFFECT_OFF: u8 = 0x00;
const HEADER: u8 = 0x16;
const ZONE_COLORS_START: usize = 5;
const WAVE_RTL_INDEX: usize = 18;
const WAVE_LTR_INDEX: usize = 19;

pub fn report(state: &LightingState) -> [u8; REPORT_LEN] {
    let state = state.normalized();
    let mut report = [0u8; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1] = HEADER;

    if !state.enabled {
        report[2] = EFFECT_OFF;
        report[3] = 1;
        report[4] = 0;
        return report;
    }

    report[2] = state.effect.code();
    report[3] = state.speed;
    report[4] = state.brightness.code();

    if state.effect.uses_zone_colors() {
        for (zone, color) in state.zones.iter().enumerate().take(ZONE_COUNT) {
            let start = ZONE_COLORS_START + zone * 3;
            report[start] = color.r;
            report[start + 1] = color.g;
            report[start + 2] = color.b;
        }
    }

    if matches!(state.effect, Effect::WaveLeft | Effect::WaveRight) {
        let (rtl, ltr) = state.effect.wave_flags();
        report[WAVE_RTL_INDEX] = rtl;
        report[WAVE_LTR_INDEX] = ltr;
    }

    report
}

#[cfg(test)]
mod tests {
    use crate::lighting::{Brightness, Effect, LightingState, Rgb};

    use super::{REPORT_LEN, report};

    #[test]
    fn builds_static_zone_report() {
        let state = LightingState {
            zones: [
                Rgb::new(255, 0, 0),
                Rgb::new(0, 255, 0),
                Rgb::new(0, 0, 255),
                Rgb::new(255, 255, 255),
            ],
            brightness: Brightness::High,
            effect: Effect::Static,
            speed: 2,
            enabled: true,
        };
        let payload = report(&state);
        assert_eq!(payload.len(), REPORT_LEN);
        assert_eq!(&payload[0..5], &[0xcc, 0x16, 0x01, 0x02, 0x02]);
        assert_eq!(
            &payload[5..17],
            &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]
        );
        assert!(payload[17..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn builds_wave_report_with_direction_flags() {
        let state = LightingState {
            effect: Effect::WaveLeft,
            speed: 4,
            ..LightingState::default()
        };
        let payload = report(&state);
        assert_eq!(payload[2], 0x04);
        assert_eq!(payload[3], 4);
        assert_eq!(payload[18], 0);
        assert_eq!(payload[19], 1);
        assert!(payload[5..17].iter().all(|byte| *byte == 0));

        let right = report(&LightingState {
            effect: Effect::WaveRight,
            ..state
        });
        assert_eq!(right[18], 1);
        assert_eq!(right[19], 0);
    }

    #[test]
    fn builds_off_report_without_colors() {
        let state = LightingState {
            enabled: false,
            ..LightingState::default()
        };
        let payload = report(&state);
        assert_eq!(&payload[0..5], &[0xcc, 0x16, 0x00, 0x01, 0x00]);
        assert!(payload[5..].iter().all(|byte| *byte == 0));
    }
}
