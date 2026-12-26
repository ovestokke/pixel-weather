//! Optional native-grid forecast overlay. It uses two existing scene inks.

use crate::WIDTH;

const TEXT: u8 = 31;
const SHADOW: u8 = 14;
pub(crate) const HUD_ROWS: usize = 42;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum HudLocale {
    #[default]
    Norwegian,
    English,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TempUnit {
    #[default]
    Celsius,
    Kelvin,
}

pub struct Hud {
    ink: Vec<(usize, u8)>,
    sky_gap: (i32, i32),
}

impl Hud {
    /// Temperature in Celsius, wind speed in m/s and direction the wind comes from.
    pub fn new(place: &str, weather: Option<(f32, f32, Option<f32>)>) -> Self {
        Self::with_options(place, weather, HudLocale::default(), TempUnit::default())
    }

    /// Choose the language for wind direction and numeric punctuation.
    pub fn localized(
        place: &str,
        weather: Option<(f32, f32, Option<f32>)>,
        locale: HudLocale,
    ) -> Self {
        Self::with_options(place, weather, locale, TempUnit::default())
    }

    /// Choose language and temperature unit (Celsius or Kelvin).
    pub fn with_options(
        place: &str,
        weather: Option<(f32, f32, Option<f32>)>,
        locale: HudLocale,
        unit: TempUnit,
    ) -> Self {
        let mut layer = [u8::MAX; WIDTH * HUD_ROWS];
        let temp = weather.and_then(|(t, _, _)| {
            t.is_finite().then(|| match unit {
                TempUnit::Celsius => (t.round().clamp(-999.0, 999.0) as i32).to_string(),
                TempUnit::Kelvin => ((t + 273.15).round().clamp(0.0, 999.0) as i32).to_string(),
            })
        });
        let temp_glyphs: Vec<_> = temp.as_deref().unwrap_or("").chars().collect();
        let scale = 4;
        let temp_left =
            WIDTH - 10 - if temp.is_some() { 14 } else { 0 } - text_width(temp_glyphs.len(), scale);
        let room = (temp_left - 18).min(112);
        let mut name: Vec<_> = place
            .trim()
            .chars()
            .flat_map(char::to_uppercase)
            .take(43)
            .collect();
        let title_scale = if text_width(name.len(), 2) <= room {
            2
        } else {
            1
        };
        let limit = (room + title_scale) / (6 * title_scale);
        if name.len() > limit {
            name.truncate(limit.saturating_sub(1));
            name.push('…');
        }
        let title_y = if title_scale == 2 { 10 } else { 14 };
        paint(&mut layer, &name, 10, title_y, title_scale, false);
        let mut left_edge = 10 + text_width(name.len(), title_scale);
        if let Some((_, speed, direction)) = weather {
            if speed.is_finite() {
                let wind: Vec<_> = wind_label(speed.clamp(0.0, 999.9), direction, locale)
                    .chars()
                    .collect();
                paint(&mut layer, &wind, 10, 29, 1, false);
                left_edge = left_edge.max(10 + text_width(wind.len(), 1));
            }
            if temp.is_some() {
                paint(&mut layer, &temp_glyphs, temp_left, 8, scale, true);
                match unit {
                    TempUnit::Celsius => paint(&mut layer, &['°'], WIDTH - 20, 8, 2, false),
                    TempUnit::Kelvin => paint(&mut layer, &['K'], WIDTH - 20, 22, 2, false),
                }
            }
        }
        Self {
            ink: layer
                .into_iter()
                .enumerate()
                .filter(|&(_, ink)| ink != u8::MAX)
                .collect(),
            sky_gap: (left_edge as i32, temp_left as i32),
        }
    }

    /// Horizontal space between labels for celestial bodies in the HUD rows.
    pub fn sky_gap(&self) -> (i32, i32) {
        self.sky_gap
    }

    /// Draw the overlay last, on a native-resolution indexed frame.
    pub fn draw(&self, pixels: &mut [u8]) {
        for &(i, ink) in &self.ink {
            pixels[i] = ink;
        }
    }
}

fn wind_label(speed: f32, direction: Option<f32>, locale: HudLocale) -> String {
    let mut label = format!("{speed:.1} M/S");
    let (from, names) = match locale {
        HudLocale::Norwegian => {
            label = label.replace('.', ",");
            (
                " FRA ",
                [
                    "N", "NNØ", "NØ", "ØNØ", "Ø", "ØSØ", "SØ", "SSØ", "S", "SSV", "SV", "VSV", "V",
                    "VNV", "NV", "NNV",
                ],
            )
        }
        HudLocale::English => (
            " FROM ",
            [
                "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W",
                "WNW", "NW", "NNW",
            ],
        ),
    };
    if let Some(dir) = direction.filter(|d| d.is_finite()) {
        label.push_str(from);
        label.push_str(names[(dir.rem_euclid(360.0) / 22.5).round() as usize % names.len()]);
    }
    label
}

fn text_width(glyphs: usize, scale: usize) -> usize {
    (glyphs * 6).saturating_sub(1) * scale
}

fn paint(layer: &mut [u8], text: &[char], left: usize, top: usize, scale: usize, bold: bool) {
    let mut ink = Vec::new();
    for (letter, &c) in text.iter().enumerate() {
        for (row, bits) in glyph(c, bold).into_iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) == 0 {
                    continue;
                }
                let x = left + (letter * 6 + col) * scale;
                let y = top + row * scale;
                for py in y..y + scale {
                    for px in x..x + scale {
                        if px > 0 && px + 1 < WIDTH && py > 0 && py + 2 < HUD_ROWS {
                            ink.push(py * WIDTH + px);
                        }
                    }
                }
            }
        }
    }
    for &i in &ink {
        for j in [
            i - 1,
            i + 1,
            i - WIDTH,
            i + WIDTH,
            i + WIDTH + 1,
            i + WIDTH * 2 + 1,
        ] {
            if layer[j] != TEXT {
                layer[j] = SHADOW;
            }
        }
    }
    for i in ink {
        layer[i] = TEXT;
    }
}

// Pixel glyphs adapted from the project's native-grid prototype font.
fn glyph(c: char, bold: bool) -> [u8; 7] {
    if bold {
        match c {
            '0' => return [14, 27, 27, 27, 27, 27, 14],
            '1' => return [6, 14, 6, 6, 6, 6, 15],
            '2' => return [14, 27, 3, 6, 12, 24, 31],
            '3' => return [30, 3, 3, 14, 3, 3, 30],
            '4' => return [27, 27, 27, 31, 3, 3, 3],
            '5' => return [31, 24, 24, 30, 3, 3, 30],
            '6' => return [15, 24, 24, 30, 27, 27, 14],
            '7' => return [31, 3, 6, 6, 12, 12, 12],
            '8' => return [14, 27, 27, 14, 27, 27, 14],
            '9' => return [14, 27, 27, 15, 3, 3, 30],
            '-' => return [0, 0, 0, 31, 0, 0, 0],
            _ => {}
        }
    }
    match c {
        'A' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' | 'Ç' => [15, 16, 16, 16, 16, 16, 15],
        'D' | 'Ð' => [30, 17, 17, 17, 17, 17, 30],
        'E' | 'È' | 'É' | 'Ê' | 'Ë' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [15, 16, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' | 'Ì' | 'Í' | 'Î' | 'Ï' => [31, 4, 4, 4, 4, 4, 31],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' | 'Ñ' => [17, 25, 21, 19, 17, 17, 17],
        'O' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' | 'Ù' | 'Ú' | 'Û' | 'Ü' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' | 'Ý' | 'Ÿ' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        'Æ' => [6, 9, 9, 31, 9, 9, 11],
        'Ø' => [15, 19, 21, 25, 17, 17, 14],
        'Å' => [4, 10, 4, 14, 17, 17, 17],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [14, 16, 30, 17, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '-' => [0, 0, 0, 14, 0, 0, 0],
        '/' => [1, 2, 2, 4, 8, 8, 16],
        '°' => [14, 17, 17, 14, 0, 0, 0],
        ',' => [0, 0, 0, 0, 6, 6, 4],
        '.' => [0, 0, 0, 0, 0, 6, 6],
        '…' => [0, 0, 0, 0, 0, 0, 21],
        '’' | '\'' => [4, 4, 8, 0, 0, 0, 0],
        ' ' => [0; 7],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlays_are_clipped_and_wind_is_incoming() {
        assert_eq!(
            wind_label(7.3, Some(245.0), HudLocale::Norwegian),
            "7,3 M/S FRA VSV"
        );
        assert_eq!(
            wind_label(7.3, Some(245.0), HudLocale::English),
            "7.3 M/S FROM WSW"
        );
        assert_eq!(
            wind_label(7.3, Some(359.0), HudLocale::English),
            "7.3 M/S FROM N"
        );
        assert_eq!(wind_label(7.3, None, HudLocale::English), "7.3 M/S");
        assert_eq!(
            wind_label(7.3, Some(f32::NAN), HudLocale::English),
            "7.3 M/S"
        );
        let nan_temp = Hud::new("Trondheim", Some((f32::NAN, 4.0, Some(f32::NAN))));
        assert!(nan_temp.ink.iter().all(|&(i, _)| i % WIDTH < 200));
        let kelvin = Hud::with_options(
            "Trondheim",
            Some((0.0, 4.0, Some(180.0))),
            HudLocale::Norwegian,
            TempUnit::Kelvin,
        );
        assert!(
            kelvin
                .ink
                .iter()
                .any(|&(i, v)| v == TEXT && i % WIDTH >= WIDTH - 20 && i / WIDTH >= 22)
        );
        let hud = Hud::new(
            "Gløshaugen og Øvre Ås mot Trondheimsfjorden",
            Some((-23.0, 16.0, Some(245.0))),
        );
        assert!(!hud.ink.is_empty());
        assert!(
            hud.ink
                .iter()
                .all(|&(i, v)| i < WIDTH * HUD_ROWS && [TEXT, SHADOW].contains(&v))
        );
        assert!(hud.ink.iter().any(|&(i, _)| i % WIDTH > 200));
    }
}
