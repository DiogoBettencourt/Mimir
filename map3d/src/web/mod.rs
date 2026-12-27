//! Runs the map in a browser: frames, input, and messages to and from the page.
//!
//! The page calls [`open`] with a place and a campaign's map, and listens for `map3d` events on
//! `window`. There is one canvas for as long as the page lives, because browsers only allow a few.
//! It moves to the place that was opened last, and rests after [`pause`].

mod bake;
mod gl;
mod read;
mod renderer;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use glam::Vec2;
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::{
    Element, HtmlCanvasElement, HtmlElement, MessageEvent, PointerEvent, WheelEvent, Window, Worker,
};

use crate::{
    map::{Map, Tap},
    pace::{FrameGate, Measurement, Refresh, RenderScale, Speed},
    scene::Galaxy,
};
use bake::{Bakery, FINE_PARTS, Progress};
use renderer::Renderer;

/// Milliseconds per frame that the page itself may spend on generating planets: while someone is
/// moving the map, and once nobody has for a while.
const BAKE_TIME: f64 = 8.0;
const QUIET_BAKE_TIME: f64 = 30.0;
/// Milliseconds after the last touch until that is so.
const QUIET: f64 = 1000.0;

/// Something that happened on the map.
enum Event {
    /// The first picture is on the screen.
    Ready,
    /// Another planet can be seen.
    Loading {
        done: usize,
        total: usize,
    },
    /// Another part of a planet has its fine textures.
    Sharpening {
        done: usize,
        total: usize,
    },
    /// Every planet has its fine textures.
    Complete,
    /// The map goes into a system, or back to the galaxy.
    Entered(Option<usize>),
    /// The selection changed.
    Selected,
    Measured(Vec<Speed>),
    /// The graphics chip was taken away during a measurement.
    Interrupted,
    Failed(String),
}

struct App {
    window: Window,
    canvas: HtmlCanvasElement,
    /// Holds an element for the name of each star or planet on the screen, which the map moves.
    names: Option<Element>,
    map: Map,
    running: bool,
    /// Whether drawing does not work on this device.
    broken: bool,
    /// Whether the browser will call for the next frame.
    waiting: bool,
    /// Missing while the browser has taken the graphics chip away.
    renderer: Option<Renderer>,
    bakery: Bakery,
    /// Planets that can be seen, and parts of planets that are fine.
    shown: usize,
    sharpened: usize,
    drawn: bool,
    /// When someone last moved the map.
    touched: f64,
    gate: FrameGate,
    refresh: Refresh,
    scale: RenderScale,
    measurement: Option<Measurement>,
    /// Frames and milliseconds since the page last asked for them.
    recent: Recent,
    /// Sent once the app is no longer in use, because the page may call back at once.
    events: Vec<Event>,
}

#[derive(Default)]
struct Recent {
    frames: u32,
    time: f64,
    work: f64,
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

/// Shows a campaign's map, given as the JSON of `CampaignMap`, starting with the galaxy, or with
/// its system if there is just one. It fills
/// `place`. A `calm` map jumps instead of flying.
#[wasm_bindgen]
pub fn open(place: &Element, map: &str, calm: bool) -> Result<(), JsValue> {
    let map = read::campaign_map(map)?;
    let galaxy = Galaxy::new(map);
    let create = |canvas: &HtmlCanvasElement| {
        let mut map = Map::new(galaxy, size_of(canvas));
        map.calm = calm;
        map
    };
    let window = web_sys::window().ok_or("no window")?;
    let mut known = APP.take();
    if let Some(app) = &mut known {
        place.append_child(&app.canvas)?;
        app.map = create(&app.canvas);
        app.visit();
        app.drawn = false;
        let resumed = app.resume();
        let broken = app.broken;
        APP.set(known);
        return match broken {
            true => Err("The map stopped working earlier.".into()),
            false => resumed,
        };
    }

    let document = window.document().ok_or("no document")?;
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
    place.append_child(&canvas)?;
    let mut app = App {
        map: create(&canvas),
        broken: false,
        names: None,
        running: false,
        waiting: false,
        renderer: None,
        bakery: Bakery::default(),
        shown: 0,
        sharpened: 0,
        drawn: false,
        touched: f64::MIN,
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
        return started;
    }
    APP.set(Some(app));
    Ok(())
}

/// Stops drawing until the next [`open`].
#[wasm_bindgen]
pub fn pause() {
    with_app(|app| {
        app.running = false;
        app.names = None;
    });
}

/// Sets the element whose children are the names of the stars or planets on the screen.
#[wasm_bindgen(js_name = setNames)]
pub fn set_names(names: Option<Element>) {
    with_app(|app| app.names = names);
}

/// Goes into a system by its place in the list. Without a number, goes back to the galaxy.
#[wasm_bindgen(js_name = enterSystem)]
pub fn enter_system(index: Option<usize>) {
    with_app(|app| app.enter(index));
}

/// Runs something on the app, and tells the page what came of it.
fn with_app(change: impl FnOnce(&mut App)) {
    let messages = APP.with_borrow_mut(|app| {
        let app = app.as_mut()?;
        change(app);
        let events = std::mem::take(&mut app.events);
        Some(
            events
                .iter()
                .map(|event| app.describe(event))
                .collect::<Vec<_>>(),
        )
    });
    for detail in messages.unwrap_or_default() {
        send(&detail);
    }
}

fn send(detail: &Object) {
    let init = web_sys::CustomEventInit::new();
    init.set_detail(detail);
    if let (Some(window), Ok(event)) = (
        web_sys::window(),
        web_sys::CustomEvent::new_with_event_init_dict("map3d", &init),
    ) {
        let _ = window.dispatch_event(&event);
    }
}

fn request_frame(window: &Window) -> Result<(), JsValue> {
    thread_local! {
        static FRAME: Closure<dyn FnMut(f64)> = Closure::new(|now| with_app(|app| app.tick(now)));
    }
    FRAME.with(|frame| window.request_animation_frame(frame.as_ref().unchecked_ref()))?;
    Ok(())
}

/// In CSS pixels.
fn size_of(canvas: &HtmlCanvasElement) -> Vec2 {
    Vec2::new(canvas.client_width() as f32, canvas.client_height() as f32).max(Vec2::ONE)
}

impl App {
    fn start_drawing(&mut self) -> Result<(), String> {
        let gl = gl::context(&self.canvas)?;
        self.renderer = Some(Renderer::new(gl)?);
        self.visit();
        Ok(())
    }

    /// Starts on the planets of another system.
    fn visit(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            renderer.visit(&self.map.bodies);
        }
        self.shown = 0;
        self.sharpened = 0;
        self.bakery.start(&self.map.bodies);
    }

    fn enter(&mut self, system: Option<usize>) {
        if self.map.enter(system) {
            self.visit();
        }
        self.events.push(Event::Entered(system.or(self.map.only())));
    }

    fn resume(&mut self) -> Result<(), JsValue> {
        self.running = true;
        if !self.waiting {
            self.waiting = true;
            request_frame(&self.window)?;
        }
        Ok(())
    }

    /// Moves the names to their stars or planets.
    fn place_names(&self) {
        let Some(names) = &self.names else {
            return;
        };
        let names = names.children();
        for (index, place) in (0..).zip(self.map.names()) {
            let Some(name) = names.item(index) else {
                break;
            };
            let style = name.unchecked_into::<HtmlElement>().style();
            // These only fail for styles that cannot be changed.
            let _ = match place {
                None => style.set_property("visibility", "hidden"),
                Some(Vec2 { x, y }) => style
                    .set_property("transform", &format!("translate({x:.1}px, {y:.1}px)"))
                    .and_then(|()| style.set_property("visibility", "visible")),
            };
        }
    }

    /// The browser has a new picture to show.
    fn tick(&mut self, now: f64) {
        self.waiting = false;
        if !self.running {
            return;
        }
        if let Err(error) = self.resume() {
            self.events.push(Event::Failed(format!("{error:?}")));
        }
        self.refresh.tick(now);
        if let Some(gap) = self.gate.open(now)
            && let Err(message) = self.draw(now, gap)
        {
            self.fail(message);
        }
    }

    fn fail(&mut self, message: String) {
        self.renderer = None;
        self.broken = true;
        self.events.push(Event::Failed(message));
    }

    fn draw(&mut self, now: f64, gap: f64) -> Result<(), String> {
        let started = self.clock();
        let size = self.fit();
        // Longer steps, such as after the page was hidden, would make the camera jump.
        self.map.advance((gap / 1000.0).min(0.1) as f32);

        if let Some(renderer) = &mut self.renderer
            && renderer.is_ready()?
        {
            renderer.draw(&self.map, size);
            self.place_names();
            if !self.drawn {
                self.drawn = true;
                self.events.push(Event::Ready);
            }
        }

        let work = self.clock() - started;
        self.recent.frames += 1;
        self.recent.time += gap;
        self.recent.work += work;

        if let Some(measurement) = &mut self.measurement {
            let speeds = measurement.frame(now, gap, work, size).map(<[_]>::to_vec);
            if let Some(speeds) = speeds {
                self.stop_measuring();
                self.events.push(Event::Measured(speeds));
            }
        } else if !self.bakery.is_done() {
            if self.bakery.is_alone() {
                let quiet = now - self.touched > QUIET;
                self.bake(started + if quiet { QUIET_BAKE_TIME } else { BAKE_TIME });
            }
        } else {
            self.scale.frame(gap);
        }
        Ok(())
    }

    /// Generates planets until it is time for the next frame.
    fn bake(&mut self, until: f64) {
        while self.renderer.is_some()
            && let Some(progress) = self.bakery.step()
        {
            let uploads = progress.part.is_some();
            self.add(progress);
            // Uploading takes time that the clock here cannot see.
            if uploads || self.clock() >= until {
                break;
            }
        }
    }

    fn add(&mut self, progress: Progress) {
        if let (Some(renderer), Some(part)) = (&mut self.renderer, &progress.part) {
            renderer.add(progress.planet, part);
        }
        let planets = self.map.bodies.len();
        if progress.fine {
            if progress.part.is_some() {
                self.sharpened += 1;
                self.events.push(Event::Sharpening {
                    done: self.sharpened,
                    total: planets * FINE_PARTS,
                });
            }
        } else if progress.done {
            self.shown += 1;
            self.events.push(Event::Loading {
                done: self.shown,
                total: planets,
            });
        }
        if progress.done && self.bakery.is_done() {
            self.events.push(Event::Complete);
        }
    }

    /// Gives the canvas the right number of pixels.
    fn fit(&mut self) -> (u32, u32) {
        let screen = size_of(&self.canvas);
        self.map.resize(screen);
        self.scale
            .set_device_ratio(self.window.device_pixel_ratio() as f32);
        let measured = self.measurement.as_ref().map_or(1.0, Measurement::scale);
        let pixels = (screen * self.scale.ratio() * measured).round();
        let size = (pixels.x as u32, pixels.y as u32);
        // Setting a size clears the canvas, even when it is the same.
        if (self.canvas.width(), self.canvas.height()) != size {
            self.canvas.set_width(size.0);
            self.canvas.set_height(size.1);
        }
        size
    }

    fn stop_measuring(&mut self) {
        self.measurement = None;
        self.bakery.pause(false);
        self.map.spinning = false;
    }

    fn clock(&self) -> f64 {
        now_in(&self.window)
    }

    fn listen(&self) -> Result<(), JsValue> {
        let place =
            |event: &PointerEvent| Vec2::new(event.offset_x() as f32, event.offset_y() as f32);
        let id = |event: &PointerEvent| event.pointer_id() as u64;

        self.on("pointerdown", move |app, event: PointerEvent| {
            if event.button() == 0 {
                // Without this, a finger that slides onto a button would get lost.
                let _ = app.canvas.set_pointer_capture(event.pointer_id());
                app.touched = event.time_stamp();
                app.map.press(id(&event), place(&event));
            }
        })?;
        self.on("pointermove", move |app, event: PointerEvent| {
            if event.buttons() != 0 {
                app.touched = event.time_stamp();
            }
            app.map.move_to(id(&event), place(&event));
        })?;
        self.on("pointerup", move |app, event: PointerEvent| {
            match app.map.release(id(&event)) {
                Some(Tap::Star(index)) => app.enter(Some(index)),
                Some(Tap::Planet) => app.events.push(Event::Selected),
                None => {}
            }
        })?;
        self.on("pointercancel", move |app, event: PointerEvent| {
            app.map.cancel(id(&event));
        })?;
        self.on("wheel", |app, event: WheelEvent| {
            event.prevent_default();
            app.touched = event.time_stamp();
            let lines = match event.delta_mode() {
                WheelEvent::DOM_DELTA_PIXEL => event.delta_y() / 100.0,
                _ => event.delta_y(),
            };
            app.map.scroll(lines as f32);
        })?;

        // Android takes the graphics chip away from pages in the background when memory is low.
        self.on("webglcontextlost", |app, event: web_sys::Event| {
            // Tells the browser that the map can start again.
            event.prevent_default();
            app.renderer = None;
            if app.measurement.is_some() {
                app.stop_measuring();
                app.events.push(Event::Interrupted);
            }
        })?;
        self.on("webglcontextrestored", |app, _: web_sys::Event| {
            if let Err(message) = app.start_drawing() {
                app.fail(message);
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
        // The map lives as long as the page.
        closure.forget();
        Ok(())
    }

    fn describe(&self, event: &Event) -> Object {
        match event {
            Event::Ready => object([("type", "ready".into())]),
            Event::Loading { done, total } => object([
                ("type", "loading".into()),
                ("done", (*done as u32).into()),
                ("total", (*total as u32).into()),
            ]),
            Event::Sharpening { done, total } => object([
                ("type", "sharpening".into()),
                ("done", (*done as u32).into()),
                ("total", (*total as u32).into()),
            ]),
            Event::Interrupted => object([("type", "interrupted".into())]),
            Event::Complete => object([("type", "complete".into())]),
            Event::Entered(system) => object([
                ("type", "entered".into()),
                (
                    "index",
                    system.map_or(JsValue::UNDEFINED, |index| (index as u32).into()),
                ),
            ]),
            Event::Selected => match self.map.selection() {
                None => object([("type", "deselected".into())]),
                Some(index) => {
                    let planet = &self.map.bodies[index].planet;
                    object([
                        ("type", "selected".into()),
                        ("index", (index as u32).into()),
                        ("name", planet.name.as_str().into()),
                        ("kind", planet.kind.label().into()),
                        ("seed", planet.seed.into()),
                    ])
                }
            },
            Event::Measured(speeds) => {
                let passes: Array = speeds
                    .iter()
                    .map(|speed| {
                        object([
                            ("frame", speed.frame.into()),
                            ("work", speed.work.into()),
                            ("slowest", speed.slowest.into()),
                            ("width", speed.width.into()),
                            ("height", speed.height.into()),
                        ])
                    })
                    .collect();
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

fn now_in(window: &Window) -> f64 {
    window.performance().map_or(0.0, |clock| clock.now())
}

fn object<const N: usize>(fields: [(&str, JsValue); N]) -> Object {
    let object = Object::new();
    for (key, value) in fields {
        // Setting a property on a plain object cannot fail.
        let _ = Reflect::set(&object, &key.into(), &value);
    }
    object
}

/// Lets a worker that runs worker.js generate planets. Call it before sending the worker the
/// compiled map, or its answer is missed.
#[wasm_bindgen(js_name = addWorker)]
pub fn add_worker(worker: Worker) -> Result<(), JsValue> {
    let id = Rc::new(Cell::new(None));
    let react = {
        let (id, worker) = (id.clone(), worker.clone());
        Closure::<dyn Fn(MessageEvent)>::new(move |event: MessageEvent| {
            with_app(|app| match id.get() {
                None => id.set(Some(app.bakery.hire(worker.clone()))),
                Some(id) => {
                    if let Some(progress) = app.bakery.receive(id, event.data().unchecked_ref()) {
                        app.add(progress);
                    }
                }
            });
        })
    };
    let fail = Closure::<dyn Fn(web_sys::Event)>::new(move |event: web_sys::Event| {
        // The page does the work instead, so this is no reason to stop.
        event.prevent_default();
        if let Some(id) = id.get() {
            with_app(|app| app.bakery.dismiss(id));
        }
    });
    worker.add_event_listener_with_callback("message", react.as_ref().unchecked_ref())?;
    worker.add_event_listener_with_callback("error", fail.as_ref().unchecked_ref())?;
    // Workers live as long as the page.
    react.forget();
    fail.forget();
    Ok(())
}

/// Focuses on a planet by its place in the list. Without a number, shows the whole system.
#[wasm_bindgen(js_name = selectPlanet)]
pub fn select_planet(index: Option<usize>) {
    with_app(|app| {
        app.map.select(index);
        app.events.push(Event::Selected);
    });
}

#[wasm_bindgen(js_name = showAtmosphere)]
pub fn show_atmosphere(visible: bool) {
    with_app(|app| app.map.air = visible);
}

#[wasm_bindgen(js_name = showClouds)]
pub fn show_clouds(visible: bool) {
    with_app(|app| app.map.clouds = visible);
}

/// Turns the camera steadily while on.
#[wasm_bindgen]
pub fn spin(on: bool) {
    with_app(|app| app.map.spinning = on);
}

/// Measures speed while the camera turns, and sends a `measured` event at the end.
#[wasm_bindgen]
pub fn measure() {
    with_app(|app| {
        app.map.spinning = true;
        app.bakery.pause(true);
        app.measurement = Some(Measurement::default());
    });
}

#[wasm_bindgen(js_name = stopMeasuring)]
pub fn stop_measuring() {
    with_app(App::stop_measuring);
}

/// Speed since the last call: `fps`, `work` in milliseconds per frame, `width` and `height`.
#[wasm_bindgen]
pub fn stats() -> Object {
    let mut result = Object::new();
    with_app(|app| {
        let recent = std::mem::take(&mut app.recent);
        let frames = f64::from(recent.frames.max(1));
        result = object([
            ("fps", (1000.0 * frames / recent.time.max(1.0)).into()),
            ("work", (recent.work / frames).into()),
            ("width", app.canvas.width().into()),
            ("height", app.canvas.height().into()),
        ]);
    });
    result
}
