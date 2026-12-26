//! Platform-independent indexed rendering and weather simulation. No bundled artwork.

pub mod effects;
mod geography;
pub use geography::{SceneGeo, ScenePlace, select_scene};
mod ground;
pub use ground::{GroundInterval, GroundState};
mod hud;
mod panel_theme;
mod registry;
mod season;
pub mod weather;

pub use hud::{Hud, HudLocale, TempUnit};
pub use panel_theme::{PanelTheme, Rgb};
pub use registry::{SceneDescriptor, SceneRegistry};
pub use season::Season;

use weather::{Conditions, Sky};

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 190;
/// Byte count of a tightly packed 256×190 RGBA8 frame, top row first.
pub const FRAME_BYTES: usize = WIDTH * HEIGHT * 4;
pub const DISPLAY_WIDTH: usize = 2 * WIDTH;
pub const DISPLAY_HEIGHT: usize = 2 * HEIGHT;
pub const DISPLAY_BYTES: usize = DISPLAY_WIDTH * DISPLAY_HEIGHT * 4;
pub const LOOP_SECONDS: f64 = 9.6;

/// Shared rendering contract implemented by every animated landscape motif.
///
/// The default state is the reference artwork. Set the optional HUD before
/// weather so that the sky can reserve space for its labels. Reapply weather
/// when the forecast, time or HUD layout changes, not on every animation tick.
pub trait Scene {
    fn set_season(&mut self, season: Season);
    fn set_hud(&mut self, hud: Hud);
    fn set_weather(&mut self, sky: Sky, conditions: Conditions);
    /// Apply an already evaluated ground snapshot. Never integrate in `draw`.
    /// Existing scene providers may ignore accumulated snow.
    fn set_weather_with_ground(&mut self, sky: Sky, conditions: Conditions, _ground: GroundState) {
        self.set_weather(sky, conditions);
    }
    fn panel_theme(&self) -> PanelTheme;
    /// Render at a finite phase in radians. One turn lasts `LOOP_SECONDS`.
    fn draw(&mut self, phase: f64);
    /// Write exactly [`FRAME_BYTES`] of row-major RGBA8 into a caller-owned buffer.
    fn write_rgba(&self, out: &mut [u8]);
    /// Write [`DISPLAY_BYTES`] using nearest-neighbour 2× scaling.
    fn write_rgba_2x(&self, out: &mut [u8]);
}
