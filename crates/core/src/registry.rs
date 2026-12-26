use crate::{FRAME_BYTES, Scene, SceneGeo, ScenePlace, select_scene};
use std::collections::BTreeMap;

/// A compiled scene. IDs are stable across releases; names are for display only.
#[derive(Clone, Copy, Debug)]
pub struct SceneDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    /// Approximate viewpoint (latitude, longitude) in degrees, if based on a real place.
    /// This does not determine the user's forecast location.
    pub location: Option<(f64, f64)>,
    pub create: fn() -> Box<dyn Scene + Send>,
}

impl SceneDescriptor {
    /// Render the reference artwork without a forecast or HUD. No PNG decoder needed.
    pub fn preview_rgba(&self, out: &mut [u8]) {
        assert_eq!(out.len(), FRAME_BYTES);
        let mut scene = (self.create)();
        scene.draw(0.0);
        scene.write_rgba(out);
    }
}

/// App-owned catalog in registration order. No global state or dynamic code loading.
#[derive(Default, Debug)]
pub struct SceneRegistry {
    entries: Vec<SceneDescriptor>,
    geography: BTreeMap<&'static str, SceneGeo>,
}

impl SceneRegistry {
    /// Reject empty and duplicate IDs rather than silently replacing another scene.
    pub fn register(&mut self, scene: SceneDescriptor) -> Result<(), &'static str> {
        if scene.id.trim().is_empty() {
            return Err("empty scene ID");
        }
        if self.get(scene.id).is_some() {
            return Err("duplicate scene ID");
        }
        self.entries.push(scene);
        Ok(())
    }

    /// Register a scene for automatic selection. Existing `register` callers
    /// remain usable for manual selection without supplying geography.
    pub fn register_with_geo(
        &mut self,
        scene: SceneDescriptor,
        geo: SceneGeo,
    ) -> Result<(), &'static str> {
        self.register(scene)?;
        self.geography.insert(scene.id, geo);
        Ok(())
    }

    /// Scenes that clients may list: registered ones not marked as still in production.
    pub fn released(&self) -> impl Iterator<Item = &SceneDescriptor> {
        self.entries
            .iter()
            .filter(|entry| self.geography(entry.id).is_none_or(|geo| !geo.unreleased))
    }

    pub fn geography(&self, id: &str) -> Option<&SceneGeo> {
        self.geography.get(id)
    }

    /// Only register available scenes in this catalog. Selection never changes
    /// the coordinates used for the forecast, sun, or moon.
    pub fn select(&self, place: ScenePlace<'_>) -> Option<&SceneDescriptor> {
        select_scene(
            self.entries
                .iter()
                .filter_map(|entry| self.geography(entry.id).map(|geo| (entry, *geo))),
            place,
        )
    }

    pub fn entries(&self) -> &[SceneDescriptor] {
        &self.entries
    }

    pub fn get(&self, id: &str) -> Option<&SceneDescriptor> {
        self.entries.iter().find(|entry| entry.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreleased_scenes_stay_out_of_catalogs_and_selection() {
        let mut registry = SceneRegistry::default();
        registry
            .register_with_geo(
                SceneDescriptor {
                    id: "wip",
                    name: "Wip",
                    location: Some((63.13, 10.87)),
                    create: || panic!("selection must not instantiate scenes"),
                },
                SceneGeo {
                    radius_km: 30.0,
                    unreleased: true,
                    ..SceneGeo::default()
                },
            )
            .unwrap();
        assert!(registry.released().next().is_none());
        assert!(registry.get("wip").is_some());
        assert!(registry.select(ScenePlace::default()).is_none());
    }
}
