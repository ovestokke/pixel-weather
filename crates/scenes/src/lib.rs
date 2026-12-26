//! Free Pixel Weather scenes. The engine is re-exported for single-dependency clients.
//!
//! ```
//! use pixel_weather_scenes::{registry, weather::{Conditions, Sky}, FRAME_BYTES, LOOP_SECONDS};
//!
//! let catalog = registry();
//! let entry = catalog.get("munkegata").unwrap();
//! let mut scene = (entry.create)();
//! let mut rgba = vec![0; FRAME_BYTES];
//! let sky = Sky::at(1_784_116_800.0, 63.43, 10.40);
//! scene.set_weather(sky, Conditions::default());
//! // Reuse the scene and buffer; only the phase changes each frame.
//! let elapsed_seconds = 1.0;
//! scene.draw(std::f64::consts::TAU * elapsed_seconds / LOOP_SECONDS);
//! scene.write_rgba(&mut rgba);
//! ```
pub use pixel_weather_core::*;
use weather::{Conditions, Sky};

mod bryggene;
mod fjord;
mod munkegata;
mod new_york;
mod season;
mod street;
mod tjern;

// Generate the legacy enums and the open catalog from one list. External scenes
// register descriptors directly; they never need a variant in these enums.
macro_rules! free_scenes {
    ($($module:ident => $kind:ident, $id:literal, $name:literal, $location:expr, $geo:expr;)+) => {
        $(pub use $module::$kind;)+

        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum MotifKind { $($kind,)+ }

        impl MotifKind {
            pub fn parse(name: &str) -> Option<Self> {
                match name {
                    $($id => Some(Self::$kind),)+
                    _ => None,
                }
            }

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$kind => $id,)+ }
            }

            pub fn is_implemented(self) -> bool { true }

            pub fn build(self) -> Option<Motif> {
                Some(match self { $(Self::$kind => Motif::$kind(Box::default()),)+ })
            }
        }

        pub enum Motif { $($kind(Box<$kind>),)+ }

        impl Motif {
            fn scene(&self) -> &dyn Scene {
                match self { $(Self::$kind(scene) => scene.as_ref(),)+ }
            }

            fn scene_mut(&mut self) -> &mut dyn Scene {
                match self { $(Self::$kind(scene) => scene.as_mut(),)+ }
            }
        }

        /// Start with the free scenes. Applications can register more providers locally.
        pub fn registry() -> SceneRegistry {
            let mut registry = SceneRegistry::default();
            $(registry.register_with_geo(SceneDescriptor {
                id: $id, name: $name, location: $location,
                create: || Box::<$kind>::default(),
            }, $geo).expect("built-in scene IDs must be non-empty and unique");)+
            registry
        }
    };
}

fn selbu() -> SceneGeo {
    SceneGeo {
        country: Some("NO"),
        region: Some("NO-50"),
        region_name: Some("Trøndelag"),
        city: Some("Selbu"),
        radius_km: 30.0,
        priority: 100,
        global_default: true,
        ..Default::default()
    }
}

fn sognefjorden() -> SceneGeo {
    SceneGeo {
        country: Some("NO"),
        region: Some("NO-46"),
        region_name: Some("Vestland"),
        radius_km: 60.0,
        priority: 50,
        country_default: true,
        ..Default::default()
    }
}

fn trondheim(priority: i32) -> SceneGeo {
    SceneGeo {
        country: Some("NO"),
        region: Some("NO-50"),
        region_name: Some("Trøndelag"),
        city: Some("Trondheim"),
        radius_km: 40.0,
        priority,
        ..Default::default()
    }
}

free_scenes! {
    fjord => Fjord, "fjord", "Fjord", Some((61.15, 6.5)), sognefjorden();
    bryggene => Bryggene, "bryggene", "Bryggene", Some((63.4268, 10.4017)), trondheim(80);
    tjern => Tjern, "tjern", "Tjern", Some((63.13, 10.87)), selbu();
    munkegata => Munkegata, "munkegata", "Munkegata", Some((63.4305, 10.3951)), trondheim(100);
    new_york => NewYork, "new_york", "New York", Some((40.7450, -73.9870)), SceneGeo {
        country: Some("US"), region: Some("US-NY"), region_name: Some("New York"),
        city: Some("New York"), radius_km: 80.0, priority: 100, ..Default::default()
    };
}

impl Scene for Motif {
    fn set_season(&mut self, season: Season) {
        self.scene_mut().set_season(season);
    }
    fn set_hud(&mut self, hud: Hud) {
        self.scene_mut().set_hud(hud);
    }
    fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        self.scene_mut().set_weather(sky, conditions);
    }
    fn set_weather_with_ground(&mut self, sky: Sky, conditions: Conditions, ground: GroundState) {
        self.scene_mut()
            .set_weather_with_ground(sky, conditions, ground);
    }
    fn panel_theme(&self) -> PanelTheme {
        self.scene().panel_theme()
    }
    fn draw(&mut self, phase: f64) {
        self.scene_mut().draw(phase);
    }
    fn write_rgba(&self, out: &mut [u8]) {
        self.scene().write_rgba(out);
    }
    fn write_rgba_2x(&self, out: &mut [u8]) {
        self.scene().write_rgba_2x(out);
    }
}
