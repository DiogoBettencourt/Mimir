//! Runs the map in a browser: frames, input, and messages to and from the page.
//!
//! The page calls [`open`] with a place and a campaign's map, and listens for `map3d` events on
//! `window`. There is one canvas for as long as the page lives, because browsers only allow a few.
//! It moves to the place that was opened last, and rests after [`pause`].

mod gl;
mod paint;
mod read;
mod renderer;

use std::cell::RefCell;

use glam::Vec2;
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlCanvasElement, HtmlElement, PointerEvent, WheelEvent, Window};

use crate::{
    camera::Insets,
    map::Map,
    names,
    pace::{FrameGate, Measurement, Refresh, RenderScale, Speed},
    scene::bodies,
};
use renderer::Renderer;

/// Milliseconds between two steps of painting fine textures, so that the map stays fluid.
const PAINT_PAUSE: f64 = 24.0;
/// Pages up to this wide, in CSS pixels, are on a phone.
const PHONE: f64 = 760.0;

/// Something that happened on the map.
enum Event {
    /// Another planet has its first textures.
    Loading {
        done: usize,
        total: usize,
    },
    /// The first picture is on the screen.
    Ready,
    /// The selected planet has its fine textures.
    Complete,
    /// The player selected a planet, or none.
    Selected,
    /// The mouse is on another planet, or on none.
    Pointed,
    Measured(Vec<Speed>),
    /// The graphics chip was taken away during a measurement.
    Interrupted,
    Failed(String),
}

struct App {
    window: Window,
    canvas: HtmlCanvasElement,
    map: Map,
    insets: Insets,
    names: Names,
    /// The planet under the mouse, and the one that the page points at.
    hovered: Option<usize>,
    pointed: Option<usize>,
    running: bool,
    /// Whether drawing does not work on this device.
    broken: bool,
    /// Whether the browser will call for the next frame.
    waiting: bool,
    /// Missing while the browser has taken the graphics chip away.
    renderer: Option<Renderer>,
    /// Whether the first picture is on the screen.
    drawn: bool,
    /// Whether the selected planet has its fine textures, and when the last step was painted.
    fine: bool,
    painted: f64,
    gate: FrameGate,
    refresh: Refresh,
    scale: RenderScale,
    measurement: Option<Measurement>,
    /// Frames and milliseconds since the page last asked for them.
    recent: Recent,
    /// Sent once the app is no longer in use, because the page may call back at once.
    events: Vec<Event>,
}

/// The names of the planets. The page makes them, and the map moves them.
#[derive(Default)]
struct Names {
    list: Vec<HtmlElement>,
    /// Empty until they are measured.
    sizes: Vec<Vec2>,
    /// Where they are now.
    places: Vec<Option<Vec2>>,
    /// On which side of their planets they were last.
    sides: Vec<Option<usize>>,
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

/// Shows one system of a campaign's map, given as the JSON of `CampaignMap`. It fills `place`. A
/// `calm` map jumps instead of flying, and nothing moves by itself.
#[wasm_bindgen]
pub fn open(place: &Element, map: &str, system: usize, calm: bool) -> Result<(), JsValue> {
    let bodies = bodies(read::campaign_map(map)?, system);
    let window = web_sys::window().ok_or("no window")?;
    let mut known = APP.take();
    if let Some(app) = &mut known {
        let opened = app.reopen(place, |size| Map::new(bodies, size, calm));
        APP.set(known);
        return opened;
    }

    let document = window.document().ok_or("no document")?;
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
    place.append_child(&canvas)?;
    let mut app = App {
        map: Map::new(bodies, size_of(&canvas), calm),
        insets: Insets::default(),
        names: Names::default(),
        hovered: None,
        pointed: None,
        running: false,
        broken: false,
        waiting: false,
        renderer: None,
        drawn: false,
        fine: false,
        painted: 0.0,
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

/// Stops drawing until the next [`resume`] or [`open`].
#[wasm_bindgen]
pub fn pause() {
    with_app(|app| {
        app.running = false;
        app.names = Names::default();
    });
}

/// Draws the map again as it was. It needs its names again.
#[wasm_bindgen]
pub fn resume() -> Result<(), JsValue> {
    let mut result = Ok(());
    with_app(|app| {
        app.map.touch();
        result = app.resume();
    });
    result
}

/// Sets the element whose children are the names of the planets, in the order of the map. Call it
/// again when the names change their size, for example because a font has loaded.
#[wasm_bindgen(js_name = setNames)]
pub fn set_names(names: &Element) {
    with_app(|app| {
        let children = names.children();
        let list = (0..children.length()).filter_map(|index| children.item(index));
        let list: Vec<_> = list.map(JsCast::unchecked_into).collect();
        let mut sides = std::mem::take(&mut app.names.sides);
        if sides.len() != list.len() {
            sides.clear();
        }
        app.names = Names {
            list,
            sides,
            ..Names::default()
        };
        app.map.touch();
    });
}

/// Tells how much of each edge of the map something else covers, in CSS pixels.
#[wasm_bindgen(js_name = setInsets)]
pub fn set_insets(top: f32, right: f32, bottom: f32, left: f32) {
    with_app(|app| {
        app.insets = Insets {
            top,
            right,
            bottom,
            left,
        };
    });
}

/// Sets the planets that are fought over, as a list of `{ planet, colours }`: the place of the
/// planet in the list, and the colours of both sides. The next game is on the first of them.
#[wasm_bindgen(js_name = setWars)]
pub fn set_wars(wars: &Array) -> Result<(), JsValue> {
    let wars = read::wars(wars)?;
    with_app(|app| app.map.set_wars(wars));
    Ok(())
}

/// Flies to a planet by its place in the list. Without a number, shows the whole system.
#[wasm_bindgen(js_name = selectPlanet)]
pub fn select_planet(index: Option<usize>) {
    with_app(|app| {
        app.select(|map| map.select(index));
    });
}

/// Gives the name of a planet room before all others, for example because it is the only one that
/// shows. Without a number, that is the planet of the next game.
#[wasm_bindgen(js_name = pointAt)]
pub fn point_at(index: Option<usize>) {
    with_app(|app| {
        app.pointed = index;
        app.map.touch();
    });
}

/// Runs something on the app, and tells the page what came of it.
fn with_app(change: impl FnOnce(&mut App)) {
    let messages = APP.with_borrow_mut(|app| {
        let app = app.as_mut()?;
        change(app);
        let events = std::mem::take(&mut app.events);
        let describe = |event| app.describe(event);
        Some(events.iter().map(describe).collect::<Vec<_>>())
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
    fn reopen(&mut self, place: &Element, create: impl FnOnce(Vec2) -> Map) -> Result<(), JsValue> {
        if self.broken {
            return Err("The map stopped working earlier.".into());
        }
        place.append_child(&self.canvas)?;
        self.map = create(size_of(&self.canvas));
        self.insets = Insets::default();
        self.names = Names::default();
        (self.hovered, self.pointed) = (None, None);
        self.drawn = false;
        self.fine = false;
        if let Some(renderer) = &mut self.renderer {
            renderer.clear();
        }
        self.resume()
    }

    fn start_drawing(&mut self) -> Result<(), String> {
        let gl = gl::context(&self.canvas)?;
        self.renderer = Some(Renderer::new(gl)?);
        self.drawn = false;
        self.fine = false;
        Ok(())
    }

    fn resume(&mut self) -> Result<(), JsValue> {
        self.running = true;
        if !self.waiting {
            self.waiting = true;
            request_frame(&self.window)?;
        }
        Ok(())
    }

    /// Returns whether something else is selected now.
    fn select(&mut self, change: impl FnOnce(&mut Map) -> bool) -> bool {
        let changed = change(&mut self.map);
        if changed {
            self.fine = false;
        }
        changed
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
        let changed = self.map.advance((gap / 1000.0).min(0.1) as f32);
        let phone = self.is_phone();
        let Some(renderer) = &mut self.renderer else {
            return Ok(());
        };
        if !renderer.is_ready()? {
            return Ok(());
        }
        let total = self.map.bodies.len();
        if !self.drawn && total > 0 {
            let done = renderer.paint_coarse(&self.map, if phone { 128 } else { 256 });
            self.events.push(Event::Loading { done, total });
            if done < total {
                return Ok(());
            }
        }
        if self.drawn && !self.fine && now - self.painted >= PAINT_PAUSE {
            self.painted = now;
            self.fine = renderer.paint_fine(&self.map, if phone { 512 } else { 1024 });
            if self.fine {
                self.map.touch();
                if self.map.selection().is_some() {
                    self.events.push(Event::Complete);
                }
            }
        }
        if self.drawn && !(changed && self.is_visible()) {
            return Ok(());
        }
        if let Some(renderer) = &self.renderer {
            renderer.draw(&self.map, size);
        }
        self.place_names();
        if !self.drawn {
            self.drawn = true;
            self.events.push(Event::Ready);
            return Ok(());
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
        } else if self.fine && !self.map.calm {
            self.scale.frame(gap);
        }
        Ok(())
    }

    /// Phones have less memory, and get smaller textures.
    fn is_phone(&self) -> bool {
        let width = self
            .window
            .inner_width()
            .ok()
            .and_then(|width| width.as_f64());
        let touch = self.window.match_media("(pointer: coarse)").ok().flatten();
        width.is_some_and(|width| width <= PHONE) || touch.is_some_and(|query| query.matches())
    }

    /// Whether the map is on the part of the page that can be seen.
    fn is_visible(&self) -> bool {
        let area = self.canvas.get_bounding_client_rect();
        let height = self
            .window
            .inner_height()
            .ok()
            .and_then(|height| height.as_f64());
        area.bottom() > 0.0 && height.is_none_or(|height| area.top() < height)
    }

    /// Moves the names to their planets.
    fn place_names(&mut self) {
        let Names {
            list,
            sizes,
            places,
            sides,
        } = &mut self.names;
        if sizes.is_empty() {
            let size = |name: &HtmlElement| {
                Vec2::new(name.offset_width() as f32, name.offset_height() as f32)
            };
            *sizes = list.iter().map(size).collect();
            places.clear();
        }
        let new = match self.map.selection() {
            // Close to a planet, its name is on the page already.
            Some(index) => {
                let mut places = vec![None; list.len()];
                if let (true, Some(place), Some(size)) = (
                    self.map.is_flying(),
                    places.get_mut(index),
                    sizes.get(index),
                ) {
                    let (camera, body) = (self.map.camera(), &self.map.bodies[index]);
                    *place = names::below(body, *size, &camera, self.map.screen());
                }
                places
            }
            None => names::place(
                &self.map.bodies,
                sizes,
                self.pointed.or(self.map.next()),
                sides,
                &self.map.camera(),
                self.map.screen(),
            ),
        };
        for (index, (name, place)) in list.iter().zip(&new).enumerate() {
            let same = places.get(index).is_some_and(|old| match (old, place) {
                (Some(old), Some(new)) => old.abs_diff_eq(*new, 0.05),
                (old, new) => old == new,
            });
            if same {
                continue;
            }
            let style = name.style();
            // These only fail for styles that cannot be changed.
            let _ = match place {
                None => style.set_property("visibility", "hidden"),
                Some(Vec2 { x, y }) => style
                    .set_property("transform", &format!("translate({x:.1}px, {y:.1}px)"))
                    .and_then(|()| style.set_property("visibility", "visible")),
            };
        }
        *places = new;
    }

    /// Gives the canvas the right number of pixels.
    fn fit(&mut self) -> (u32, u32) {
        let screen = size_of(&self.canvas);
        if screen != self.map.screen().size {
            // Other sizes can come with other fonts.
            self.names.sizes.clear();
        }
        self.map.resize(screen, self.insets);
        self.scale
            .set_device_ratio(self.window.device_pixel_ratio() as f32);
        let measured = self.measurement.as_ref().map_or(1.0, Measurement::scale);
        let pixels = (screen * self.scale.ratio() * measured).round();
        let size = (pixels.x as u32, pixels.y as u32);
        // Setting a size clears the canvas, even when it is the same.
        if (self.canvas.width(), self.canvas.height()) != size {
            self.canvas.set_width(size.0);
            self.canvas.set_height(size.1);
            self.map.touch();
        }
        size
    }

    fn hover(&mut self, planet: Option<usize>) {
        if planet != self.hovered {
            self.hovered = planet;
            self.events.push(Event::Pointed);
        }
    }

    fn stop_measuring(&mut self) {
        self.measurement = None;
        self.map.spinning = false;
    }

    fn clock(&self) -> f64 {
        self.window.performance().map_or(0.0, |clock| clock.now())
    }

    fn listen(&self) -> Result<(), JsValue> {
        let place =
            |event: &PointerEvent| Vec2::new(event.offset_x() as f32, event.offset_y() as f32);
        let id = |event: &PointerEvent| event.pointer_id() as u64;

        self.on("pointerdown", move |app, event: PointerEvent| {
            if event.button() == 0 {
                // Without this, a finger that slides onto a button would get lost.
                let _ = app.canvas.set_pointer_capture(event.pointer_id());
                app.map.press(id(&event), place(&event));
            }
        })?;
        self.on("pointermove", move |app, event: PointerEvent| {
            app.map.move_to(id(&event), place(&event));
            if event.pointer_type() == "mouse" && event.buttons() == 0 {
                let over = app.map.pick(place(&event));
                app.hover(over.filter(|_| app.map.selection().is_none()));
                let cursor = match over.is_some() && over != app.map.selection() {
                    true => "pointer",
                    false => "grab",
                };
                let _ = app.canvas.style().set_property("cursor", cursor);
            }
        })?;
        self.on("pointerup", move |app, event: PointerEvent| {
            if app.select(|map| map.release(id(&event))) {
                app.events.push(Event::Selected);
            }
        })?;
        self.on("pointerleave", |app, _: PointerEvent| app.hover(None))?;
        self.on("pointercancel", move |app, event: PointerEvent| {
            app.map.cancel(id(&event));
        })?;
        self.on("wheel", |app, event: WheelEvent| {
            event.prevent_default();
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
        // The map lives as long as the page.
        closure.forget();
        Ok(())
    }

    fn describe(&self, event: &Event) -> Object {
        match event {
            Event::Loading { done, total } => object([
                ("type", "loading".into()),
                ("done", (*done as u32).into()),
                ("total", (*total as u32).into()),
            ]),
            Event::Ready => object([("type", "ready".into())]),
            Event::Complete => object([("type", "complete".into())]),
            Event::Interrupted => object([("type", "interrupted".into())]),
            Event::Selected => match self.map.selection() {
                None => object([("type", "deselected".into())]),
                Some(index) => object([
                    ("type", "selected".into()),
                    ("index", (index as u32).into()),
                ]),
            },
            Event::Pointed => object([
                ("type", "pointed".into()),
                ("index", self.hovered.map(|index| index as u32).into()),
            ]),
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
        app.map.spinning = true;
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
        let frames = f64::from(recent.frames);
        result = object([
            ("fps", (1000.0 * frames / recent.time.max(1.0)).into()),
            ("work", (recent.work / frames.max(1.0)).into()),
            ("width", app.canvas.width().into()),
            ("height", app.canvas.height().into()),
        ]);
    });
    result
}
