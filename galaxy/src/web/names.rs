//! Names next to the brightest stars, next to the selected one, and next to marked systems.

use glam::{DVec3, Vec2};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlElement};

use crate::{
    address::Address, camera::Camera, names::system, shape::Shape, sight::Sight, stars::position,
};

/// Milliseconds after which other stars can get names.
const PAUSE: f64 = 350.0;
/// Stars that are fainter than this get none.
const BRIGHT: f32 = 24.0;

/// A system that always shows its name.
pub struct Mark {
    pub address: Address,
    pub name: String,
    pub colour: String,
}

struct Name {
    element: HtmlElement,
    address: Address,
    position: DVec3,
    /// Marked, or selected.
    always: bool,
    size: Vec2,
    shown: bool,
}

pub struct Names {
    document: Document,
    place: HtmlElement,
    marks: Vec<Mark>,
    chosen: Option<Address>,
    list: Vec<Name>,
    /// When the names were given out, or nothing if that has to be done again.
    given: Option<f64>,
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
            list: Vec::new(),
            given: None,
        })
    }

    pub fn element(&self) -> &Element {
        &self.place
    }

    pub fn mark(&mut self, marks: Vec<Mark>) {
        self.marks = marks;
        self.list.clear();
        self.place.set_inner_html("");
        self.given = None;
    }

    pub fn choose(&mut self, address: Option<Address>) {
        self.chosen = address;
        self.given = None;
    }

    /// The marked system under a finger.
    pub fn marked_at(&self, camera: &Camera, place: Vec2, within: f32) -> Option<Address> {
        let marks = self.marks.iter().filter_map(|mark| {
            let offset = (position(mark.address) - camera.eye).as_vec3();
            let away = camera.place(offset)?.distance(place);
            (away < within).then_some((mark.address, away))
        });
        marks
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .map(|(address, _)| address)
    }

    /// Moves the names to their stars.
    pub fn place(&mut self, now: f64, camera: &Camera, sight: &Sight, shape: &Shape, count: usize) {
        if self.given.is_none_or(|given| now - given > PAUSE) {
            self.given = Some(now);
            self.give(camera, sight, shape, count);
        }
        let mut taken: Vec<(Vec2, Vec2)> = Vec::with_capacity(self.list.len());
        for name in &mut self.list {
            let offset = (name.position - camera.eye).as_vec3();
            let spot = camera.place(offset).filter(|spot| {
                let inside = spot.cmpgt(Vec2::ZERO) & spot.cmplt(camera.screen.size);
                let low = *spot + Vec2::new(11.0, -name.size.y / 2.0);
                let high = low + name.size;
                let free = taken.iter().all(|(other_low, other_high)| {
                    high.cmplt(*other_low).any() || low.cmpgt(*other_high).any()
                });
                let shows = inside.all() && (free || name.always);
                if shows {
                    taken.push((low, high));
                }
                shows
            });
            let style = name.element.style();
            // These only fail for styles that cannot be changed.
            if let Some(Vec2 { x, y }) = spot {
                let _ = style.set_property("transform", &format!("translate({x:.1}px, {y:.1}px)"));
            }
            if name.shown != spot.is_some() {
                name.shown = spot.is_some();
                let shown = if name.shown { "visible" } else { "hidden" };
                let _ = style.set_property("visibility", shown);
            }
        }
    }

    /// Finds out which stars have names now. Those that keep theirs keep the element too.
    fn give(&mut self, camera: &Camera, sight: &Sight, shape: &Shape, count: usize) {
        let mut wanted: Vec<(Address, bool)> = Vec::new();
        wanted.extend(self.chosen.map(|address| (address, true)));
        wanted.extend(self.marks.iter().map(|mark| (mark.address, true)));
        let bright = sight.brightest(camera, shape, count);
        let bright = bright.iter().filter(|(_, strength)| *strength > BRIGHT);
        wanted.extend(bright.map(|(address, _)| (*address, false)));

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
            self.list.push(name);
        }
        for name in before {
            name.element.remove();
        }
    }

    fn create(&self, address: Address) -> Option<Name> {
        let element: HtmlElement = self.document.create_element("span").ok()?.unchecked_into();
        let text = self.document.create_element("b").ok()?;
        match self.marks.iter().find(|mark| mark.address == address) {
            Some(mark) => {
                text.set_text_content(Some(&mark.name));
                element.set_class_name("marked");
                let _ = element.style().set_property("--by", &mark.colour);
            }
            None => text.set_text_content(Some(&system(address))),
        }
        let _ = element.style().set_property("visibility", "hidden");
        element.append_child(&text).ok()?;
        self.place.append_child(&element).ok()?;
        Some(Name {
            size: Vec2::new(
                element.offset_width() as f32,
                element.offset_height() as f32,
            ),
            element,
            address,
            position: position(address),
            always: false,
            shown: false,
        })
    }
}
