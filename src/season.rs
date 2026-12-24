//! Optional calendar overlays, independent of forecast conditions.

use crate::WIDTH;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Season {
    #[default]
    Plain,
    Christmas,
}

impl Season {
    /// Use the date of the hour shown by the panel (system-local in Noctalia).
    pub fn for_date(month: u32, day: u32) -> Self {
        match (month, day) {
            (12, 20..=31) | (1, 1..=4) => Self::Christmas,
            _ => Self::Plain,
        }
    }
}

// Fjord's approved art has no pixels at palette index 17. The lit tips below
// are attached to the spruce rooted at (28, 181), not to the water behind it.
pub(crate) const AMBER: u8 = 17;
const LIGHTS: [(usize, usize); 8] = [
    (28, 152),
    (26, 154),
    (29, 155),
    (27, 158),
    (30, 159),
    (25, 161),
    (28, 162),
    (30, 164),
];

// Coordinates in overlay-0, before applying the sailboat's one-pixel bob.
const BOAT_LIGHTS: [(usize, usize); 11] = [
    // Star at the masthead.
    (91, 121),
    (90, 122),
    (91, 122),
    (92, 122),
    (91, 123),
    // String along the sloping edge of the mainsail.
    (89, 126),
    (87, 130),
    (85, 134),
    (83, 138),
    (80, 142),
    (77, 146),
];

pub(crate) fn decorate_fjord(pixels: &mut [u8], palette: &mut [[u8; 8]; 32], boat_bob: usize) {
    palette[AMBER as usize] = [235, 170, 92, 255, 235, 170, 92, 255];
    for (x, y) in LIGHTS {
        pixels[y * WIDTH + x] = AMBER;
    }
    for (x, y) in [
        (28, 146),
        (27, 147),
        (28, 147),
        (29, 147),
        (28, 148),
        (28, 149),
    ] {
        pixels[y * WIDTH + x] = AMBER;
    }
    for (x, y) in BOAT_LIGHTS {
        pixels[(y + boat_bob) * WIDTH + x] = AMBER;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn christmas_wraps_across_new_year_only_in_its_window() {
        for (month, day) in [(12, 20), (12, 31), (1, 1), (1, 4)] {
            assert_eq!(Season::for_date(month, day), Season::Christmas);
        }
        for (month, day) in [(12, 19), (1, 5), (6, 24)] {
            assert_eq!(Season::for_date(month, day), Season::Plain);
        }
    }
}
