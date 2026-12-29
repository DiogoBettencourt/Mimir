//! The world that the galaxy belongs to: zones with names and a character of their own, a rift
//! across the disc, and systems that have a fixed place and name.
//!
//! A setting is a small JSON file that a campaign imports. It lies on top of the galaxy, so the
//! stars are the same in every setting. Places are light years east and south of the middle.

use std::sync::{Arc, LazyLock};

use glam::Vec2;
use serde::{Deserialize, Serialize};
use shared::PlanetKind;

use crate::{
    address::Address,
    names,
    planets::{MOST, StarSystem},
    sounds::Sound,
    stars,
};

/// The setting of a campaign that has not imported another one.
static STANDARD: LazyLock<Arc<Setting>> = LazyLock::new(|| {
    let file = include_str!("../settings/standard.json");
    Arc::new(serde_json::from_str(file).expect("a test reads it"))
});

const LONGEST_NAME: usize = 60;
const MOST_ZONES: usize = 60;
const MOST_POINTS: usize = 300;
const MOST_LANDMARKS: usize = 400;
/// Between two words in a line, which no name has in it.
/// Points along each side of the picture of the zones.
pub const PICTURE: usize = 512;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Setting {
    pub name: String,
    /// The first zone around a system counts, so small ones come before those that they lie in.
    #[serde(default)]
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub rifts: Vec<Rift>,
    #[serde(default)]
    pub landmarks: Vec<Landmark>,
    /// The name of the landmark where players start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    /// As in CSS: `#rrggbb`.
    pub colour: String,
    pub outline: Vec<Vec2>,
    /// Where its name is. In its middle if nothing is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Vec2>,
    /// The kinds of its planets. A kind that comes twice is twice as common.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<PlanetKind>,
    /// How the names of its systems sound.
    #[serde(default)]
    pub sound: Sound,
}

/// A tear across the galaxy, which only shows on the map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rift {
    pub name: String,
    pub colour: String,
    pub width: f32,
    pub path: Vec<Vec2>,
}

/// A system that everyone in this setting knows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Landmark {
    pub name: String,
    /// Where it should be. The system closest to that becomes the landmark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Vec2>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<Address>,
    /// Its first planets, as far as they are known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planets: Vec<Known>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub name: String,
    pub kind: PlanetKind,
}

impl Zone {
    pub fn contains(&self, place: Vec2) -> bool {
        let next = self.outline.iter().cycle().skip(1);
        let crossed = self.outline.iter().zip(next).filter(|(one, other)| {
            (one.y > place.y) != (other.y > place.y)
                && place.x < one.x + (place.y - one.y) / (other.y - one.y) * (other.x - one.x)
        });
        crossed.count() % 2 == 1
    }

    /// Where its name is on the map.
    pub fn label(&self) -> Vec2 {
        let sum: Vec2 = self.outline.iter().sum();
        self.label.unwrap_or(sum / self.outline.len().max(1) as f32)
    }
}

impl Rift {
    /// How far a place is from its path, compared to its width.
    fn distance(&self, place: Vec2) -> f32 {
        let parts = self.path.windows(2).map(|ends| {
            let along = ends[1] - ends[0];
            let share = (place - ends[0]).dot(along) / along.length_squared().max(1.0);
            place.distance(ends[0] + along * share.clamp(0.0, 1.0))
        });
        parts.fold(f32::MAX, f32::min) / self.width
    }
}

pub fn colour(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#').filter(|one| one.len() == 6)?;
    let number = u32::from_str_radix(digits, 16).ok()?;
    let [_, colour @ ..] = number.to_be_bytes();
    Some(colour)
}

/// Seen from above.
fn flat(address: Address) -> Vec2 {
    let place = stars::position(address);
    Vec2::new(place.x as f32, place.z as f32)
}

impl Setting {
    pub fn standard() -> Arc<Self> {
        STANDARD.clone()
    }

    /// Finds the systems that become its landmarks, with `nearest` for the one closest to a place.
    /// Whoever imports a setting does this once.
    pub fn settled(
        mut self,
        mut nearest: impl FnMut(Vec2) -> Option<Address>,
    ) -> Result<Self, String> {
        let mut taken = Vec::new();
        for landmark in &mut self.landmarks {
            if let Some(at) = landmark.at.take() {
                // Two landmarks at the same place get two systems.
                let found = (0..20).find_map(|step| {
                    let place = at + Vec2::new(30.0 * step as f32, 0.0);
                    nearest(place).filter(|one| !taken.contains(one))
                });
                let wrong = || format!("There is no star close to {}.", landmark.name);
                landmark.address = Some(found.ok_or_else(wrong)?);
            }
            taken.extend(landmark.address);
        }
        Ok(self)
    }

    /// What the drawn galaxy needs to know of it, as plain lines. Reading JSON would make the
    /// download of the galaxy half as large again.
    pub fn to_lines(&self) -> String {
        let points = |list: &[Vec2]| {
            let points = list.iter().map(|one| format!("{} {}", one.x, one.y));
            points.collect::<Vec<_>>().join(" ")
        };
        let mut lines = Vec::new();
        for zone in &self.zones {
            let label = points(&[zone.label()]);
            let kinds = zone.kinds.iter().filter_map(|kind| {
                let place = PlanetKind::ALL.iter().position(|one| one == kind)?;
                Some(place.to_string())
            });
            let parts = [
                "zone",
                &zone.name,
                &zone.colour,
                &label,
                &points(&zone.outline),
                &(zone.sound as usize).to_string(),
                &kinds.collect::<String>(),
            ];
            lines.push(parts.join("\t"));
        }
        for rift in &self.rifts {
            let width = rift.width.to_string();
            let path = points(&rift.path);
            lines.push(["rift", &rift.name, &rift.colour, &width, &path].join("\t"));
        }
        for landmark in &self.landmarks {
            if let Some(address) = landmark.address {
                lines.push(["star", &landmark.name, &address.to_string()].join("\t"));
            }
        }
        lines.join("\n")
    }

    /// Leaves out lines that make no sense.
    pub fn from_lines(lines: &str) -> Self {
        fn points(text: &str) -> Vec<Vec2> {
            let numbers: Vec<f32> = text.split(' ').filter_map(|one| one.parse().ok()).collect();
            let pairs = numbers.chunks_exact(2);
            pairs.map(|pair| Vec2::new(pair[0], pair[1])).collect()
        }
        let mut setting = Self::default();
        for line in lines.lines() {
            match *line.split('\t').collect::<Vec<_>>() {
                ["zone", name, colour, label, outline, sound, kinds] => setting.zones.push(Zone {
                    name: name.to_owned(),
                    colour: colour.to_owned(),
                    outline: points(outline),
                    label: points(label).first().copied(),
                    kinds: kinds
                        .bytes()
                        .filter_map(|one| {
                            let place = one.checked_sub(b'0')?;
                            PlanetKind::ALL.get(usize::from(place)).copied()
                        })
                        .collect(),
                    sound: sound
                        .parse::<usize>()
                        .ok()
                        .and_then(|sound| Sound::ALL.get(sound).copied())
                        .unwrap_or_default(),
                }),
                ["rift", name, colour, width, path] => setting.rifts.push(Rift {
                    name: name.to_owned(),
                    colour: colour.to_owned(),
                    width: width.parse().unwrap_or(1.0),
                    path: points(path),
                }),
                ["star", name, address] => setting.landmarks.push(Landmark {
                    name: name.to_owned(),
                    at: None,
                    address: address.parse().ok(),
                    planets: Vec::new(),
                }),
                _ => {}
            }
        }
        setting
    }

    /// Whether everything in it makes sense, or what does not.
    pub fn checked(self) -> Result<Self, &'static str> {
        let named = |name: &str| {
            (1..=LONGEST_NAME).contains(&name.trim().chars().count())
                && !name.chars().any(char::is_control)
        };
        let names = std::iter::once(&self.name)
            .chain(self.zones.iter().map(|one| &one.name))
            .chain(self.rifts.iter().map(|one| &one.name))
            .chain(self.landmarks.iter().map(|one| &one.name))
            .chain(
                self.landmarks
                    .iter()
                    .flat_map(|one| one.planets.iter().map(|one| &one.name)),
            );
        if !names.into_iter().all(|name| named(name)) {
            return Err("Every name in a setting has 1 to 60 letters.");
        }
        let mut colours = self.zones.iter().map(|one| &one.colour);
        let mut others = self.rifts.iter().map(|one| &one.colour);
        if !colours.all(|one| colour(one).is_some()) || !others.all(|one| colour(one).is_some()) {
            return Err("Every zone and rift needs a colour such as #58b2ff.");
        }
        let too_many = |points: &Vec<Vec2>, fewest: usize| {
            !(fewest..=MOST_POINTS).contains(&points.len())
                || !points.iter().all(|one| one.is_finite())
        };
        if self.zones.len() > MOST_ZONES
            || self.rifts.len() > MOST_ZONES
            || self.landmarks.len() > MOST_LANDMARKS
            || self.zones.iter().any(|one| too_many(&one.outline, 3))
            || self
                .rifts
                .iter()
                .any(|one| too_many(&one.path, 2) || one.width.is_nan() || one.width <= 0.0)
        {
            return Err("This setting has too much in it, or a zone without a shape.");
        }
        if self
            .landmarks
            .iter()
            .any(|one| one.address.is_none() || one.planets.len() > MOST)
        {
            return Err("Every landmark needs a star, and has at most 11 planets.");
        }
        let home = self.home.as_ref();
        if home.is_some_and(|home| !self.landmarks.iter().any(|one| &one.name == home)) {
            return Err("The start has to be a landmark of the setting.");
        }
        Ok(self)
    }

    /// Where players start, if the setting says so.
    pub fn home(&self) -> Option<Address> {
        let home = self.home.as_ref()?;
        self.landmarks.iter().find(|one| &one.name == home)?.address
    }

    pub fn landmark(&self, address: Address) -> Option<&Landmark> {
        let mut landmarks = self.landmarks.iter();
        landmarks.find(|one| one.address == Some(address))
    }

    /// The zone that a system lies in.
    pub fn zone(&self, address: Address) -> Option<&Zone> {
        let place = flat(address);
        self.zones.iter().find(|zone| zone.contains(place))
    }

    /// The name of a system that nobody has changed. No two have the same.
    pub fn system_name(&self, address: Address) -> String {
        if let Some(landmark) = self.landmark(address) {
            return landmark.name.clone();
        }
        let sound = self
            .zone(address)
            .map_or(Sound::default(), |zone| zone.sound);
        let name = names::system(address, sound);
        let same = |one: &Landmark| one.name.eq_ignore_ascii_case(&name);
        match self.landmarks.iter().any(same) {
            true => names::other(&name),
            false => name,
        }
    }

    /// The system with a name, as long as nobody has changed it. It may not have a star.
    pub fn find(&self, name: &str) -> Option<Address> {
        let wanted = names::plain(name);
        let mut landmarks = self.landmarks.iter();
        if let Some(landmark) = landmarks.find(|one| names::plain(&one.name) == wanted) {
            return landmark.address;
        }
        let (address, sound) = names::find(name)?;
        let right = self
            .zone(address)
            .map_or(Sound::default(), |zone| zone.sound);
        (right == sound && self.landmark(address).is_none()).then_some(address)
    }

    /// A system as nobody has touched it yet.
    pub fn system(&self, address: Address) -> StarSystem {
        let kinds = self.zone(address).map_or(&[][..], |zone| &zone.kinds);
        let mut system = StarSystem::in_zone(address, &self.system_name(address), kinds);
        if let Some(landmark) = self.landmark(address) {
            system.ensure(address, landmark.planets.len());
            for (planet, known) in system.planets.iter_mut().zip(&landmark.planets) {
                planet.name = known.name.clone();
                planet.kind = known.kind;
            }
        }
        system
    }

    /// The zones and rifts from above, as red, green, blue and strength of each point. Borders and
    /// rifts are the strongest.
    pub fn picture(&self) -> Vec<u8> {
        let side = crate::address::WIDTH as f32 / PICTURE as f32;
        let middle = |index: usize| (index as f32 + 0.5 - PICTURE as f32 / 2.0) * side;
        let boxes = self.zones.iter().map(|zone| {
            let points = || zone.outline.iter().copied();
            let low = points().fold(Vec2::MAX, Vec2::min);
            (zone, low, points().fold(Vec2::MIN, Vec2::max))
        });
        let boxes: Vec<_> = boxes.collect();
        let zones = (0..PICTURE * PICTURE).map(|index| {
            let place = Vec2::new(middle(index % PICTURE), middle(index / PICTURE));
            boxes.iter().position(|(zone, low, high)| {
                place.cmpge(*low).all() && place.cmple(*high).all() && zone.contains(place)
            })
        });
        let zones: Vec<Option<usize>> = zones.collect();
        let colours: Vec<_> = self.zones.iter().map(|one| colour(&one.colour)).collect();
        let mut picture = Vec::with_capacity(PICTURE * PICTURE * 4);
        for (index, zone) in zones.iter().enumerate() {
            let (x, z) = (index % PICTURE, index / PICTURE);
            let edge = [
                (x > 1).then(|| index - 2),
                (x + 2 < PICTURE).then_some(index + 2),
                (z > 1).then(|| index - 2 * PICTURE),
                (z + 2 < PICTURE).then_some(index + 2 * PICTURE),
            ];
            let edge = edge
                .into_iter()
                .flatten()
                .any(|other| zones[other] != *zone);
            let mut colour_here = zone.and_then(|zone| colours[zone]).unwrap_or_default();
            let mut strength = match (zone, edge) {
                (None, _) => 0.0,
                (_, true) => 0.6,
                (_, false) => 0.22,
            };
            let place = Vec2::new(middle(x), middle(z));
            for rift in &self.rifts {
                let force = 1.0 - rift.distance(place);
                if let (Some(rift), true) = (colour(&rift.colour), force > 0.0) {
                    let force = force.sqrt();
                    colour_here = std::array::from_fn(|part| {
                        let (under, over) = (colour_here[part], rift[part]);
                        (f32::from(under) * (1.0 - force) + f32::from(over) * force) as u8
                    });
                    strength = strength * (1.0 - force) + force;
                }
            }
            picture.extend(colour_here);
            picture.push((strength * 255.0) as u8);
        }
        picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{shape::Shape, sight};
    use glam::DVec3;

    fn nearest(shape: &Shape) -> impl FnMut(Vec2) -> Option<Address> {
        |at| sight::nearest(shape, DVec3::new(at.x.into(), 0.0, at.y.into()))
    }

    fn square(name: &str, low: f32, high: f32) -> Zone {
        Zone {
            name: name.into(),
            colour: "#204080".into(),
            outline: vec![
                Vec2::new(low, low),
                Vec2::new(high, low),
                Vec2::new(high, high),
                Vec2::new(low, high),
            ],
            label: None,
            kinds: vec![PlanetKind::Forge],
            sound: Sound::Clipped,
        }
    }

    fn setting() -> Setting {
        let landmark = Landmark {
            name: "The Lamp".into(),
            at: Some(Vec2::new(30_000.0, -2_000.0)),
            address: None,
            planets: vec![setting_planet()],
        };
        Setting {
            name: "Test".into(),
            zones: vec![
                square("Inner", 0.0, 9_000.0),
                square("Outer", -20_000.0, 20_000.0),
            ],
            rifts: vec![],
            landmarks: vec![
                landmark.clone(),
                Landmark {
                    name: "Next".into(),
                    ..landmark
                },
            ],
            home: Some("The Lamp".into()),
        }
    }

    fn setting_planet() -> Known {
        Known {
            name: "Wick".into(),
            kind: PlanetKind::Hive,
        }
    }

    #[test]
    fn the_standard_setting_makes_sense() {
        let standard = Setting::standard();
        assert!((*standard).clone().checked().is_ok());
        let shape = Shape::new();
        for landmark in &standard.landmarks {
            let address = landmark.address.unwrap();
            assert!(stars::find(&shape, address).is_some(), "{}", landmark.name);
        }
        assert!(standard.home().is_some());
    }

    #[test]
    fn landmarks_get_stars_of_their_own() {
        let setting = setting()
            .settled(nearest(&Shape::new()))
            .unwrap()
            .checked()
            .unwrap();
        let [one, other] = [0, 1].map(|index| setting.landmarks[index].address.unwrap());
        assert_ne!(one, other);
        assert!(flat(one).distance(Vec2::new(30_000.0, -2_000.0)) < 100.0);
        assert_eq!(setting.home(), Some(one));
        let drawn = Setting::from_lines(&setting.to_lines());
        assert_eq!(drawn.picture(), setting.picture());
        for address in [
            one,
            other,
            sight::nearest(&Shape::new(), DVec3::splat(100.0)).unwrap(),
        ] {
            assert_eq!(drawn.system_name(address), setting.system_name(address));
        }
        let system = setting.system(one);
        assert_eq!(
            (system.name.as_str(), system.planets[0].name.as_str()),
            ("The Lamp", "Wick")
        );
        assert!(system.checked().is_ok());
        let standard = Setting::standard();
        let counts = [7, 8, 10].into_iter().cycle();
        for (landmark, count) in standard.landmarks.iter().zip(counts) {
            let mut setting = Setting::clone(&Setting::standard());
            setting.landmarks = vec![Landmark {
                planets: vec![setting_planet(); count],
                ..landmark.clone()
            }];
            let system = setting.system(landmark.address.unwrap());
            assert_eq!(system.planets.len(), count);
            assert!(
                system
                    .planets
                    .is_sorted_by_key(|one| (one.distance * 100.0) as i32)
            );
            assert!(system.checked().is_ok(), "{}", landmark.name);
        }
    }

    #[test]
    fn a_zone_decides_names_and_planets_and_the_first_one_counts() {
        let setting = setting();
        let near = sight::nearest(&Shape::new(), DVec3::new(5_000.0, 0.0, 5_000.0)).unwrap();
        assert_eq!(setting.zone(near).unwrap().name, "Inner");
        let system = setting.system(near);
        assert_eq!(names::find(&system.name), Some((near, Sound::Clipped)));
        assert_eq!(setting.find(&system.name), Some(near));
        assert!(
            system
                .planets
                .iter()
                .all(|one| one.kind == PlanetKind::Forge)
        );
        // Where they are does not depend on the setting.
        assert_eq!(system.orbits(), StarSystem::at(near).orbits());
    }

    #[test]
    fn a_setting_is_checked() {
        let shape = Shape::new();
        let good = setting().settled(nearest(&shape)).unwrap();
        let wrong = |change: fn(&mut Setting)| {
            let mut setting = good.clone();
            change(&mut setting);
            setting.checked().is_err()
        };
        assert!(setting().checked().is_err(), "without stars");
        assert!(wrong(|one| one.zones[0].colour = "blue".into()));
        assert!(wrong(|one| one.zones[0].name = " ".into()));
        assert!(wrong(|one| one.zones[0].outline.truncate(2)));
        assert!(wrong(|one| one.home = Some("Elsewhere".into())));
    }

    #[test]
    fn the_picture_shows_zones_with_their_borders() {
        let mut setting = setting();
        let at = |picture: &[u8], x: usize, z: usize| {
            let start = (z * PICTURE + x) * 4;
            <[u8; 4]>::try_from(&picture[start..start + 4]).unwrap()
        };
        let picture = setting.picture();
        assert_eq!(at(&picture, 2, 2), [0; 4]);
        assert_eq!(at(&picture, 274, 274), [0x20, 0x40, 0x80, 56]);
        assert!(picture.chunks(4).any(|one| one[3] == 153));
        setting.rifts.push(Rift {
            name: "Tear".into(),
            colour: "#ff0000".into(),
            width: 2_000.0,
            path: vec![Vec2::new(-30_000.0, 4_600.0), Vec2::new(30_000.0, 4_600.0)],
        });
        let [red, .., strength] = at(&setting.picture(), 274, 274);
        assert!(red > 200 && strength > 200);
    }
}
