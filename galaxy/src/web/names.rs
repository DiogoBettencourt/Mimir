//! Names next to the brightest stars, next to the selected one, and next to marked systems.

use std::sync::Arc;

use glam::{DVec3, Vec2};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlElement};

use crate::{
    address::Address, camera::Camera, pool::Pool, setting::Setting, shape::Shape, sight::Sight,
    stars::position,
};

/// Milliseconds after which other stars can get names.
const PAUSE: f64 = 350.0;
/// Stars that are fainter than this get none.
const BRIGHT: f32 = 24.0;

/// Pixels between two names.
const APART: Vec2 = Vec2::new(6.0, 2.0);
/// Pixels from a star to its name, and around a name that still belong to it.
const BESIDE: f32 = 11.0;
const ROOM: Vec2 = Vec2::new(4.0, 8.0);
/// How far from the galaxy the view has to be for the names of zones, in light years.
const OUTSIDE: f64 = 9_000.0;

/// The name of a zone, which lies flat on the map.
struct Region {
    element: HtmlElement,
    position: DVec3,
    size: Vec2,
    shown: bool,
}

/// A system that always shows its name.
pub struct Mark {
    pub address: Address,
    pub name: String,
    pub colour: String,
    /// The colours of those who hold the planets of the system, as beads below its name.
    pub planets: Option<Vec<Option<String>>>,
}

struct Name {
    element: HtmlElement,
    address: Address,
    position: DVec3,
    /// Marked, or selected.
    always: bool,
    /// Its star has a dot, so the name can go where there is no room for it.
    dotted: bool,
    size: Vec2,
    shown: bool,
    /// The class of a dotted one that has to go to the left of its star, or has no room at all.
    side: &'static str,
}

pub struct Names {
    document: Document,
    place: HtmlElement,
    marks: Vec<Mark>,
    chosen: Option<Address>,
    only_marks: bool,
    /// Hides all of them.
    pub quiet: bool,
    pointed: Option<Address>,
    setting: Arc<Setting>,
    regions: Vec<Region>,
    list: Vec<Name>,
    /// When the names were given out, or nothing if that has to be done again.
    given: Option<f64>,
}

/// The parts of the screen that have a name already.
struct Taken(Vec<(Vec2, Vec2)>);

impl Taken {
    /// Whether there is room for a name, which takes it. With `always`, there is always room.
    fn take(&mut self, low: Vec2, size: Vec2, always: bool) -> bool {
        let high = low + size;
        let free = |(other_low, other_high): &(Vec2, Vec2)| {
            high.cmplt(*other_low).any() || low.cmpgt(*other_high).any()
        };
        let shows = always || self.0.iter().all(free);
        if shows {
            self.0.push((low - APART, high + APART));
        }
        shows
    }
}

fn size(element: &HtmlElement) -> Vec2 {
    Vec2::new(
        element.offset_width() as f32,
        element.offset_height() as f32,
    )
}

/// Moves a name to a place, or hides it.
fn show(element: &HtmlElement, spot: Option<Vec2>, shown: &mut bool) {
    let style = element.style();
    // These only fail for styles that cannot be changed.
    if let Some(Vec2 { x, y }) = spot {
        let _ = style.set_property("transform", &format!("translate({x:.1}px, {y:.1}px)"));
    }
    if *shown != spot.is_some() {
        *shown = spot.is_some();
        let visible = if *shown { "visible" } else { "hidden" };
        let _ = style.set_property("visibility", visible);
    }
}

impl Names {
    pub fn new(document: &Document) -> Result<Self, JsValue> {
        let place: HtmlElement = document.create_element("div")?.unchecked_into();
        place.set_class_name("galaxy-names");
        // The names repeat what the page says about a system when it is selected.
        place.set_attribute("aria-hidden", "true")?;
        Ok(Self {
            document: document.clone(),
            place,
            marks: Vec::new(),
            chosen: None,
            only_marks: false,
            quiet: false,
            pointed: None,
            setting: Arc::default(),
            regions: Vec::new(),
            list: Vec::new(),
            given: None,
        })
    }

    pub fn element(&self) -> &Element {
        &self.place
    }

    pub fn set(&mut self, setting: Arc<Setting>) -> Result<(), JsValue> {
        for region in self.regions.drain(..) {
            region.element.remove();
        }
        for zone in &setting.zones {
            let element = self.write(&zone.name, "zone", &zone.colour)?;
            let label = zone.label();
            self.regions.push(Region {
                size: Vec2::ZERO,
                element,
                position: DVec3::new(label.x.into(), 0.0, label.y.into()),
                shown: false,
            });
        }
        self.setting = setting;
        self.forget();
        Ok(())
    }

    fn write(&self, text: &str, class: &str, colour: &str) -> Result<HtmlElement, JsValue> {
        let element: HtmlElement = self.document.create_element("span")?.unchecked_into();
        let name = self.document.create_element("b")?;
        name.set_text_content(Some(text));
        element.set_class_name(class);
        element.style().set_property("--by", colour)?;
        element.style().set_property("visibility", "hidden")?;
        element.append_child(&name)?;
        self.place.append_child(&element)?;
        Ok(element)
    }

    fn write_planets(
        &self,
        element: &HtmlElement,
        planets: &[Option<String>],
    ) -> Result<(), JsValue> {
        let row = self.document.create_element("i")?;
        for colour in planets {
            let dot: HtmlElement = self.document.create_element("i")?.unchecked_into();
            if let Some(colour) = colour {
                dot.style().set_property("--by", colour)?;
            }
            row.append_child(&dot)?;
        }
        // Inside the name, so that both find room or neither.
        if let Some(name) = element.first_element_child() {
            name.append_child(&row)?;
        }
        Ok(())
    }

    /// Writes all names of systems again.
    fn forget(&mut self) {
        for name in self.list.drain(..) {
            name.element.remove();
        }
        self.given = None;
    }

    pub fn mark(&mut self, marks: Vec<Mark>) {
        self.marks = marks;
        self.forget();
    }

    /// Gives names out again at the next chance, because other stars may be there now.
    pub fn renew(&mut self) {
        self.given = None;
    }

    /// Whether only marked systems have names.
    pub fn only_marks(&mut self, only: bool) {
        self.only_marks = only;
        self.given = None;
    }

    pub fn choose(&mut self, address: Option<Address>) {
        self.chosen = address;
        self.given = None;
    }

    /// Shows the name of the system under the mouse. Returns whether it is another one than before.
    pub fn point(&mut self, address: Option<Address>) -> bool {
        let new = self.pointed != address;
        if new {
            self.pointed = address;
            self.given = None;
        }
        new
    }

    /// The systems that players or everyone knows.
    pub fn known(&self) -> impl Iterator<Item = Address> {
        let marks = self.marks.iter().map(|mark| mark.address);
        let landmarks = self.setting.landmarks.iter();
        marks.chain(landmarks.filter_map(|one| one.address))
    }

    /// The system whose name is at a place.
    pub fn at(&self, camera: &Camera, place: Vec2) -> Option<Address> {
        let named = |name: &&Name| {
            let offset = (name.position - camera.eye).as_vec3();
            let spot = camera.place(offset).filter(|_| name.shown);
            spot.is_some_and(|spot| {
                let low = spot + Vec2::new(BESIDE, -name.size.y / 2.0) - ROOM;
                place.cmpgt(low).all() && place.cmplt(low + name.size + 2.0 * ROOM).all()
            })
        };
        self.list.iter().find(named).map(|name| name.address)
    }

    /// Moves the names to their stars.
    pub fn place(
        &mut self,
        now: f64,
        camera: &Camera,
        sight: &Sight,
        shape: &Shape,
        pool: &Pool,
        count: usize,
    ) {
        if self.given.is_none_or(|given| now - given > PAUSE) {
            self.given = Some(now);
            self.give(camera, sight, shape, pool, count);
        }
        let mut taken = Taken(Vec::with_capacity(self.list.len() + self.regions.len()));
        let (chosen, quiet) = (self.chosen, self.quiet);
        let put = |name: &mut Name, taken: &mut Taken| {
            let offset = (name.position - camera.eye).as_vec3();
            let spot = camera.place(offset).filter(|_| !quiet).filter(|spot| {
                let inside = spot.cmpgt(Vec2::ZERO) & spot.cmplt(camera.screen.size);
                let low = *spot + Vec2::new(BESIDE, -name.size.y / 2.0);
                // Half a name at the edge of a phone says nothing.
                let whole = name.always || low.x + name.size.x < camera.screen.size.x;
                let chosen = Some(name.address) == chosen;
                let room = inside.all()
                    && whole
                    && taken.take(low, name.size, name.always && (chosen || !name.dotted));
                if name.dotted && inside.all() {
                    let low = *spot - Vec2::new(BESIDE + name.size.x, name.size.y / 2.0);
                    let side = match room {
                        true => "",
                        false if low.x > 0.0 && taken.take(low, name.size, false) => "left",
                        false => "crowded",
                    };
                    if name.side != side {
                        name.side = side;
                        let classes = name.element.class_list();
                        for one in ["left", "crowded"] {
                            let _ = classes.toggle_with_force(one, one == side);
                        }
                    }
                }
                inside.all() && (room || name.dotted)
            });
            show(&name.element, spot, &mut name.shown);
        };
        // The systems that always show their name come first in the list, then the zones.
        let first = self.list.partition_point(|name| name.always);
        let (always, others) = self.list.split_at_mut(first);
        always.iter_mut().for_each(|name| put(name, &mut taken));
        let outside = camera.eye.y.abs() > OUTSIDE && !self.only_marks;
        for region in &mut self.regions {
            let spot = outside.then(|| camera.place((region.position - camera.eye).as_vec3()));
            let spot = spot.flatten().map(|middle| middle - region.size / 2.0);
            let spot = spot.filter(|low| {
                let high = *low + region.size;
                let inside = low.cmpgt(Vec2::ZERO) & high.cmplt(camera.screen.size);
                inside.all() && taken.take(*low, region.size, false)
            });
            show(&region.element, spot, &mut region.shown);
        }
        others.iter_mut().for_each(|name| put(name, &mut taken));
    }

    /// Finds out which stars have names now. Those that keep theirs keep the element too.
    fn give(&mut self, camera: &Camera, sight: &Sight, shape: &Shape, pool: &Pool, count: usize) {
        let mut wanted: Vec<(Address, bool)> = Vec::new();
        wanted.extend(self.chosen.map(|address| (address, true)));
        wanted.extend(self.pointed.map(|address| (address, true)));
        wanted.extend(self.marks.iter().map(|mark| (mark.address, true)));
        if !self.only_marks {
            // The systems that everyone knows come before those that are only bright.
            let landmarks = self.setting.landmarks.iter();
            wanted.extend(landmarks.filter_map(|one| Some((one.address?, false))));
            let bright = sight.brightest(camera, shape, pool, count, BRIGHT);
            wanted.extend(bright.iter().map(|(address, _)| (*address, false)));
        }

        let mut before = std::mem::take(&mut self.list);
        for (address, always) in wanted {
            if self.list.iter().any(|name| name.address == address) {
                continue;
            }
            let known = before.iter().position(|name| name.address == address);
            let known = known.map(|index| before.swap_remove(index));
            let Some(mut name) = known.or_else(|| self.create(address)) else {
                continue;
            };
            name.always = always;
            let chosen = self.chosen == Some(address);
            let _ = name
                .element
                .class_list()
                .toggle_with_force("chosen", chosen);
            let pointed = self.pointed == Some(address);
            let _ = name
                .element
                .class_list()
                .toggle_with_force("pointed", pointed);
            self.list.push(name);
        }
        for name in before {
            name.element.remove();
        }
        // All at once, so that the browser works out the page once. The size of a name changes when
        // its font arrives or the system is selected.
        for name in &mut self.list {
            name.size = size(&name.element);
        }
        for region in &mut self.regions {
            region.size = size(&region.element);
        }
    }

    fn create(&self, address: Address) -> Option<Name> {
        let mark = self.marks.iter().find(|mark| mark.address == address);
        let planets = mark.and_then(|mark| mark.planets.as_ref());
        let element = match mark {
            Some(mark) => {
                let class = if planets.is_some() {
                    "dotted"
                } else {
                    "marked"
                };
                self.write(&mark.name, class, &mark.colour)
            }
            None => {
                let known = self.setting.landmark(address).is_some();
                let class = if known { "landmark" } else { "" };
                self.write(&self.setting.system_name(address), class, "")
            }
        };
        let element = element.ok()?;
        if let Some(planets) = planets {
            self.write_planets(&element, planets).ok()?;
        }
        Some(Name {
            size: Vec2::ZERO,
            element,
            address,
            position: position(address),
            always: false,
            dotted: planets.is_some(),
            shown: false,
            side: "",
        })
    }
}
