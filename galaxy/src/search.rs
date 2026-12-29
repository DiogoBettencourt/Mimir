//! Finds systems by what they are like, outwards from a place.
//!
//! A whole name leads straight to its system. For everything else, there is no list to look things
//! up in, because nothing about the systems is stored. Instead, the search makes them again, in shells around the place: when a shell is done, every system in it
//! has been looked at, so what was found so far is the closest there is. It works in small steps,
//! so that whoever runs it can stop at any time.

use std::sync::Arc;

use glam::{DVec3, Vec2, Vec3};
use shared::PlanetKind;

use crate::{
    address::{Address, Cell, DEEPEST, WIDTH},
    names::{self, Fitting, with_words},
    place::Place,
    planets::{NUMERALS, has},
    setting::{Setting, Zone},
    shape::Shape,
    sounds::Sound,
    stars::{find, position, stars},
};

/// The width of the first shell in light years, and how much further each one goes.
const FIRST: f64 = 8.0;
const GROWTH: f64 = 1.25;

/// What someone is looking for. What is empty does not matter.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wish {
    /// The beginning of a word of the name, or a name with the number of a planet, such as `III`.
    pub name: String,
    /// The name of a zone.
    pub zone: Option<String>,
    /// At least one of its planets is of this kind.
    pub kind: Option<PlanetKind>,
    /// How many planets it has.
    pub planets: Option<usize>,
    /// The closest to this place come first.
    pub from: DVec3,
    /// How many light years away it may be.
    pub within: Option<f64>,
}

impl Wish {
    /// As one line, for the page that runs the search.
    pub fn to_line(&self) -> String {
        let kind = |kind| PlanetKind::ALL.iter().position(|one| *one == kind);
        let kind = self.kind.and_then(kind);
        let [x, y, z] = self.from.to_array();
        let number = |one: Option<usize>| one.map(|one| one.to_string()).unwrap_or_default();
        let within = self.within.map(|one| one.to_string());
        [
            self.name.replace(char::is_control, " "),
            self.zone.clone().unwrap_or_default(),
            number(kind),
            number(self.planets),
            format!("{x} {y} {z}"),
            within.unwrap_or_default(),
        ]
        .join("\t")
    }

    /// Nothing if the line makes no sense.
    pub fn from_line(line: &str) -> Option<Self> {
        let [name, zone, kind, planets, from, within] = *line.split('\t').collect::<Vec<_>>()
        else {
            return None;
        };
        let from: Vec<f64> = from.split(' ').filter_map(|one| one.parse().ok()).collect();
        let kind = kind.parse::<usize>().ok();
        Some(Self {
            name: name.to_owned(),
            zone: (!zone.is_empty()).then(|| zone.to_owned()),
            kind: kind.and_then(|kind| PlanetKind::ALL.get(kind).copied()),
            planets: planets.parse().ok(),
            from: <[f64; 3]>::try_from(from).ok()?.into(),
            within: within.parse().ok(),
        })
    }
}

/// Splits `Vesper III` into the name of a system and the number of its planet.
pub fn planet(name: &str) -> Option<(&str, u8)> {
    let (system, number) = name.trim().rsplit_once(' ')?;
    let mut numerals = NUMERALS.iter().zip(1..);
    let (_, number) = numerals.find(|(one, _)| one.eq_ignore_ascii_case(number))?;
    Some((system.trim_end(), number))
}

/// The zones that the systems of a cube can be in, one bit for each. The last one is for outside of
/// all zones.
type Zones = u128;
const OUTSIDE: Zones = 1 << 127;

fn only(zone: Option<usize>) -> Zones {
    // No setting has as many zones as there are bits.
    zone.map_or(OUTSIDE, |zone| 1 << zone.min(126))
}

/// Their places in the list.
fn places(zones: Zones) -> impl Iterator<Item = usize> {
    (0..127).filter(move |zone| zones >> zone & 1 == 1)
}

pub struct Search {
    shape: Arc<Shape>,
    setting: Arc<Setting>,
    wish: Wish,
    /// The names that fit, for each sound that some zone has. Nothing if the name does not matter.
    names: Option<[Option<Fitting>; Sound::ALL.len()]>,
    /// The system or planet with exactly this name.
    exact: Option<Place>,
    /// The zones where something can fit. All others are passed by.
    zones: Zones,
    count: usize,
    /// The shell: everything closer than the first has been looked at.
    near: f64,
    far: f64,
    left: Vec<(Cell, Zones)>,
    found: Vec<(f64, Address)>,
    seen: u64,
}

impl Search {
    /// Looks for the closest `count` systems. Landmarks of the setting are left out, because
    /// whoever has the setting knows them already.
    pub fn new(shape: Arc<Shape>, setting: Arc<Setting>, wish: Wish, count: usize) -> Self {
        let sound =
            |zone: Option<usize>| zone.map_or(Sound::Plain, |zone| setting.zones[zone].sound);
        let all = || (0..setting.zones.len()).map(Some).chain([None]);
        let text = names::plain(&wish.name);
        let two = text.split_once(' ');
        let fitting = (!text.is_empty() && two.is_none()).then(|| {
            Sound::ALL.map(|one| {
                let used = all().any(|zone| sound(zone) == one);
                used.then(|| Fitting::new(&text, one))
            })
        });
        let wanted = |zone: Option<usize>| {
            let about = zone.map(|zone| &setting.zones[zone]);
            let named = fitting.as_ref().is_none_or(|names| {
                let names = names[sound(zone) as usize].as_ref();
                names.is_some_and(Fitting::any)
            });
            let kinds = about.map_or(&[][..], |zone| &zone.kinds);
            let kind = |kind| kinds.is_empty() || kinds.contains(kind);
            let there = |name| about.is_some_and(|zone| &zone.name == name);
            named && wish.kind.as_ref().is_none_or(kind) && wish.zone.as_ref().is_none_or(there)
        };
        let zones = all().filter(|zone| wanted(*zone)).map(only);
        let zones = zones.fold(0, |all, one| all | one);
        let mut search = Self {
            shape,
            names: fitting,
            exact: None,
            zones,
            count,
            near: 0.0,
            far: FIRST,
            left: Vec::new(),
            found: Vec::new(),
            seen: 0,
            setting,
            wish,
        };
        search.exact = search.exact();
        if let Some((first, second)) = two {
            // Few systems share their first word, so all of them can be looked at.
            for sound in Sound::ALL {
                let all = with_words(first, second, sound);
                let mut seen = 0;
                let mut found: Vec<_> = all
                    .inspect(|_| seen += 1)
                    .filter(|one| search.suits(*one, Some(sound)))
                    .map(|one| (position(one).distance(search.wish.from), one))
                    .collect();
                search.found.append(&mut found);
                search.seen += seen;
            }
            search.trim();
            search.zones = 0;
        }
        search.begin();
        search
    }

    /// Whether a system is there, and has everything in the wish apart from the name.
    fn suits(&self, system: Address, sound: Option<Sound>) -> bool {
        let Self {
            setting,
            wish,
            shape,
            ..
        } = self;
        if find(shape, system).is_none() {
            return false;
        }
        let zone = setting.zone(system);
        let kinds = zone.map_or(&[][..], |zone| &zone.kinds);
        let here = zone.map_or(Sound::Plain, |zone| zone.sound);
        let in_zone = |name: &String| zone.is_some_and(|zone| &zone.name == name);
        sound.is_none_or(|sound| sound == here)
            && wish.zone.as_ref().is_none_or(in_zone)
            && wish
                .within
                .is_none_or(|within| position(system).distance(wish.from) <= within)
            && has(system, kinds, wish.planets, wish.kind)
            && setting.landmark(system).is_none()
    }

    /// The place whose whole name is in the wish, if everything else fits too.
    fn exact(&self) -> Option<Place> {
        let (system, planet) = match self.setting.find(&self.wish.name) {
            Some(system) => (system, None),
            None => {
                let (name, number) = planet(&self.wish.name)?;
                (self.setting.find(name)?, Some(number))
            }
        };
        let there = |number| usize::from(number) <= self.setting.system(system).planets.len();
        let fits = self.suits(system, None) && planet.is_none_or(there);
        fits.then_some(Place { system, planet })
    }

    fn begin(&mut self) {
        self.left.push((Cell::ALL, Zones::MAX));
    }

    /// Looks at about this many more systems. Returns whether the search is over.
    pub fn step(&mut self, count: u64) -> bool {
        let end = self.seen + count;
        while !self.is_done() {
            // A cube without stars takes time too.
            while let Some((cell, zones)) = self.left.pop() {
                self.seen += 1;
                self.open(cell, zones);
                if self.seen >= end {
                    return false;
                }
            }
            self.near = self.far;
            self.far = (self.far * GROWTH).min(self.furthest());
            self.trim();
            self.begin();
        }
        true
    }

    fn furthest(&self) -> f64 {
        let galaxy = self.wish.from.length() + WIDTH;
        self.wish.within.map_or(galaxy, |within| within.min(galaxy))
    }

    fn is_done(&self) -> bool {
        self.zones == 0 || self.near >= self.furthest() || self.found.len() >= self.count
    }

    /// How far from the place every system has been looked at, in light years, or nothing if that
    /// is everywhere it could be.
    pub fn reached(&self) -> Option<f64> {
        (self.zones != 0 && self.near < self.furthest()).then_some(self.near)
    }

    /// How many systems it has looked at, about.
    pub fn seen(&self) -> u64 {
        self.seen
    }

    /// What it has found so far: first the one whose name is exactly right, then the others, the
    /// closest first.
    pub fn found(&self) -> Vec<Place> {
        let mut found = self.found.clone();
        closest_first(&mut found);
        let others = found.into_iter().map(|(_, system)| Place {
            system,
            planet: None,
        });
        let others = others.filter(|one| Some(*one) != self.exact);
        self.exact
            .into_iter()
            .chain(others)
            .take(self.count)
            .collect()
    }

    fn trim(&mut self) {
        closest_first(&mut self.found);
        self.found.truncate(self.count);
    }

    fn open(&mut self, cell: Cell, zones: Zones) {
        let half = cell.side() / 2.0;
        let away = (cell.corner() + half - self.wish.from).abs();
        let closest = (away - half).max(DVec3::ZERO).length();
        if closest >= self.far || (away + half).length() < self.near {
            return;
        }
        // Whatever is inside is not denser.
        if self.shape.most(cell) <= 0.0 {
            return;
        }
        let zones = match zones.count_ones() {
            1 => zones,
            _ => self.zones_of(cell, zones),
        };
        if zones & self.zones == 0 {
            return;
        }
        self.look(cell, zones);
        if cell.level() < DEEPEST {
            self.left.extend(cell.parts().map(|part| (part, zones)));
        }
    }

    /// Looks at the systems of one cube that are in the shell.
    fn look(&mut self, cell: Cell, zones: Zones) {
        let Self {
            shape,
            setting,
            wish,
            names,
            ..
        } = self;
        let from = (wish.from - cell.corner()).as_vec3();
        let side = cell.side() as f32;
        let (near, far) = ((self.near * self.near) as f32, (self.far * self.far) as f32);
        let sound =
            |zone: Option<usize>| zone.map_or(Sound::Plain, |zone| setting.zones[zone].sound);
        let fits = |zone| {
            let names = names.as_ref()?[sound(zone) as usize].as_ref()?;
            Some(names.of(cell))
        };
        // Nearly always, all of them are in the same zone.
        let all = (zones.count_ones() == 1).then(|| places(zones).next());
        let fits_all = all.and_then(fits);
        let plain = wish.planets.is_none() && wish.kind.is_none();
        let (mut seen, found) = (0, &mut self.found);
        stars(shape, cell, |index, star| {
            seen += 1;
            // Names come first, because few of them fit.
            if fits_all.as_ref().is_some_and(|fits| !fits(index)) {
                return;
            }
            let away = (Vec3::from_array(star.share()) * side - from).length_squared();
            if !(near..far).contains(&away) {
                return;
            }
            let zone = all.unwrap_or_else(|| {
                let place = star.position(cell);
                let place = Vec2::new(place.x as f32, place.z as f32);
                places(zones).find(|zone| setting.zones[*zone].contains(place))
            });
            if only(zone) & self.zones == 0 {
                return;
            }
            if all.is_none() && fits(zone).is_some_and(|fits| !fits(index)) {
                return;
            }
            let address = Address { cell, index };
            let kinds = zone.map_or(&[][..], |zone| &setting.zones[zone].kinds);
            if !plain && !has(address, kinds, wish.planets, wish.kind)
                || setting.landmark(address).is_some()
            {
                return;
            }
            found.push((star.position(cell).distance(wish.from), address));
        });
        drop(fits_all);
        self.seen += seen;
        // Without this, a search for anything at all would keep whole shells.
        if self.found.len() > self.count * 8 {
            self.trim();
            // Whatever is further away than these is of no use.
            self.far = self.found.last().map_or(self.far, |(away, _)| *away);
        }
    }

    /// The zones of a cube, as far as the cube around it is in them.
    fn zones_of(&self, cell: Cell, around: Zones) -> Zones {
        let low = cell.corner();
        // A little wider, because the borders are not as exact as the cubes.
        let low = Vec2::new(low.x as f32, low.z as f32) - 0.1;
        let high = low + cell.side() as f32 + 0.2;
        let mut zones = 0;
        // The first zone around a system counts, so none matters after one that is all around.
        for place in places(around).take_while(|place| *place < self.setting.zones.len()) {
            let zone = &self.setting.zones[place];
            if crosses(zone, low, high) {
                zones |= only(Some(place));
            } else if zone.contains((low + high) / 2.0) {
                return zones | only(Some(place));
            }
        }
        zones | OUTSIDE
    }
}

/// Only here, because each place that sorts makes the download 5 kB larger.
fn closest_first(list: &mut [(f64, Address)]) {
    list.sort_unstable_by(|one, other| one.0.total_cmp(&other.0));
}

/// Whether the border of a zone goes through a square.
fn crosses(zone: &Zone, low: Vec2, high: Vec2) -> bool {
    let next = zone.outline.iter().cycle().skip(1);
    zone.outline.iter().zip(next).any(|(one, other)| {
        if one.max(*other).cmplt(low).any() || one.min(*other).cmpgt(high).any() {
            return false;
        }
        // Then it does unless all corners are on the same side of the line.
        let along = *other - *one;
        let corners = [
            low,
            high,
            Vec2::new(low.x, high.y),
            Vec2::new(high.x, low.y),
        ];
        let sides = corners.map(|corner| along.perp_dot(corner - *one) > 0.0);
        sides.iter().any(|side| *side != sides[0])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planets::StarSystem;

    fn run(wish: Wish, count: usize) -> (Search, Vec<Place>) {
        let shape = Arc::new(Shape::new());
        let mut search = Search::new(shape, Setting::standard(), wish, count);
        while !search.step(100_000) {
            assert!(search.seen() < 400_000_000, "It takes too long.");
        }
        let found = search.found();
        (search, found)
    }

    /// Every system within a distance, without any cleverness.
    fn around(place: DVec3, within: f64) -> Vec<Address> {
        let shape = Shape::new();
        let mut all = Vec::new();
        let mut open = vec![Cell::ALL];
        while let Some(cell) = open.pop() {
            let half = cell.side() / 2.0;
            let away = (cell.corner() + half - place).abs() - half;
            if away.max(DVec3::ZERO).length() > within {
                continue;
            }
            stars(&shape, cell, |index, star| {
                if star.position(cell).distance(place) < within {
                    all.push(Address { cell, index });
                }
            });
            if cell.level() < DEEPEST {
                open.extend(cell.parts());
            }
        }
        all.sort_by(|one, other| {
            let away = |one: &Address| position(*one).distance(place);
            away(one).total_cmp(&away(other))
        });
        all
    }

    fn place(system: Address) -> Place {
        Place {
            system,
            planet: None,
        }
    }

    const PLACE: DVec3 = DVec3::new(-21_000.0, 10.0, 9_000.0);

    #[test]
    fn it_finds_exactly_the_closest_ones() {
        let setting = Setting::standard();
        let all = around(PLACE, 50.0);
        let wished = Wish {
            name: "s".into(),
            kind: Some(PlanetKind::Hive),
            planets: Some(5),
            from: PLACE,
            within: Some(50.0),
            zone: None,
        };
        let fits = |address: &Address| {
            let StarSystem { name, planets } = setting.system(*address);
            setting.landmark(*address).is_none()
                && name
                    .to_lowercase()
                    .split(' ')
                    .any(|word| word.starts_with('s'))
                && planets.len() == 5
                && planets.iter().any(|one| one.kind == PlanetKind::Hive)
        };
        let expected: Vec<_> = all.iter().copied().filter(fits).map(place).collect();
        assert!(expected.len() > 50, "{}", expected.len());
        let (search, found) = run(wished.clone(), 100_000);
        assert!(found == expected, "{} and {}", found.len(), expected.len());
        assert_eq!(search.reached(), None);
        let (search, found) = run(wished, 20);
        assert!(found == expected[..20]);
        assert!(search.reached().is_some_and(|reached| reached < 50.0));

        let anything = Wish {
            from: PLACE,
            ..Wish::default()
        };
        assert!(
            run(anything, 30)
                .1
                .into_iter()
                .eq(all[..30].iter().copied().map(place))
        );
    }

    #[test]
    fn a_whole_name_leads_straight_to_its_system() {
        let setting = Setting::standard();
        let far = DVec3::new(40_000.0, 0.0, 0.0);
        for system in around(PLACE, 60.0).into_iter().step_by(400) {
            if setting.landmark(system).is_some() {
                continue;
            }
            let StarSystem { name, planets } = setting.system(system);
            let wish = |name: &str| Wish {
                name: name.to_owned(),
                from: far,
                ..Wish::default()
            };
            let search = |name: &str| {
                let shape = Arc::new(Shape::new());
                Search::new(shape, setting.clone(), wish(name), 5).found()
            };
            assert_eq!(search(&name.to_uppercase())[0], place(system));
            let last = planets.last().unwrap();
            let planet = Some(planets.len() as u8);
            assert_eq!(
                search(&last.name.to_lowercase()),
                [Place { system, planet }]
            );
            let found = search(&format!("{name} XI"));
            assert!(found.iter().all(|one| one.planet.is_none()));
            // One letter less, or two, still says enough.
            if let Some(two) = name.find(' ') {
                let short = search(&name[..name.floor_char_boundary(two + 4)]);
                assert!(short.contains(&place(system)) || short.len() == 5, "{name}");
            }
        }
    }

    #[test]
    fn the_beginning_of_a_name_and_a_zone_are_enough() {
        let setting = Setting::standard();
        let zone = &setting.zones[2];
        let wish = Wish {
            zone: Some(zone.name.clone()),
            name: "gr".into(),
            from: PLACE,
            ..Wish::default()
        };
        let (_, found) = run(wish, 10);
        assert_eq!(found.len(), 10);
        for Place { system, .. } in found {
            assert_eq!(setting.zone(system), Some(zone));
            let name = setting.system_name(system);
            assert!(name.split(' ').any(|word| word.starts_with("Gr")), "{name}");
        }
        for nothing in [("xyzzy", None), ("", Some("Nowhere".to_owned()))] {
            let wish = Wish {
                name: nothing.0.into(),
                zone: nothing.1,
                ..Wish::default()
            };
            let (search, found) = run(wish, 5);
            assert!(found.is_empty() && search.seen() == 0 && search.reached().is_none());
        }
    }

    #[test]
    fn a_wish_survives_the_way_to_the_page() {
        let all = Wish {
            name: "Vesper III".into(),
            zone: Some("The Veil".into()),
            kind: Some(PlanetKind::Desert),
            planets: Some(7),
            from: DVec3::new(-1.5, 2.0, 30_000.25),
            within: Some(120.0),
        };
        for wish in [all, Wish::default()] {
            assert_eq!(Wish::from_line(&wish.to_line()), Some(wish));
        }
        assert_eq!(Wish::from_line("nothing"), None);
    }
}
