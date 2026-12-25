//! Platform-independent 256×190 indexed weather landscape renderer.

mod bryggene;
mod effects;
mod fjord;
mod hud;
mod munkegata;
mod panel_theme;
mod season;
mod tjern;
pub mod weather;

pub use bryggene::Bryggene;
pub use fjord::Fjord;
pub use hud::{Hud, HudLocale, TempUnit};
pub use munkegata::Munkegata;
pub use panel_theme::{PanelTheme, Rgb};
pub use season::Season;
pub use tjern::Tjern;

use weather::{Conditions, Sky};

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 190;
pub const DISPLAY_WIDTH: usize = 2 * WIDTH;
pub const DISPLAY_HEIGHT: usize = 2 * HEIGHT;
pub const DISPLAY_BYTES: usize = DISPLAY_WIDTH * DISPLAY_HEIGHT * 4;
pub const LOOP_SECONDS: f64 = 9.6;

/// Shared rendering contract implemented by every animated landscape motif.
pub trait Scene {
    fn set_season(&mut self, season: Season);
    fn set_hud(&mut self, hud: Hud);
    fn set_weather(&mut self, sky: Sky, conditions: Conditions);
    fn panel_theme(&self) -> PanelTheme;
    fn draw(&mut self, phase: f64);
    fn write_rgba(&self, out: &mut [u8]);
    fn write_rgba_2x(&self, out: &mut [u8]);
}

/// Known landscape motif identifiers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MotifKind {
    Fjord,
    Bryggene,
    Tjern,
    Munkegata,
}

impl MotifKind {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "fjord" => Some(Self::Fjord),
            "bryggene" => Some(Self::Bryggene),
            "tjern" => Some(Self::Tjern),
            "munkegata" => Some(Self::Munkegata),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fjord => "fjord",
            Self::Bryggene => "bryggene",
            Self::Tjern => "tjern",
            Self::Munkegata => "munkegata",
        }
    }

    pub fn is_implemented(self) -> bool {
        matches!(
            self,
            Self::Fjord | Self::Bryggene | Self::Tjern | Self::Munkegata
        )
    }

    pub fn build(self) -> Option<Motif> {
        match self {
            Self::Fjord => Some(Motif::Fjord(Box::default())),
            Self::Bryggene => Some(Motif::Bryggene(Box::default())),
            Self::Tjern => Some(Motif::Tjern(Box::default())),
            Self::Munkegata => Some(Motif::Munkegata(Box::default())),
        }
    }
}

/// Concrete multi-motif scene wrapper with static dispatch.
pub enum Motif {
    Fjord(Box<Fjord>),
    Bryggene(Box<Bryggene>),
    Tjern(Box<Tjern>),
    Munkegata(Box<Munkegata>),
}

impl Scene for Motif {
    fn set_season(&mut self, season: Season) {
        match self {
            Self::Fjord(scene) => scene.set_season(season),
            Self::Bryggene(scene) => scene.set_season(season),
            Self::Tjern(scene) => scene.set_season(season),
            Self::Munkegata(scene) => scene.set_season(season),
        }
    }

    fn set_hud(&mut self, hud: Hud) {
        match self {
            Self::Fjord(scene) => scene.set_hud(hud),
            Self::Bryggene(scene) => scene.set_hud(hud),
            Self::Tjern(scene) => scene.set_hud(hud),
            Self::Munkegata(scene) => scene.set_hud(hud),
        }
    }

    fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        match self {
            Self::Fjord(scene) => scene.set_weather(sky, conditions),
            Self::Bryggene(scene) => scene.set_weather(sky, conditions),
            Self::Tjern(scene) => scene.set_weather(sky, conditions),
            Self::Munkegata(scene) => scene.set_weather(sky, conditions),
        }
    }

    fn panel_theme(&self) -> PanelTheme {
        match self {
            Self::Fjord(scene) => scene.panel_theme(),
            Self::Bryggene(scene) => scene.panel_theme(),
            Self::Tjern(scene) => scene.panel_theme(),
            Self::Munkegata(scene) => scene.panel_theme(),
        }
    }

    fn draw(&mut self, phase: f64) {
        match self {
            Self::Fjord(scene) => scene.draw(phase),
            Self::Bryggene(scene) => scene.draw(phase),
            Self::Tjern(scene) => scene.draw(phase),
            Self::Munkegata(scene) => scene.draw(phase),
        }
    }

    fn write_rgba(&self, out: &mut [u8]) {
        match self {
            Self::Fjord(scene) => scene.write_rgba(out),
            Self::Bryggene(scene) => scene.write_rgba(out),
            Self::Tjern(scene) => scene.write_rgba(out),
            Self::Munkegata(scene) => scene.write_rgba(out),
        }
    }

    fn write_rgba_2x(&self, out: &mut [u8]) {
        match self {
            Self::Fjord(scene) => scene.write_rgba_2x(out),
            Self::Bryggene(scene) => scene.write_rgba_2x(out),
            Self::Tjern(scene) => scene.write_rgba_2x(out),
            Self::Munkegata(scene) => scene.write_rgba_2x(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motif_lookup_builds_all_scenes() {
        assert_eq!(MotifKind::parse("fjord"), Some(MotifKind::Fjord));
        assert_eq!(MotifKind::parse("bryggene"), Some(MotifKind::Bryggene));
        assert_eq!(MotifKind::parse("tjern"), Some(MotifKind::Tjern));
        assert_eq!(MotifKind::parse("munkegata"), Some(MotifKind::Munkegata));
        assert_eq!(MotifKind::parse("unknown"), None);
        let mut buf = vec![0; DISPLAY_BYTES];
        for kind in [
            MotifKind::Fjord,
            MotifKind::Bryggene,
            MotifKind::Tjern,
            MotifKind::Munkegata,
        ] {
            assert!(kind.is_implemented());
            let mut motif = kind.build().unwrap();
            motif.draw(0.0);
            motif.write_rgba_2x(&mut buf);
            assert_eq!(buf.len(), DISPLAY_BYTES);
        }
    }
}
