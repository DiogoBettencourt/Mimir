//! Runs the galaxy in a browser: frames, input, and messages to and from the page.
//!
//! The page calls [`open`] with a place, and listens for `galaxy` events on `window`. There is one
//! canvas for as long as the page lives. It moves to the place that was opened last, and rests
//! after [`pause`].

mod film;
mod names;
mod renderer;
mod search;

use std::{cell::RefCell, sync::Arc};

use glam::Vec2;
use js_sys::{Array, Object, Reflect};
use map3d::{
    gl,
    pace::{FrameGate, Measurement, Refresh, RenderScale, Speed},
};
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlCanvasElement, PointerEvent, WheelEvent, Window};

use crate::{
    address::Address,
    camera::{Camera, Screen},
    gesture::{Gesture, Hand},
    kind::Kind,
    place::Place,
    pool::Pool,
    setting::{PICTURE, Setting},
    shape::Shape,
    sight::{Cost, Sight, nearest},
    stars::{find, fingerprint, position},
    voyage::{ARRIVAL, Voyage, WIDE},
};
use film::{ARRIVES, Film, Game};
use names::{Mark, Names};
use renderer::Renderer;

/// What a kind of device gets.
struct Limits {
    /// Stars to draw, and blocks of 64 that there is room for.
    budget: u32,
    blocks: usize,
    /// How much work each frame may put into new stars, as `stars` counts it.
    allowance: u64,
    /// Steps along each ray through the haze.
    steps: f32,
    names: usize,
}

const COMPUTER: Limits = Limits {
    budget: 250_000,
    blocks: 12_288,
    allowance: 250_000,
    steps: 44.0,
    names: 16,
};
const PHONE: Limits = Limits {
    budget: 90_000,
    blocks: 4096,
    allowance: 100_000,
    steps: 28.0,
    names: 9,
};
/// Closer to its star than this, in light years, the page shows the system itself.
const DOORSTEP: f64 = 0.25;
/// How far from a star a finger may be, in CSS pixels, and a mouse.
const FINGER: f32 = 34.0;
const MOUSE: f32 = 14.0;
/// How many stars to offer when a finger could mean several, and how likely each of them has to
/// be, compared to the most likely one.
const OFFERED: usize = 5;
const LIKELY: f32 = 0.6;
/// The score of a system that everyone knows, right under the finger. The brightest others have
/// about as much.
const KNOWN: f32 = 9.0;

enum Event {
    Ready,
    /// The player selected a system, or none.
    Selected,
    /// A finger could mean any of these, the most likely one first. None takes the offer back.
    Offered(Vec<Address>, Vec2),
    /// The player tapped on the replay.
    Tapped,
    /// The view is so close to a star that its planets should show.
    Entered,
    /// Which star the view is at, or how far out it is, has changed.
    Measured(Vec<Speed>),
    Failed(String),
}

struct App {
    window: Window,
    canvas: HtmlCanvasElement,
    shape: Shape,
    pool: Pool,
    sight: Sight,
    voyage: Voyage,
    hand: Hand,
    names: Names,
    /// Whether the last press came from a finger.
    finger: bool,
    /// Whether the page offers stars to choose from.
    offers: bool,
    /// Where the mouse is.
    mouse: Option<Vec2>,
    /// The star under the mouse may be another one, because the mouse, the view or the stars did
    /// something.
    unsure: bool,
    /// The names were chosen while the view still moved or stars were missing.
    early: bool,
    /// The next picture only shows another star as the one under the mouse.
    pointing: bool,
    limits: &'static Limits,
    covered: [f32; 4],
    selected: Option<Address>,
    setting: Arc<Setting>,
    /// The picture of its zones, if they show.
    zones: Vec<u8>,
    /// The replay, while it is open.
    film: Option<Film>,
    /// Whether the page was told that the view is at the star.
    entered: bool,
    cost: Cost,
    /// Whether another look would find more, though the view stands still.
    again: bool,
    running: bool,
    broken: bool,
    waiting: bool,
    renderer: Option<Renderer>,
    drawn: bool,
    gate: FrameGate,
    refresh: Refresh,
    scale: RenderScale,
    measurement: Option<Measurement>,
    recent: Recent,
    events: Vec<Event>,
}

/// Frames and milliseconds since the page last asked for them.
#[derive(Default)]
struct Recent {
    frames: u32,
    time: f64,
    work: f64,
    slowest: f64,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        let message = info.to_string();
        send(&failure(&message));
        wasm_bindgen::throw_str(&message);
    }));
}

/// Shows the galaxy so that it fills `place`. A `calm` one jumps instead of flying.
#[wasm_bindgen]
pub fn open(place: &Element, calm: bool) -> Result<(), JsValue> {
    let known = with_app(|app| {
        app.voyage.calm = calm;
        app.reopen(place)
    });
    if let Some(opened) = known {
        return opened;
    }
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
    place.append_child(&canvas)?;
    let names = Names::new(&document)?;
    place.append_child(names.element())?;
    let limits = if is_phone(&window) { &PHONE } else { &COMPUTER };
    let screen = Screen {
        size: size_of(&canvas),
        covered: [0.0; 4],
    };
    let mut app = App {
        shape: Shape::new(),
        pool: Pool::new(limits.blocks),
        sight: Sight::new(limits.budget),
        voyage: Voyage::new(screen, calm),
        hand: Hand::default(),
        names,
        finger: false,
        offers: false,
        mouse: None,
        unsure: false,
        early: false,
        pointing: false,
        limits,
        covered: [0.0; 4],
        selected: None,
        setting: Arc::default(),
        zones: Vec::new(),
        film: None,
        entered: false,
        cost: Cost::default(),
        again: true,
        running: false,
        broken: false,
        waiting: false,
        renderer: None,
        drawn: false,
        gate: FrameGate::default(),
        refresh: Refresh::default(),
        scale: RenderScale::new(window.device_pixel_ratio() as f32),
        measurement: None,
        recent: Recent::default(),
        events: Vec::new(),
        window,
        canvas,
    };
    let started = app
        .start_drawing()
        .map_err(JsValue::from)
        .and_then(|()| app.listen())
        .and_then(|()| app.resume());
    if started.is_err() {
        app.canvas.remove();
        app.names.element().remove();
        return started;
    }
    APP.set(Some(app));
    Ok(())
}

/// Stops drawing until the next [`resume`] or [`open`].
#[wasm_bindgen]
pub fn pause() {
    with_app(|app| app.running = false);
}

#[wasm_bindgen]
pub fn resume() -> Result<(), JsValue> {
    with_app(App::resume).unwrap_or(Ok(()))
}

/// Tells how much of each edge something else covers, in CSS pixels. Before the first picture,
/// this also fits the galaxy to the rest.
#[wasm_bindgen(js_name = setInsets)]
pub fn set_insets(top: f32, right: f32, bottom: f32, left: f32) {
    with_app(|app| {
        app.covered = [top, right, bottom, left];
        if !app.drawn {
            app.fit();
            app.voyage = Voyage::new(app.voyage.screen, app.voyage.calm);
        }
    });
}

/// Flies to a system by its address, and selects it. Returns whether it exists. `distance` is how
/// many light years from it to stop.
#[wasm_bindgen]
pub fn visit(address: &str, distance: Option<f64>) -> bool {
    let visited = with_app(|app| {
        let address = address.parse().ok()?;
        find(&app.shape, address)?;
        app.select(Some(address));
        app.voyage.visit(address, distance.unwrap_or(ARRIVAL));
        Some(())
    });
    visited.flatten().is_some()
}

/// Starts the replay of a war over these systems with their planets, and the colours of the players,
/// as in `Film::new`. The galaxy steps back for it: its zones and most names go, and a tap only
/// sends a `tapped` event. Without a system, that ends again.
#[wasm_bindgen]
pub fn stage(systems: &str, colours: &str) {
    with_app(|app| {
        app.film = Film::new(&app.shape, systems, colours);
        app.voyage.floats = false;
        app.names.only_marks(app.film.is_some());
        app.names
            .choose(app.selected.filter(|_| app.film.is_none()));
        app.take_back();
        app.show_zones();
        if app.film.is_some() {
            app.selected = None;
            app.entered = false;
        }
        app.names.quiet = false;
        app.voyage.touch();
    });
}

/// Goes on with the replay: who holds what now, as in `Film::go`, and the planet of the battle that
/// led to it with the numbers of the winner, the other side and who held the planet before, or -1
/// for nobody. The view flies there, and both sides meet after `wait` seconds. Without a planet, it
/// shows everything. `force` is how much the battle matters, up to 1.
#[wasm_bindgen]
pub fn act(
    held: &str,
    battle: &str,
    winner: usize,
    loser: usize,
    before: i32,
    wait: f64,
    force: f32,
) {
    with_app(|app| {
        app.fit();
        let Some(film) = &mut app.film else { return };
        let place = battle.parse::<Place>().ok();
        let game = place.map(|place| Game {
            place,
            sides: [winner, loser],
            before: before.try_into().ok(),
            force,
        });
        app.names.choose(place.map(|place| place.system));
        film.go(held, game);
        let voyage = &mut app.voyage;
        match film.shoot(wait, &voyage.view, voyage.screen) {
            Some(view) => voyage.shoot(view, wait - ARRIVES),
            None => app.show_all(),
        }
        if let (Some(film), true) = (&mut app.film, app.voyage.calm) {
            film.skip();
        }
        app.voyage.touch();
    });
}

/// Lets the view of the replay float, or rest.
#[wasm_bindgen]
pub fn float(on: bool) {
    with_app(|app| {
        app.voyage.floats = on && app.film.is_some();
        app.voyage.touch();
    });
}

/// Flies back until the whole galaxy shows.
#[wasm_bindgen]
pub fn home() {
    with_app(|app| {
        app.select(None);
        app.voyage.home();
    });
}

/// Gives the galaxy a setting, in the lines of [`Setting::to_lines`]: zones, a rift, and names.
/// Without `zoned`, only the names.
#[wasm_bindgen(js_name = setSetting)]
pub fn set_setting(lines: &str, zoned: bool) -> Result<(), JsValue> {
    let setting = Arc::new(Setting::from_lines(lines));
    with_app(|app| {
        if app.setting != setting || zoned == app.zones.is_empty() {
            app.zones = match zoned && !(setting.zones.is_empty() && setting.rifts.is_empty()) {
                true => setting.picture(),
                false => Vec::new(),
            };
            app.show_zones();
        }
        app.setting = setting.clone();
        app.voyage.touch();
        app.names.set(setting)
    })
    .unwrap_or(Ok(()))
}

/// The address of the system closest to a place in the middle of the disc, in light years east and
/// south of the middle of the galaxy.
#[wasm_bindgen(js_name = closest)]
pub fn closest(east: f64, south: f64) -> Option<String> {
    let place = glam::DVec3::new(east, 0.0, south);
    let address = with_app(|app| nearest(&app.shape, place)).flatten()?;
    Some(address.to_string())
}

/// What the view looks at, as light years east, up and south of the middle of the galaxy, and how
/// far away from that it is.
#[wasm_bindgen]
pub fn focus() -> Option<Vec<f64>> {
    with_app(|app| {
        let view = &app.voyage.view;
        let [x, y, z] = view.focus.to_array();
        vec![x, y, z, view.distance]
    })
}

/// Multiplies the distance of the view.
#[wasm_bindgen]
pub fn zoom(factor: f64) {
    with_app(|app| {
        let middle = app.voyage.screen.middle();
        app.voyage.zoom(factor, middle);
    });
}

/// Sets the systems that always show their name, as a list of `{ address, name, colour }`. With
/// `planets`, a list of the colours of their holders or `null`, a dot for each of them shows below
/// the name, and the name itself only where there is room.
#[wasm_bindgen(js_name = setMarks)]
pub fn set_marks(marks: &Array) {
    let read = |mark: JsValue| {
        let text = |key: &str| Reflect::get(&mark, &key.into()).ok()?.as_string();
        let address = text("address")?.parse().ok()?;
        Some(Mark {
            address,
            name: text("name")?,
            colour: text("colour").unwrap_or_default(),
            planets: planets(&mark),
        })
    };
    let marks = marks.iter().filter_map(read).collect();
    with_app(|app| {
        app.names.mark(marks);
        app.voyage.touch();
    });
}

fn planets(mark: &JsValue) -> Option<Vec<Option<String>>> {
    let colours = Reflect::get(mark, &"planets".into()).ok()?;
    let colours: Array = colours.dyn_into().ok()?;
    Some(colours.iter().map(|one| one.as_string()).collect())
}

/// What is known about a system: `name`, `address`, `kind`, `heat` in kelvin, `light` compared to
/// the sun, and `x`, `y` and `z` in light years from the middle. `null` if it does not exist.
#[wasm_bindgen]
pub fn describe(address: &str) -> Option<Object> {
    with_app(|app| {
        let address: Address = address.parse().ok()?;
        let star = find(&app.shape, address)?;
        let kind = Kind::of(address.cell.level(), star);
        let place = position(address);
        Some(object([
            ("address", address.to_string().into()),
            ("name", app.setting.system_name(address).into()),
            ("kind", kind.label.into()),
            ("heat", kind.heat.into()),
            ("light", kind.light.into()),
            ("x", place.x.into()),
            ("y", place.y.into()),
            ("z", place.z.into()),
        ]))
    })?
}

/// A number that is the same on every device as long as the galaxy is.
#[wasm_bindgen(js_name = fingerprint)]
pub fn galaxy_fingerprint() -> Option<String> {
    with_app(|app| fingerprint(&app.shape).to_string())
}

/// Runs something on the app, and tells the page what came of it.
fn with_app<T>(change: impl FnOnce(&mut App) -> T) -> Option<T> {
    let (result, messages) = APP.with_borrow_mut(|app| {
        let app = app.as_mut()?;
        let result = change(app);
        let events = std::mem::take(&mut app.events);
        let messages: Vec<_> = events.iter().map(|event| app.message(event)).collect();
        Some((result, messages))
    })?;
    // The page may call back at once, so the app must not be in use any more.
    for detail in messages {
        send(&detail);
    }
    Some(result)
}

fn send(detail: &Object) {
    let init = web_sys::CustomEventInit::new();
    init.set_detail(detail);
    if let (Some(window), Ok(event)) = (
        web_sys::window(),
        web_sys::CustomEvent::new_with_event_init_dict("galaxy", &init),
    ) {
        let _ = window.dispatch_event(&event);
    }
}

fn request_frame(window: &Window) -> Result<(), JsValue> {
    thread_local! {
        static FRAME: Closure<dyn FnMut(f64)> = Closure::new(|now| {
            with_app(|app| app.tick(now));
        });
    }
    FRAME.with(|frame| window.request_animation_frame(frame.as_ref().unchecked_ref()))?;
    Ok(())
}

/// In CSS pixels.
fn size_of(canvas: &HtmlCanvasElement) -> Vec2 {
    Vec2::new(canvas.client_width() as f32, canvas.client_height() as f32).max(Vec2::ONE)
}

fn is_phone(window: &Window) -> bool {
    let touch = window.match_media("(pointer: coarse)").ok().flatten();
    touch.is_some_and(|query| query.matches())
}

impl App {
    fn reopen(&mut self, place: &Element) -> Result<(), JsValue> {
        if self.broken {
            return Err("The galaxy stopped working earlier.".into());
        }
        place.append_child(&self.canvas)?;
        place.append_child(self.names.element())?;
        // As the first time, also for the page, which waits until there is a picture.
        self.drawn = false;
        self.selected = None;
        self.names.choose(None);
        self.resume()
    }

    fn start_drawing(&mut self) -> Result<(), String> {
        let gl = gl::context(&self.canvas)?;
        self.renderer = Some(Renderer::new(gl, &self.shape, &mut self.pool)?);
        self.show_zones();
        self.voyage.touch();
        Ok(())
    }

    fn show_zones(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            let shown = self.film.is_none();
            renderer.show_zones(PICTURE, if shown { &self.zones } else { &[] });
        }
    }

    fn resume(&mut self) -> Result<(), JsValue> {
        self.voyage.touch();
        self.entered = false;
        self.running = true;
        self.wait()
    }

    fn wait(&mut self) -> Result<(), JsValue> {
        if !self.waiting {
            self.waiting = true;
            request_frame(&self.window)?;
        }
        Ok(())
    }

    fn select(&mut self, address: Option<Address>) {
        if address != self.selected {
            self.selected = address;
            self.names.choose(address);
            self.entered = false;
            self.voyage.touch();
            self.take_back();
            self.events.push(Event::Selected);
        }
    }

    fn tick(&mut self, now: f64) {
        self.waiting = false;
        if !self.running {
            return;
        }
        if let Err(error) = self.wait() {
            self.events.push(Event::Failed(format!("{error:?}")));
        }
        self.refresh.tick(now);
        if let Some(gap) = self.gate.open(now)
            && let Err(message) = self.step(now, gap)
        {
            self.renderer = None;
            self.broken = true;
            self.events.push(Event::Failed(message));
        }
    }

    fn step(&mut self, now: f64, gap: f64) -> Result<(), String> {
        let started = self.clock();
        let size = self.fit();
        // Longer steps, such as after the page was hidden, would make the view jump.
        let seconds = (gap / 1000.0).min(0.1);
        if let Some(film) = &mut self.film
            && (film.is_busy() || self.voyage.floats)
        {
            film.clock += seconds;
            self.voyage.touch();
        }
        let moved = self.voyage.advance(seconds);
        let Some(renderer) = &mut self.renderer else {
            return Ok(());
        };
        if !renderer.is_ready()? {
            self.voyage.touch();
            return Ok(());
        }
        if self.film.is_none()
            && self.voyage.wants_star()
            && !self.hand.is_down()
            && let Some(address) = nearest(&self.shape, self.voyage.view.focus)
        {
            self.voyage.settle(address);
            self.select(Some(address));
        }
        if !moved && !self.hand.is_down() {
            self.point();
        }
        let Some(renderer) = &mut self.renderer else {
            return Ok(());
        };
        if !moved && !self.again && self.measurement.is_none() {
            if std::mem::take(&mut self.early) {
                self.names.renew();
                self.place_names(now, &self.voyage.camera());
            }
            return Ok(());
        }

        let mut camera = self.voyage.camera();
        if let Some(film) = &self.film {
            let shock = film.shock();
            let distance = self.voyage.view.distance;
            let thrown = (camera.right * shock.thrown.x + camera.up * shock.thrown.y).as_dvec3();
            camera.eye += camera.ahead.as_dvec3() * distance * shock.closer + thrown * distance;
            // Among the planets, the names of far systems would only be in the way.
            self.names.quiet = film.near(camera.eye).is_some();
        }
        // The first picture shows everything at once.
        let allowance = match self.drawn {
            true => self.limits.allowance,
            false => u64::MAX / 2,
        };
        let look = self
            .sight
            .look(&camera, &self.shape, &mut self.pool, allowance);
        (self.cost, self.again) = look;
        renderer.send(&mut self.pool);
        let ratio = size.0 as f32 / camera.screen.size.x;
        let steps = self.limits.steps;
        let film = self.film.as_mut();
        renderer.draw(&camera, &self.sight, size, ratio, steps, film.as_deref())?;
        self.place_names(now, &camera);
        self.early = true;
        // Names move when a star is pointed at. Looking again after that could go on forever.
        self.unsure |= !std::mem::take(&mut self.pointing);

        if !self.drawn {
            self.drawn = true;
            self.events.push(Event::Ready);
            return Ok(());
        }
        let at_star = self.voyage.is_at_star() && self.voyage.view.distance < DOORSTEP;
        if at_star != self.entered {
            self.entered = at_star;
            if at_star {
                self.events.push(Event::Entered);
            }
        }
        let work = self.clock() - started;
        self.recent.frames += 1;
        self.recent.time += gap;
        self.recent.work += work;
        self.recent.slowest = self.recent.slowest.max(work);
        if let Some(measurement) = &mut self.measurement {
            let speeds = measurement.frame(now, gap, work, size).map(<[_]>::to_vec);
            if let Some(speeds) = speeds {
                self.stop_measuring();
                self.events.push(Event::Measured(speeds));
            }
        } else if moved {
            self.scale.frame(gap);
        }
        Ok(())
    }

    fn place_names(&mut self, now: f64, camera: &Camera) {
        let count = self.limits.names;
        self.names
            .place(now, camera, &self.sight, &self.shape, &self.pool, count);
    }

    /// Gives the canvas the right number of pixels.
    fn fit(&mut self) -> (u32, u32) {
        let screen = Screen {
            size: size_of(&self.canvas),
            covered: self.covered,
        };
        if self.voyage.resize(screen) && self.film.as_ref().is_some_and(Film::shows_all) {
            self.show_all();
        }
        self.scale
            .set_device_ratio(self.window.device_pixel_ratio() as f32);
        let measured = self.measurement.as_ref().map_or(1.0, Measurement::scale);
        let pixels = (screen.size * self.scale.ratio() * measured).round();
        let limit = self.renderer.as_ref().map(Renderer::limit);
        let pixels = pixels.min(limit.unwrap_or(Vec2::splat(4096.0)));
        let size = (pixels.x as u32, pixels.y as u32);
        // Setting a size clears the canvas, even when it is the same.
        if (self.canvas.width(), self.canvas.height()) != size {
            self.canvas.set_width(size.0);
            self.canvas.set_height(size.1);
            self.voyage.touch();
        }
        size
    }

    /// Flies to where all of the replay shows.
    fn show_all(&mut self) {
        let Some(film) = &self.film else { return };
        let voyage = &mut self.voyage;
        match &film.systems[..] {
            [system] => voyage.shoot(system.whole(&voyage.view, voyage.screen), WIDE),
            systems => voyage.show(&systems.iter().map(|one| one.star).collect::<Vec<_>>()),
        }
    }

    fn follow(&mut self, gesture: Gesture) {
        if let (Gesture::Tap(_), true) = (gesture, self.film.is_some()) {
            self.events.push(Event::Tapped);
        } else if let Gesture::Tap(place) = gesture {
            let meant = self.meant(place, if self.finger { FINGER } else { MOUSE });
            match meant[..] {
                // A mouse has shown which one it is before.
                [first, _, ..] if !self.finger => self.go(first),
                [only] => self.go(only),
                [] => {}
                _ => {
                    self.offers = true;
                    self.events.push(Event::Offered(meant, place));
                }
            }
        }
        self.voyage.follow(gesture);
    }

    fn go(&mut self, address: Address) {
        self.select(Some(address));
        let distance = self.voyage.view.distance.min(ARRIVAL);
        self.voyage.visit(address, distance);
    }

    /// The systems that someone may mean who points at a place, the most likely one first.
    fn meant(&self, place: Vec2, within: f32) -> Vec<Address> {
        let camera = self.voyage.camera();
        // Whoever points at a name means that system.
        if let Some(address) = self.names.at(&camera, place) {
            return vec![address];
        }
        let known = self.names.known().filter_map(|address| {
            let offset = (position(address) - camera.eye).as_vec3();
            let away = camera.place(offset)?.distance(place) / within;
            (away < 1.0).then_some((address, (1.0 - away * away) * KNOWN))
        });
        let mut all: Vec<_> = known.collect();
        all.extend(
            self.sight
                .pick(&camera, &self.shape, &self.pool, place, within, OFFERED),
        );
        all.sort_unstable_by(|one, other| other.1.total_cmp(&one.1));
        let least = all.first().map_or(0.0, |(_, best)| best * LIKELY);
        let mut meant = Vec::with_capacity(OFFERED);
        for (address, score) in all {
            if score > least && meant.len() < OFFERED && !meant.contains(&address) {
                meant.push(address);
            }
        }
        meant
    }

    /// Shows which system a click would choose.
    fn point(&mut self) {
        let Some(place) = self.mouse.filter(|_| self.unsure) else {
            return;
        };
        self.unsure = false;
        let meant = self.meant(place, MOUSE).first().copied();
        if self.names.point(meant) {
            let shape = if meant.is_some() { "pointer" } else { "" };
            let _ = self.canvas.style().set_property("cursor", shape);
            self.pointing = true;
            self.voyage.touch();
        }
    }

    fn take_back(&mut self) {
        if std::mem::take(&mut self.offers) {
            self.events.push(Event::Offered(Vec::new(), Vec2::ZERO));
        }
    }

    fn stop_measuring(&mut self) {
        self.measurement = None;
        self.voyage.spinning = false;
    }

    fn clock(&self) -> f64 {
        self.window.performance().map_or(0.0, |clock| clock.now())
    }

    fn listen(&self) -> Result<(), JsValue> {
        let place =
            |event: &PointerEvent| Vec2::new(event.offset_x() as f32, event.offset_y() as f32);
        let id = |event: &PointerEvent| event.pointer_id() as u64;

        self.on("pointerdown", move |app, event: PointerEvent| {
            // Without this, a finger that slides onto a button would get lost.
            let _ = app.canvas.set_pointer_capture(event.pointer_id());
            app.finger = event.pointer_type() == "touch";
            app.take_back();
            let turns = event.button() != 0 || event.shift_key() || event.ctrl_key();
            app.hand.press(id(&event), place(&event), turns);
        })?;
        self.on("pointermove", move |app, event: PointerEvent| {
            if let Some(gesture) = app.hand.slide(id(&event), place(&event)) {
                app.follow(gesture);
            }
            if event.pointer_type() == "mouse" {
                app.mouse = Some(place(&event));
                app.unsure = true;
            }
        })?;
        self.on("pointerleave", |app, _: PointerEvent| {
            app.mouse = None;
            if app.names.point(None) {
                app.voyage.touch();
            }
        })?;
        self.on("pointerup", move |app, event: PointerEvent| {
            if let Some(gesture) = app.hand.release(id(&event)) {
                app.follow(gesture);
            }
        })?;
        self.on("pointercancel", move |app, event: PointerEvent| {
            app.hand.cancel(id(&event));
        })?;
        self.on("contextmenu", |_, event: web_sys::Event| {
            event.prevent_default();
        })?;
        self.on("wheel", |app, event: WheelEvent| {
            event.prevent_default();
            app.take_back();
            let lines = match event.delta_mode() {
                WheelEvent::DOM_DELTA_PIXEL => event.delta_y() / 100.0,
                _ => event.delta_y() / 3.0,
            };
            // Two fingers on a touchpad come as small steps with this key.
            let speed = if event.ctrl_key() { 1.6 } else { 0.24 };
            let place = Vec2::new(event.offset_x() as f32, event.offset_y() as f32);
            app.voyage
                .glide((lines.clamp(-4.0, 4.0) * speed).exp(), place);
        })?;

        // Android takes the graphics chip away from pages in the background when memory is low.
        self.on("webglcontextlost", |app, event: web_sys::Event| {
            // Tells the browser that the map can start again.
            event.prevent_default();
            app.renderer = None;
            app.stop_measuring();
        })?;
        self.on("webglcontextrestored", |app, _: web_sys::Event| {
            if let Err(message) = app.start_drawing() {
                app.broken = true;
                app.events.push(Event::Failed(message));
            }
        })
    }

    fn on<E: JsCast + 'static>(
        &self,
        name: &str,
        react: impl Fn(&mut App, E) + 'static,
    ) -> Result<(), JsValue> {
        let closure = Closure::<dyn Fn(web_sys::Event)>::new(move |event: web_sys::Event| {
            with_app(|app| react(app, event.unchecked_into()));
        });
        self.canvas
            .add_event_listener_with_callback(name, closure.as_ref().unchecked_ref())?;
        // The galaxy lives as long as the page.
        closure.forget();
        Ok(())
    }

    fn message(&self, event: &Event) -> Object {
        let address = || self.selected.map(|one| one.to_string()).into();
        match event {
            Event::Ready => object([("type", "ready".into())]),
            Event::Selected => object([("type", "selected".into()), ("address", address())]),
            Event::Offered(meant, place) => {
                let meant: Array = meant
                    .iter()
                    .map(|one| one.to_string())
                    .map(JsValue::from)
                    .collect();
                object([
                    ("type", "offered".into()),
                    ("addresses", meant.into()),
                    ("x", place.x.into()),
                    ("y", place.y.into()),
                ])
            }
            Event::Tapped => object([("type", "tapped".into())]),
            Event::Entered => object([("type", "entered".into()), ("address", address())]),
            Event::Measured(speeds) => {
                let pass = |speed: &Speed| {
                    object([
                        ("frame", speed.frame.into()),
                        ("work", speed.work.into()),
                        ("slowest", speed.slowest.into()),
                        ("width", speed.width.into()),
                        ("height", speed.height.into()),
                    ])
                };
                let passes: Array = speeds.iter().map(pass).collect();
                object([
                    ("type", "measured".into()),
                    ("passes", passes.into()),
                    ("refresh", self.refresh.rate().into()),
                ])
            }
            Event::Failed(message) => failure(message),
        }
    }
}

fn failure(message: &str) -> Object {
    object([("type", "failed".into()), ("message", message.into())])
}

fn object<const N: usize>(fields: [(&str, JsValue); N]) -> Object {
    let object = Object::new();
    for (key, value) in fields {
        // Setting a property on a plain object cannot fail.
        let _ = Reflect::set(&object, &key.into(), &value);
    }
    object
}

/// Measures speed while the view turns, and sends a `measured` event at the end.
#[wasm_bindgen]
pub fn measure() {
    with_app(|app| {
        app.voyage.spinning = true;
        app.measurement = Some(Measurement::default());
    });
}

#[wasm_bindgen(js_name = stopMeasuring)]
pub fn stop_measuring() {
    with_app(App::stop_measuring);
}

/// Where the view is and what it costs. Frames and times count since the last call.
#[wasm_bindgen]
pub fn stats() -> Option<Object> {
    with_app(|app| {
        let recent = std::mem::take(&mut app.recent);
        let frames = f64::from(recent.frames);
        object([
            ("fps", (1000.0 * frames / recent.time.max(1.0)).into()),
            ("work", (recent.work / frames.max(1.0)).into()),
            ("slowest", recent.slowest.into()),
            ("width", app.canvas.width().into()),
            ("height", app.canvas.height().into()),
            ("distance", app.voyage.view.distance.into()),
            ("flying", app.voyage.is_flying().into()),
            ("stars", app.cost.stars.into()),
            ("cubes", app.cost.cubes.into()),
            ("looked", app.cost.looked.into()),
            ("made", (app.pool.total as f64).into()),
            ("bytes", (app.pool.bytes() as f64).into()),
            ("settled", (!app.again).into()),
        ])
    })
}
