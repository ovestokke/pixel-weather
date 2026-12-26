//! Deterministic visual snow model. Inputs are UTC seconds, °C and liquid-equivalent mm.
use crate::weather::Precipitation;

/// A constant rate over `[start_unix, end_unix)`. Divide period totals by their
/// duration in hours before supplying them. This is not `Conditions::intensity`.
#[derive(Clone, Copy, Debug)]
pub struct GroundInterval {
    pub start_unix: i64,
    pub end_unix: i64,
    pub temperature_c: f32,
    pub precipitation: Precipitation,
    pub mm_per_hour: f32,
}

/// A reusable checkpoint for one location. Persist both the timestamp and the
/// water equivalent, not the rounded display coverage. Default: bare at Unix epoch.
///
/// ```
/// use pixel_weather_core::{GroundState, GroundInterval, weather::Precipitation};
/// let base = GroundState::new(0, 0.0);
/// let forecast = [GroundInterval {
///     start_unix: 0, end_unix: 3600, temperature_c: -3.0,
///     precipitation: Precipitation::Snow, mm_per_hour: 2.0,
/// }];
/// let later = base.at(3600, forecast.iter().copied()).unwrap();
/// let earlier = base.at(1800, forecast.iter().copied()).unwrap();
/// assert_eq!((earlier.snow_mm(), later.snow_mm()), (1.0, 2.0));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundState {
    at_unix: i64,
    snow_mm: f64,
}

impl GroundState {
    pub fn new(at_unix: i64, snow_mm: f64) -> Self {
        Self {
            at_unix,
            snow_mm: if snow_mm.is_finite() {
                snow_mm.clamp(0., 100.)
            } else {
                0.
            },
        }
    }

    pub fn at_unix(self) -> i64 {
        self.at_unix
    }
    pub fn snow_mm(self) -> f64 {
        self.snow_mm
    }

    /// 0 = bare, 255 = continuous cover. Keep deeper snow in reserve for the thaw.
    pub fn coverage(self) -> u8 {
        (self.snow_mm * (255. / 5.)).round().min(255.) as u8
    }

    /// Replay chronological intervals from this immutable checkpoint, clipping
    /// overlaps and holding the last state across gaps. For backward navigation
    /// use the original checkpoint, not the result of a future preview.
    pub fn at(
        self,
        target_unix: i64,
        intervals: impl IntoIterator<Item = GroundInterval>,
    ) -> Option<Self> {
        if target_unix < self.at_unix {
            return None;
        }
        let mut cursor = self.at_unix;
        let mut snow = self.snow_mm;
        for interval in intervals {
            if interval.start_unix >= target_unix {
                break;
            }
            let start = cursor.max(interval.start_unix);
            let end = target_unix.min(interval.end_unix);
            if end <= start || !interval.temperature_c.is_finite() {
                continue;
            }
            let hours = end.abs_diff(start) as f64 / 3600.;
            let temp = f64::from(interval.temperature_c);
            let rate = if interval.mm_per_hour.is_finite() {
                f64::from(interval.mm_per_hour.max(0.))
            } else {
                0.
            };
            // Less snow sticks above zero; sleet leaves a smaller deposit.
            let sticking = (1. - temp.max(0.) / 2.).max(0.);
            let deposit = match interval.precipitation {
                Precipitation::Snow => rate * sticking,
                Precipitation::Sleet => rate * sticking * 0.3,
                _ => 0.,
            };
            let rain = if interval.precipitation == Precipitation::Rain {
                rate
            } else {
                0.
            };
            let melt = 0.15 * temp.max(0.) + 0.25 * rain;
            snow = (snow + (deposit - melt) * hours).clamp(0., 100.);
            cursor = end;
        }
        Some(Self::new(target_unix, snow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Precipitation::{None as Dry, Rain, Snow};

    fn hour(
        i: i64,
        temperature_c: f32,
        precipitation: Precipitation,
        mm_per_hour: f32,
    ) -> GroundInterval {
        GroundInterval {
            start_unix: i * 3600,
            end_unix: (i + 1) * 3600,
            temperature_c,
            precipitation,
            mm_per_hour,
        }
    }

    #[test]
    fn snow_lingers_until_warmth_or_rain_and_never_comes_from_cold() {
        let base = GroundState::default();
        let hours = [
            hour(0, -8., Dry, 0.),
            hour(1, -2., Snow, 2.),
            hour(2, -7., Dry, 0.),
            hour(3, 4., Dry, 0.),
            hour(4, 5., Rain, 4.),
        ];
        let at = |t| base.at(t, hours).unwrap().snow_mm();
        assert_eq!(at(3600), 0.);
        assert_eq!(at(5400), 1.);
        assert_eq!(at(7200), 2.);
        assert_eq!(at(10800), 2.);
        assert!((at(14400) - 1.4).abs() < 1e-8);
        assert_eq!(at(18000), 0.);
        assert_eq!(
            base.at(3600, [hour(0, -3., Snow, 0.)]).unwrap().coverage(),
            0
        );
    }

    #[test]
    fn seek_order_overlaps_and_restored_checkpoints_do_not_add_precipitation() {
        let base = GroundState::new(100, 0.5);
        let snow = hour(0, -4., Snow, 1.8);
        let series = [snow, snow, hour(2, -5., Snow, 2.)];
        let end = base.at(10800, series).unwrap();
        let middle = base.at(1800, series).unwrap();
        let restored = GroundState::new(middle.at_unix(), middle.snow_mm());
        assert_eq!(end, base.at(10800, series).unwrap());
        assert_eq!(end, restored.at(10800, series).unwrap());
        assert_eq!(base.at(7200, series), base.at(7200, [snow]));
        assert_eq!(middle.at(1800, series), Some(middle));
        assert!(end.at(0, series).is_none());
    }
}
