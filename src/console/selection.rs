//! UEFI text console mode selection.

const SYSTEM_FONT_WIDTH: u64 = 8;
const SYSTEM_FONT_HEIGHT: u64 = 19;
const HORIZONTAL_MAX_OK: u32 = 1920;
const VERTICAL_MAX_OK: u32 = 1080;
const VIEWPORT_RATIO: u64 = 10;
const FIRST_FIRMWARE_MODE: usize = 2;
const SECOND_FIRMWARE_MODE: usize = 1;
const FALLBACK_MODE: usize = 0;

/// Requested console mode policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Policy {
    /// Keep the firmware-selected mode when it is valid.
    Keep,
    /// Use systemd-boot's heuristic to pick a mode.
    Auto,
    /// Use the highest-numbered mode reported by the firmware.
    Max,
    /// Use a specific mode index.
    Index(usize),
}

/// A text console mode as reported by the firmware.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextMode {
    /// Firmware mode index.
    pub index: usize,
    /// Number of character columns.
    pub columns: usize,
    /// Number of character rows.
    pub rows: usize,
}

/// Selects a firmware text mode index.
#[must_use = "the selected mode index must be applied to the console"]
pub(super) fn choose(
    policy: Policy,
    current: Option<TextMode>,
    modes: &[TextMode],
    screen: Option<(u32, u32)>,
) -> Option<usize> {
    if modes.is_empty() {
        return None;
    }

    match policy {
        Policy::Keep => valid_current(current, modes).or_else(|| first_mode(modes)),
        Policy::Auto => auto_mode(current, modes, screen),
        Policy::Max => modes
            .iter()
            .max_by_key(|mode| mode.index)
            .map(|mode| mode.index),
        Policy::Index(index) => modes
            .iter()
            .find(|mode| mode.index == index)
            .map(|mode| mode.index)
            .or_else(|| first_mode(modes)),
    }
}

fn auto_mode(
    current: Option<TextMode>,
    modes: &[TextMode],
    screen: Option<(u32, u32)>,
) -> Option<usize> {
    if let (Some(current_index), Some((width, height))) = (valid_current(current, modes), screen) {
        let keep = if width <= HORIZONTAL_MAX_OK && height <= VERTICAL_MAX_OK {
            true
        } else {
            keep_large_screen_mode(current_index, modes, width, height)
        };

        if keep {
            return Some(current_index);
        }
    }

    [FIRST_FIRMWARE_MODE, SECOND_FIRMWARE_MODE, FALLBACK_MODE]
        .into_iter()
        .find_map(|wanted| {
            modes
                .iter()
                .find(|mode| mode.index == wanted)
                .map(|mode| mode.index)
        })
        .or_else(|| first_mode(modes))
}

fn keep_large_screen_mode(
    current_index: usize,
    modes: &[TextMode],
    width: u32,
    height: u32,
) -> bool {
    let Some(area) = modes
        .iter()
        .find(|mode| mode.index == current_index)
        .and_then(|mode| text_area(*mode))
    else {
        return false;
    };

    area != 0 && screen_area((width, height)) < area.saturating_mul(VIEWPORT_RATIO)
}

fn valid_current(current: Option<TextMode>, modes: &[TextMode]) -> Option<usize> {
    current
        .filter(|current| modes.iter().any(|mode| mode.index == current.index))
        .map(|current| current.index)
}

fn first_mode(modes: &[TextMode]) -> Option<usize> {
    modes.first().map(|mode| mode.index)
}

fn text_area(mode: TextMode) -> Option<u64> {
    let columns = u64::try_from(mode.columns).ok()?;
    let rows = u64::try_from(mode.rows).ok()?;

    SYSTEM_FONT_WIDTH
        .checked_mul(SYSTEM_FONT_HEIGHT)?
        .checked_mul(columns)?
        .checked_mul(rows)
}

fn screen_area((width, height): (u32, u32)) -> u64 {
    u64::from(width).saturating_mul(u64::from(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODE_80_25: TextMode = TextMode {
        index: 0,
        columns: 80,
        rows: 25,
    };
    const MODE_80_50: TextMode = TextMode {
        index: 1,
        columns: 80,
        rows: 50,
    };
    const MODE_160_50: TextMode = TextMode {
        index: 2,
        columns: 160,
        rows: 50,
    };
    const MODE_240_67: TextMode = TextMode {
        index: 3,
        columns: 240,
        rows: 67,
    };

    const ALL_MODES: [TextMode; 4] = [MODE_80_25, MODE_80_50, MODE_160_50, MODE_240_67];

    #[test]
    fn keep_uses_valid_current_mode() {
        assert_eq!(
            choose(Policy::Keep, Some(MODE_160_50), &ALL_MODES, None),
            Some(2)
        );
    }

    #[test]
    fn keep_falls_back_when_current_mode_is_invalid() {
        let invalid = TextMode {
            index: 99,
            columns: 80,
            rows: 25,
        };

        assert_eq!(
            choose(Policy::Keep, Some(invalid), &ALL_MODES, None),
            Some(0)
        );
    }

    #[test]
    fn max_uses_highest_mode_index() {
        assert_eq!(choose(Policy::Max, None, &ALL_MODES, None), Some(3));
    }

    #[test]
    fn index_uses_requested_mode() {
        assert_eq!(choose(Policy::Index(2), None, &ALL_MODES, None), Some(2));
    }

    #[test]
    fn index_falls_back_to_first_mode() {
        assert_eq!(choose(Policy::Index(99), None, &ALL_MODES, None), Some(0));
    }

    #[test]
    fn auto_keeps_current_mode_at_full_hd() {
        assert_eq!(
            choose(
                Policy::Auto,
                Some(MODE_80_25),
                &ALL_MODES,
                Some((1920, 1080))
            ),
            Some(0)
        );
    }

    #[test]
    fn auto_keeps_large_text_viewport_on_4k() {
        assert_eq!(
            choose(
                Policy::Auto,
                Some(MODE_240_67),
                &ALL_MODES,
                Some((3840, 2160))
            ),
            Some(3)
        );
    }

    #[test]
    fn auto_switches_small_text_viewport_on_4k() {
        assert_eq!(
            choose(
                Policy::Auto,
                Some(MODE_80_25),
                &ALL_MODES,
                Some((3840, 2160))
            ),
            Some(2)
        );
    }

    #[test]
    fn auto_without_screen_uses_first_firmware_mode() {
        assert_eq!(
            choose(Policy::Auto, Some(MODE_80_25), &ALL_MODES, None),
            Some(2)
        );
    }

    #[test]
    fn auto_falls_back_to_80x50() {
        assert_eq!(
            choose(
                Policy::Auto,
                Some(MODE_80_25),
                &[MODE_80_25, MODE_80_50],
                Some((3840, 2160))
            ),
            Some(1)
        );
    }

    #[test]
    fn auto_falls_back_to_80x25() {
        assert_eq!(
            choose(
                Policy::Auto,
                Some(MODE_80_25),
                &[MODE_80_25],
                Some((3840, 2160))
            ),
            Some(0)
        );
    }

    #[test]
    fn no_modes_returns_none() {
        assert_eq!(choose(Policy::Auto, None, &[], None), None);
    }
}
