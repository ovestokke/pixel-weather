use crate::SceneDescriptor;
use std::cmp::Reverse;

/// Geographic selection metadata for a scene. Its viewpoint lives on the descriptor.
#[derive(Clone, Copy, Debug, Default)]
pub struct SceneGeo {
    /// ISO 3166-1 country code.
    pub country: Option<&'static str>,
    /// ISO 3166-2 subdivision code, including the country prefix.
    pub region: Option<&'static str>,
    /// English subdivision name for geocoders that return a name instead of a code.
    pub region_name: Option<&'static str>,
    /// City name, independent of the scene's display name.
    pub city: Option<&'static str>,
    /// Inclusive local radius around the viewpoint. Only positive finite values enable it.
    pub radius_km: f64,
    /// Higher values win within a match tier and distance bucket.
    pub priority: i32,
    /// Prefer this scene to the nearest viewpoint elsewhere in its country.
    pub country_default: bool,
    /// Allow this scene as a last resort even without a geographic match.
    pub global_default: bool,
    /// Still being produced: hidden from automatic selection and client catalogs.
    pub unreleased: bool,
}

/// The forecast place to match. All fields are optional and independent.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScenePlace<'a> {
    /// ISO 3166-1 country code.
    pub country: Option<&'a str>,
    /// ISO 3166-2 subdivision code, or an English name when the country is known.
    pub region: Option<&'a str>,
    /// City name.
    pub city: Option<&'a str>,
    /// Latitude and longitude in degrees, in that order.
    pub location: Option<(f64, f64)>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Local,
    City,
    RegionCode,
    RegionName,
    CountryDefault,
    NearestInCountry,
    GlobalDefault,
}

/// Choose from scenes the caller has already allowed, independently of catalog order.
///
/// Try local radius, city, region code, region name, country default, nearest in
/// country, then global default. Conflicting countries permit only the global
/// fallback. Conflicting ISO region codes rule out a city match. Missing or blank
/// labels never match. Non-default tiers prefer nearer viewpoints (unknown last).
/// Whole-kilometre buckets let priority decide between nearby viewpoints, then
/// exact distance and stable ID. Defaults use priority then ID. Returns `None`
/// without a match.
pub fn select_scene<'a>(
    candidates: impl IntoIterator<Item = (&'a SceneDescriptor, SceneGeo)>,
    place: ScenePlace<'_>,
) -> Option<&'a SceneDescriptor> {
    candidates
        .into_iter()
        .filter_map(|(scene, geo)| {
            if geo.unreleased {
                return None;
            }
            let country_match =
                labels(place.country, geo.country).map(|(a, b)| a.eq_ignore_ascii_case(b));
            let region_match = labels(place.region, geo.region)
                .filter(|(a, b)| is_region_code(a) && is_region_code(b))
                .map(|(a, b)| a.eq_ignore_ascii_case(b));
            let distance = distance_km(place.location, scene.location);
            let rank = if country_match == Some(false) {
                geo.global_default.then_some(Rank::GlobalDefault)?
            } else if geo.radius_km.is_finite()
                && geo.radius_km > 0.0
                && distance.is_some_and(|km| km <= geo.radius_km)
            {
                Rank::Local
            } else if region_match != Some(false) && names_match(place.city, geo.city) {
                Rank::City
            } else if region_match == Some(true) {
                Rank::RegionCode
            } else if country_match == Some(true) && names_match(place.region, geo.region_name) {
                Rank::RegionName
            } else if country_match == Some(true) && geo.country_default {
                Rank::CountryDefault
            } else if country_match == Some(true) && distance.is_some() {
                Rank::NearestInCountry
            } else {
                geo.global_default.then_some(Rank::GlobalDefault)?
            };
            let km = match rank {
                Rank::CountryDefault | Rank::GlobalDefault => 0.0,
                _ => distance.unwrap_or(f64::INFINITY),
            };
            Some(((rank, km as u32, Reverse(geo.priority)), km, scene))
        })
        .min_by(|(a, km_a, scene_a), (b, km_b, scene_b)| {
            a.cmp(b)
                .then_with(|| km_a.total_cmp(km_b))
                .then_with(|| scene_a.id.cmp(scene_b.id))
        })
        .map(|(_, _, scene)| scene)
}

fn labels<'a>(a: Option<&'a str>, b: Option<&'a str>) -> Option<(&'a str, &'a str)> {
    let (a, b) = (a?.trim(), b?.trim());
    (!a.is_empty() && !b.is_empty()).then_some((a, b))
}

fn is_region_code(s: &str) -> bool {
    s.split_once('-').is_some_and(|(country, subdivision)| {
        country.len() == 2
            && country.bytes().all(|b| b.is_ascii_alphabetic())
            && (1..=3).contains(&subdivision.len())
            && subdivision.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

fn names_match(a: Option<&str>, b: Option<&str>) -> bool {
    labels(a, b).is_some_and(|(a, b)| a.to_lowercase() == b.to_lowercase())
}

fn distance_km(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> Option<f64> {
    let (lat_a, lon_a) = a?;
    let (lat_b, lon_b) = b?;
    for (lat, lon) in [(lat_a, lon_a), (lat_b, lon_b)] {
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return None;
        }
    }
    // Haversine's squared half-angle sine is periodic across the date line.
    let dlat = (lat_b - lat_a).to_radians();
    let dlon = (lon_b - lon_a).to_radians();
    let h = (dlat / 2.0).sin().powi(2)
        + lat_a.to_radians().cos() * lat_b.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    Some(2.0 * 6371.0 * h.clamp(0.0, 1.0).sqrt().asin())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(id: &'static str, location: Option<(f64, f64)>) -> SceneDescriptor {
        SceneDescriptor {
            id,
            name: id,
            location,
            create: || panic!("selection must not instantiate scenes"),
        }
    }

    #[test]
    fn unreleased_scenes_never_match() {
        let local = scene("local", Some((63.13, 10.87)));
        let geo = SceneGeo {
            radius_km: 30.0,
            global_default: true,
            unreleased: true,
            ..SceneGeo::default()
        };
        let place = ScenePlace {
            location: Some((63.13, 10.87)),
            ..ScenePlace::default()
        };
        assert!(select_scene([(&local, geo)], place).is_none());
    }

    #[test]
    fn each_match_tier_beats_the_following_tiers() {
        let place = ScenePlace {
            country: Some("no"),
            region: Some("NO-50"),
            city: Some(" Trondheim "),
            location: Some((63.43, 10.4)),
        };
        let norway = SceneGeo {
            country: Some("NO"),
            ..SceneGeo::default()
        };
        let local = scene("local", place.location);
        let city = scene("city", None);
        let region = scene("region", None);
        let national = scene("national", None);
        let nearest = scene("nearest", Some((60.0, 11.0)));
        let global = scene("global", None);
        let candidates = [
            (
                &local,
                SceneGeo {
                    radius_km: 1.0,
                    ..norway
                },
            ),
            (
                &city,
                SceneGeo {
                    city: Some("trondheim"),
                    ..norway
                },
            ),
            (
                &region,
                SceneGeo {
                    region: Some("no-50"),
                    ..norway
                },
            ),
            (
                &national,
                SceneGeo {
                    country_default: true,
                    ..norway
                },
            ),
            (&nearest, norway),
            (
                &global,
                SceneGeo {
                    global_default: true,
                    ..norway
                },
            ),
        ];
        for (i, (expected, _)) in candidates.iter().enumerate() {
            let remaining = candidates[i..].iter().rev().copied();
            assert_eq!(select_scene(remaining, place).unwrap().id, expected.id);
        }
    }

    #[test]
    fn region_name_needs_a_matching_country_and_yields_to_iso_code() {
        let region = scene("region", None);
        let geo = SceneGeo {
            country: Some("NO"),
            region: Some("NO-50"),
            region_name: Some("Trøndelag"),
            ..SceneGeo::default()
        };
        let mut place = ScenePlace {
            region: Some(" TRØNDELAG "),
            ..ScenePlace::default()
        };
        assert!(select_scene([(&region, geo)], place).is_none());
        place.country = Some("SE");
        assert!(select_scene([(&region, geo)], place).is_none());
        place.country = Some("NO");
        assert_eq!(select_scene([(&region, geo)], place).unwrap().id, "region");

        place.region = Some("NO-50");
        let other = scene("other", None);
        let name_only = SceneGeo {
            region: None,
            region_name: place.region,
            priority: 100,
            ..geo
        };
        let selected = select_scene([(&other, name_only), (&region, geo)], place);
        assert_eq!(selected.unwrap().id, "region");
    }

    #[test]
    fn region_and_city_prefer_nearest_known_viewpoint() {
        let near = scene("near", Some((60.0, 10.1)));
        let far = scene("far", Some((60.0, 11.0)));
        let unknown = scene("unknown", None);
        for city in [None, Some("Oslo")] {
            let place = ScenePlace {
                country: Some("NO"),
                region: Some("NO-03"),
                city,
                location: Some((60.0, 10.0)),
            };
            let geo = SceneGeo {
                country: place.country,
                region: place.region,
                city,
                ..SceneGeo::default()
            };
            let high = SceneGeo {
                priority: 20,
                ..geo
            };
            let candidates = [(&unknown, high), (&far, high), (&near, geo)];
            assert_eq!(select_scene(candidates, place).unwrap().id, "near");
        }
    }

    #[test]
    fn conflicting_region_codes_rule_out_a_city_match() {
        let place = ScenePlace {
            country: Some("US"),
            region: Some("US-IL"),
            city: Some("Springfield"),
            ..ScenePlace::default()
        };
        let scene = scene("springfield-ma", None);
        let geo = SceneGeo {
            country: place.country,
            region: Some("US-MA"),
            city: place.city,
            ..SceneGeo::default()
        };
        assert!(select_scene([(&scene, geo)], place).is_none());
    }

    #[test]
    fn nearby_viewpoints_use_priority_then_distance_then_id_in_any_order() {
        let bryggene = scene("bryggene", Some((63.4268, 10.4017)));
        let munkegata = scene("munkegata", Some((63.4305, 10.3951)));
        let place = ScenePlace {
            location: bryggene.location,
            ..ScenePlace::default()
        };
        let geo = SceneGeo {
            radius_km: 5.0,
            ..SceneGeo::default()
        };
        let preferred = SceneGeo { priority: 1, ..geo };
        let candidates = [(&bryggene, geo), (&munkegata, preferred)];
        for order in [candidates, [candidates[1], candidates[0]]] {
            assert_eq!(select_scene(order, place).unwrap().id, "munkegata");
        }
        let duplicate = scene("alpha", munkegata.location);
        let by_distance = [(&duplicate, geo), (&bryggene, geo)];
        assert_eq!(select_scene(by_distance, place).unwrap().id, "bryggene");
        let by_id = [(&munkegata, geo), (&duplicate, geo)];
        assert_eq!(select_scene(by_id, place).unwrap().id, "alpha");
    }

    #[test]
    fn distance_crosses_the_date_line_and_outranks_distant_priority() {
        let place = ScenePlace {
            country: Some("FJ"),
            location: Some((-16.0, 179.99)),
            ..ScenePlace::default()
        };
        let near = scene("near", Some((-16.0, -179.99)));
        let far = scene("far", Some((-16.0, 179.90)));
        for radius_km in [12.0, 0.0] {
            let geo = SceneGeo {
                country: place.country,
                radius_km,
                ..SceneGeo::default()
            };
            let high = SceneGeo {
                priority: 99,
                ..geo
            };
            let selected = select_scene([(&far, high), (&near, geo)], place);
            assert_eq!(selected.unwrap().id, "near");
        }
    }

    #[test]
    fn missing_labels_and_conflicting_countries_do_not_create_matches() {
        let foreign = scene("foreign", Some((1.0, 2.0)));
        let mut geo = SceneGeo {
            city: Some(" "),
            country_default: true,
            ..SceneGeo::default()
        };
        let mut place = ScenePlace {
            city: Some(""),
            ..ScenePlace::default()
        };
        assert!(select_scene([(&foreign, geo)], place).is_none());
        place.country = Some("US");
        place.city = Some("Paris");
        place.location = foreign.location;
        geo.country = Some("FR");
        geo.city = place.city;
        geo.radius_km = 10.0;
        assert!(select_scene([(&foreign, geo)], place).is_none());
        geo.global_default = true;
        assert_eq!(
            select_scene([(&foreign, geo)], place).unwrap().id,
            "foreign"
        );
    }

    #[test]
    fn invalid_coordinates_or_radius_cannot_trigger_proximity() {
        let valid = Some((0.0, 0.0));
        let mut geo = SceneGeo {
            radius_km: 25_000.0,
            ..SceneGeo::default()
        };
        for invalid in [
            (91.0, 0.0),
            (0.0, -181.0),
            (f64::NAN, 0.0),
            (0.0, f64::INFINITY),
        ] {
            for (location, viewpoint) in [(Some(invalid), valid), (valid, Some(invalid))] {
                let place = ScenePlace {
                    location,
                    ..ScenePlace::default()
                };
                let entry = scene("test", viewpoint);
                assert!(select_scene([(&entry, geo)], place).is_none());
            }
        }
        let place = ScenePlace {
            location: valid,
            ..ScenePlace::default()
        };
        let entry = scene("test", valid);
        for radius in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            geo.radius_km = radius;
            assert!(select_scene([(&entry, geo)], place).is_none());
        }
    }
}
