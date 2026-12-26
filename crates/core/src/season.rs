//! Optional calendar overlays, independent of forecast conditions.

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
