//! Weather inputs shared by scenes. Angles are in degrees.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Precipitation {
    #[default]
    None,
    Rain,
    Sleet,
    Snow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions {
    /// Cloud cover (0–1) and wind speed (m/s).
    pub cloud: f32,
    pub wind: f32,
    pub precipitation: Precipitation,
    /// Light (0) to heavy (1); only used when precipitation is present.
    pub intensity: f32,
    pub fog: bool,
    pub thunder: bool,
    /// Sustained sub-zero cold where calm inland water can freeze over.
    pub frozen: bool,
    /// Cool weather (<= 6 °C) where woodstoves and chimneys are lit.
    pub chilly: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub sun_elevation: f64,
    /// Negative east of the meridian (morning), positive west (evening).
    pub sun_hour_angle: f64,
    pub moon_elevation: f64,
    pub moon_hour_angle: f64,
    /// Synodic phase, 0 = new, 0.5 = full, 1 = new.
    pub moon_phase: f64,
}

impl Sky {
    /// Approximate geometric positions for visual lighting, not event predictions.
    /// `unix_seconds` is UTC; longitude is positive east of Greenwich.
    pub fn at(unix_seconds: f64, latitude: f64, longitude: f64) -> Self {
        let days = unix_seconds / 86400.0 - 10957.5; // days since J2000.0
        let sun_anomaly = (357.529 + 0.98560028 * days).to_radians();
        let sun_lon = 280.459
            + 0.98564736 * days
            + 1.915 * sun_anomaly.sin()
            + 0.020 * (2.0 * sun_anomaly).sin();
        let sidereal = 280.46061837 + 360.98564736629 * days + longitude;
        let tilt = (23.439 - 0.00000036 * days).to_radians();
        let horizontal = |lon: f64, lat: f64| {
            let (sin_lon, cos_lon) = lon.to_radians().sin_cos();
            let (sin_lat, cos_lat) = lat.to_radians().sin_cos();
            let (sin_tilt, cos_tilt) = tilt.sin_cos();
            let ra = (sin_lon * cos_tilt * cos_lat - sin_lat * sin_tilt)
                .atan2(cos_lon * cos_lat)
                .to_degrees();
            let decl = (sin_lat * cos_tilt + cos_lat * sin_tilt * sin_lon).asin();
            let hour_angle = (sidereal - ra + 180.0).rem_euclid(360.0) - 180.0;
            let (sin_place, cos_place) = latitude.to_radians().sin_cos();
            let elev = (sin_place * decl.sin()
                + cos_place * decl.cos() * hour_angle.to_radians().cos())
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees();
            (elev, hour_angle)
        };
        let (sun_elevation, sun_hour_angle) = horizontal(sun_lon, 0.0);
        // Largest terms of the lunar ecliptic position suffice for a pixel disc.
        let moon_mean_lon = 218.316 + 13.176396 * days;
        let moon_anomaly = (134.963 + 13.064993 * days).to_radians();
        let elongation = (297.850 + 12.190749 * days).to_radians();
        let argument_lat = (93.272 + 13.229350 * days).to_radians();
        let moon_lon = moon_mean_lon
            + 6.289 * moon_anomaly.sin()
            + 1.274 * (2.0 * elongation - moon_anomaly).sin()
            + 0.658 * (2.0 * elongation).sin();
        let moon_lat = 5.128 * argument_lat.sin();
        let (moon_elevation, moon_hour_angle) = horizontal(moon_lon, moon_lat);
        Self {
            sun_elevation,
            sun_hour_angle,
            moon_elevation,
            moon_hour_angle,
            moon_phase: ((moon_lon - sun_lon) / 360.0).rem_euclid(1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_lighting_at_the_arctic_circle() {
        let summer_noon = 1_750_507_200.0; // 2025-06-21 12:00 UTC
        let winter_noon = summer_noon + 183.0 * 86400.0;
        let noon = Sky::at(summer_noon, 78.22, 15.65);
        let midnight = Sky::at(summer_noon - 43200.0, 78.22, 15.65);
        assert!(noon.sun_elevation > midnight.sun_elevation && midnight.sun_elevation > 10.0);
        assert!(Sky::at(winter_noon, 78.22, 15.65).sun_elevation < -10.0);
        let trondheim = Sky::at(summer_noon - 6.0 * 3600.0, 63.43, 10.39);
        assert!(trondheim.sun_hour_angle < 0.0 && trondheim.sun_elevation > 15.0);
        assert!((0.0..1.0).contains(&trondheim.moon_phase));
    }
}
