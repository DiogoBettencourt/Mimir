//! Draws the map straight to the canvas with WebGL2, from far to near.

use glam::{Mat3, Vec2, Vec3};
use web_sys::{WebGl2RenderingContext as Gl, WebGlFramebuffer, WebGlTexture};

use super::paint::{Painter, Painting, Skin, finish_all};
use crate::{
    camera::Camera,
    fleet::{Bombardment, Hit, SHIPS, Ship},
    gl::{Program, Shape, Value, depths, noise, solid as solid_texture},
    hull::{Class, room, ship as hull, solid},
    look::{Ring, light},
    map::Map,
    scene::{SUN, stars},
};

const NOISE: &str = include_str!("../shaders/noise.glsl");
const VIEW: &str = include_str!("../shaders/view.glsl");
const TONE: &str = include_str!("../shaders/tone.glsl");
const BALL: &str = include_str!("../shaders/ball.vert");
/// Phones leave out what is hard to see on them.
const LIGHT: &str = "#define LIGHT 1\n";
const FULL: &str = "#define LIGHT 0\n";

/// Ships that take up fewer CSS pixels than this leave out the finest parts.
const SIMPLE_SHIP: f32 = 70.0;
/// Steps along each orbit.
const CIRCLE: u16 = 240;
/// Pixels for the shadows on one ship, and how far the light may turn before they are drawn again, in
/// radians.
const SHADE: [i32; 2] = [1024, 512];
const SHADE_PHONE: [i32; 2] = [512, 256];
const SHADE_TURN: f32 = 0.003;
/// How many planets keep their fine textures.
const FINE_PLANETS: usize = 2;

/// Something to draw, and how far away it is.
enum Thing<'a> {
    Sun,
    Planet(usize),
    Ship(&'a Ship),
}

/// What the ships of a class look like.
struct Yard {
    class: Class,
    great: Shape,
    small: Shape,
    /// The middle and half the size of the box around it, and where in it the walls are.
    room: [Vec3; 2],
    solid: Option<WebGlTexture>,
}

/// The shadows on the ships: one picture with a part for each of them.
struct Shade {
    frame: WebGlFramebuffer,
    picture: WebGlTexture,
    size: [i32; 2],
    /// Which ship each part shows, and how it lies in the light.
    parts: [Option<(usize, Class, Mat3)>; SHIPS],
}

pub struct Renderer {
    gl: Gl,
    ready: bool,
    painter: Painter,
    sky_program: Program,
    star_program: Program,
    orbit_program: Program,
    sun_program: Program,
    planet_program: Program,
    ship_program: Program,
    glow_program: Program,
    beam_program: Program,
    strike_program: Program,
    stars: Shape,
    circle: Shape,
    shade_program: Program,
    shade: Option<Shade>,
    /// Only the classes that were needed so far.
    yards: Vec<Yard>,
    sky: Option<WebGlTexture>,
    /// Detail finer than the textures of the planets.
    noise: Option<WebGlTexture>,
    phone: bool,
    /// Whether the shaders of the fleets are compiled too.
    fleets_ready: bool,
    /// Coarse textures by the place of their planet, for each planet that is painted.
    skins: Vec<(usize, Option<Skin>)>,
    /// Fine textures of the planets seen last, the newest at the end.
    fine: Vec<(usize, Skin)>,
    painting: Option<Painting>,
}

impl Renderer {
    /// Starts compiling the shaders and uploads the shapes.
    pub fn new(gl: Gl, phone: bool) -> Result<Self, String> {
        let program = |vertex: &[&str], fragment: &[&str]| Program::start(&gl, vertex, fragment);
        let circle: Vec<f32> = (0..=CIRCLE)
            .flat_map(|step| {
                let share = f32::from(step) / f32::from(CIRCLE);
                [share, -1.0, share, 1.0]
            })
            .collect();
        Ok(Self {
            ready: false,
            fleets_ready: false,
            painter: Painter::new(&gl)?,
            sky_program: program(
                &[VIEW, include_str!("../shaders/sky.vert")],
                &[TONE, include_str!("../shaders/sky.frag")],
            )?,
            star_program: program(
                &[VIEW, include_str!("../shaders/star.vert")],
                &[include_str!("../shaders/star.frag")],
            )?,
            orbit_program: program(
                &[VIEW, include_str!("../shaders/orbit.vert")],
                &[include_str!("../shaders/orbit.frag")],
            )?,
            sun_program: program(&[VIEW, BALL], &[TONE, include_str!("../shaders/sun.frag")])?,
            planet_program: program(
                &[VIEW, BALL],
                &[
                    if phone { LIGHT } else { FULL },
                    TONE,
                    include_str!("../shaders/planet.frag"),
                ],
            )?,
            ship_program: program(
                &[VIEW, include_str!("../shaders/ship.vert")],
                &[
                    if phone { LIGHT } else { FULL },
                    NOISE,
                    TONE,
                    include_str!("../shaders/ship.frag"),
                ],
            )?,
            shade_program: program(
                &[include_str!("../shaders/shade.vert")],
                &[include_str!("../shaders/shade.frag")],
            )?,
            glow_program: program(&[VIEW, BALL], &[TONE, include_str!("../shaders/glow.frag")])?,
            beam_program: program(
                &[VIEW, include_str!("../shaders/beam.vert")],
                &[include_str!("../shaders/beam.frag")],
            )?,
            strike_program: program(
                &[VIEW, include_str!("../shaders/strike.vert")],
                &[NOISE, include_str!("../shaders/strike.frag")],
            )?,
            stars: Shape::new(&gl, stars().as_flattened(), &[4, 3])?,
            circle: Shape::new(&gl, &circle, &[2])?,
            shade: None,
            yards: Vec::new(),
            sky: None,
            noise: noise(&gl),
            phone,
            skins: Vec::new(),
            fine: Vec::new(),
            painting: None,
            gl,
        })
    }

    /// Whether the shaders are compiled that a planet needs. Fails when one does not work on this device.
    pub fn is_ready(&mut self) -> Result<bool, String> {
        if self.ready {
            return Ok(true);
        }
        let [height, surface, veil, milky] = self.painter.programs();
        self.ready = finish_all(
            &self.gl,
            &mut [
                height,
                surface,
                veil,
                milky,
                &mut self.sky_program,
                &mut self.star_program,
                &mut self.orbit_program,
                &mut self.sun_program,
                &mut self.planet_program,
            ],
        )?;
        if self.ready {
            self.sky = self.painter.sky(&self.gl, self.phone);
        }
        Ok(self.ready)
    }

    /// Whether ships appeared just now, as they do not hold up the planets. Builds at most one class of
    /// them at a time, so that the map stays fluid.
    pub fn brings_fleets(&mut self, map: &Map) -> Result<bool, String> {
        if !self.fleets_ready {
            self.fleets_ready = finish_all(
                &self.gl,
                &mut [
                    &mut self.ship_program,
                    &mut self.shade_program,
                    &mut self.glow_program,
                    &mut self.beam_program,
                    &mut self.strike_program,
                ],
            )?;
            return Ok(false);
        }
        let missing = |class: &Class| !self.yards.iter().any(|yard| yard.class == *class);
        let Some(class) = map.ships().iter().map(|ship| ship.class).find(missing) else {
            return Ok(false);
        };
        let gl = &self.gl;
        let shape = |corners: &[[f32; 7]]| Shape::new(gl, corners.as_flattened(), &[3, 3, 1]);
        let great = hull(class, true);
        let room = room(&great);
        self.yards.push(Yard {
            class,
            great: shape(&great)?,
            small: shape(&hull(class, false))?,
            room,
            solid: solid_texture(gl, &solid(&great, room)),
        });
        if self.shade.is_none() {
            let size = if self.phone { SHADE_PHONE } else { SHADE };
            self.shade =
                depths(gl, size[0] * 2, size[1] * SHIPS as i32 / 2).map(|(frame, picture)| Shade {
                    frame,
                    picture,
                    size,
                    parts: [None; SHIPS],
                });
        }
        Ok(true)
    }

    /// Draws the shadows on the ships that are close, if they have changed.
    fn cast(&mut self, ships: &[Ship], camera: &Camera) {
        let (gl, Some(shade)) = (&self.gl, &mut self.shade) else {
            return;
        };
        let mut drawing = false;
        for ship in ships.iter().filter(|ship| is_close(ship, camera)) {
            let Some(yard) = self.yards.iter().find(|yard| yard.class == ship.class) else {
                continue;
            };
            let sun = ship.turn.transpose() * sunlight(ship);
            let known = shade.parts[ship.berth].is_some_and(|(planet, class, onto)| {
                let before = onto.row(2).normalize();
                (planet, class) == (ship.planet, ship.class) && before.distance(sun) < SHADE_TURN
            });
            if known {
                continue;
            }
            // The ship lies along the longer side of its part, and fills it.
            let across = (Vec3::X - sun * sun.x).normalize_or(Vec3::Y);
            let [middle, half] = yard.room;
            let axes = [across, sun.cross(across), sun].map(|axis| axis / axis.abs().dot(half));
            let onto = Mat3::from_cols_array_2d(&axes.map(|axis| axis.to_array())).transpose();
            shade.parts[ship.berth] = Some((ship.planet, ship.class, onto));
            if !drawing {
                drawing = true;
                gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&shade.frame));
                gl.disable(Gl::BLEND);
                gl.enable(Gl::DEPTH_TEST);
                gl.enable(Gl::SCISSOR_TEST);
                self.shade_program.choose(gl);
            }
            let [wide, high] = shade.size;
            let (column, row) = (ship.berth as i32 % 2, ship.berth as i32 / 2);
            gl.viewport(column * wide, row * high, wide, high);
            gl.scissor(column * wide, row * high, wide, high);
            gl.clear(Gl::DEPTH_BUFFER_BIT);
            self.shade_program.set(
                gl,
                &[("onto", Value::Turn(onto)), ("heart", Value::Three(middle))],
            );
            yard.great.draw(gl, Gl::TRIANGLES);
        }
        if drawing {
            gl.disable(Gl::SCISSOR_TEST);
            gl.disable(Gl::DEPTH_TEST);
            gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        }
    }

    /// Forgets the planets, for a map with other ones.
    pub fn clear(&mut self) {
        let fine = self.fine.drain(..).map(|(_, skin)| skin);
        let coarse = self.skins.drain(..).filter_map(|(_, skin)| skin);
        for skin in coarse.chain(fine) {
            skin.delete(&self.gl);
        }
        if let Some(painting) = self.painting.take() {
            self.painter.finish(&self.gl, painting).delete(&self.gl);
        }
    }

    /// How many planets have textures.
    pub fn painted(&self) -> usize {
        self.skins.len()
    }

    pub fn is_painted(&self, planet: usize) -> bool {
        self.skins.iter().any(|(painted, _)| *painted == planet)
    }

    /// Paints the next planet that has no textures yet, all at once. The selected one comes first.
    pub fn paint_coarse(&mut self, map: &Map, size: i32) {
        let next = map
            .selection()
            .into_iter()
            .chain(0..map.bodies.len())
            .find(|index| !self.is_painted(*index));
        if let Some(index) = next {
            let body = &map.bodies[index];
            let gl = &self.gl;
            let skin = self.painter.start(gl, index, size).map(|mut painting| {
                while !self.painter.step(gl, &mut painting, body) {}
                self.painter.finish(gl, painting)
            });
            self.skins.push((index, skin));
        }
    }

    /// Does a short step of the fine textures of the selected planet. Returns whether there is
    /// nothing left to do.
    pub fn paint_fine(&mut self, map: &Map, size: i32) -> bool {
        if self.painting.is_none() {
            let wanted = map
                .selection()
                .filter(|index| !self.fine.iter().any(|(fine, _)| fine == index));
            self.painting = wanted.and_then(|index| self.painter.start(&self.gl, index, size));
        }
        let Some(mut painting) = self.painting.take() else {
            return true;
        };
        let body = &map.bodies[painting.planet];
        if !self.painter.step(&self.gl, &mut painting, body) {
            self.painting = Some(painting);
            return false;
        }
        let planet = painting.planet;
        let skin = self.painter.finish(&self.gl, painting);
        self.fine.push((planet, skin));
        while self.fine.len() > FINE_PLANETS {
            let (_, old) = self.fine.remove(0);
            old.delete(&self.gl);
        }
        false
    }

    pub fn draw(&mut self, map: &Map, (width, height): (u32, u32)) {
        let camera = map.camera();
        let ships: Vec<_> = map.ships();
        let built = |ship: &Ship| self.yards.iter().any(|yard| yard.class == ship.class);
        let ships: Vec<_> = ships.into_iter().filter(built).collect();
        self.cast(&ships, &camera);
        let gl = &self.gl;
        let screen = map.screen().size;
        let far = map.farness();
        let shared = [
            ("eye", Value::Three(camera.position)),
            ("right", Value::Three(camera.right)),
            ("up", Value::Three(camera.up)),
            ("ahead", Value::Three(camera.ahead)),
            ("lens", Value::Four(camera.lens)),
            ("screen", Value::Two(Vec2::new(width as f32, height as f32))),
            ("css_pixel", Value::One(width as f32 / screen.x)),
            // The size of a pixel of the canvas, one unit away from the eye.
            ("pixel", Value::One(2.0 / (camera.lens[1] * height as f32))),
            ("star", Value::Three(map.star)),
        ];
        let choose = |program: &Program| {
            program.choose(gl);
            program.set(gl, &shared);
        };
        let square = || gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);

        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, width as i32, height as i32);
        gl.disable(Gl::BLEND);
        gl.disable(Gl::DEPTH_TEST);
        gl.active_texture(Gl::TEXTURE3);
        gl.bind_texture(Gl::TEXTURE_3D, self.noise.as_ref());
        gl.active_texture(Gl::TEXTURE0);
        choose(&self.sky_program);
        self.sky_program.set(gl, &[("milky", Value::Whole(0))]);
        gl.bind_texture(Gl::TEXTURE_CUBE_MAP, self.sky.as_ref());
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        choose(&self.star_program);
        self.stars.draw(gl, Gl::POINTS);
        if far > 0.0 {
            choose(&self.orbit_program);
            for (index, body) in map.bodies.iter().enumerate() {
                let next = if map.next() == Some(index) { 1.0 } else { 0.0 };
                let [middle, here, ahead] = body.orbit.from(body.angle);
                self.orbit_program.set(
                    gl,
                    &[
                        ("middle", Value::Three(middle)),
                        ("one", Value::Three(here)),
                        ("two", Value::Three(ahead)),
                        ("fade", Value::One(far)),
                        ("next", Value::One(next)),
                    ],
                );
                self.circle.draw(gl, Gl::TRIANGLE_STRIP);
            }
        }

        let bombardment = map.bombardment(&ships, &camera);
        let away = |position: Vec3| position.distance(camera.position);
        let mut things = vec![(away(Vec3::ZERO), Thing::Sun)];
        for (index, body) in map.bodies.iter().enumerate() {
            things.push((away(body.position), Thing::Planet(index)));
        }
        things.extend(
            ships
                .iter()
                .map(|ship| (away(ship.position), Thing::Ship(ship))),
        );
        things.sort_by(|a, b| b.0.total_cmp(&a.0));
        // The strikes lie on their planets, and the ships in front of those come after.
        let last_war = things.iter().rposition(
            |(_, thing)| matches!(thing, Thing::Planet(index) if map.is_fought_over(*index)),
        );
        for (index, (away, thing)) in things.iter().enumerate() {
            match thing {
                Thing::Sun => {
                    if camera.depth(Vec3::ZERO) > 0.0 && *away > SUN * 1.05 {
                        let reach = (SUN * 14.0).min(away * 1.4);
                        choose(&self.sun_program);
                        self.sun_program.set(
                            gl,
                            &[
                                ("middle", Value::Three(Vec3::ZERO)),
                                ("size", Value::One(SUN)),
                                ("reach", Value::One(reach)),
                                ("end", Value::One(reach / 1.0_f32.hypot(reach / away))),
                            ],
                        );
                        square();
                    }
                }
                Thing::Planet(index) => {
                    choose(&self.planet_program);
                    if self.set_planet(map, &camera, *index, *away) {
                        square();
                    }
                }
                Thing::Ship(ship) => {
                    if camera.depth(ship.position) > 0.1 {
                        self.draw_ship(map, &camera, ship, &choose);
                    }
                }
            }
            if last_war == Some(index) && !ships.is_empty() {
                self.draw_bombardment(&bombardment, &choose);
            }
        }
    }

    /// Prepares the chosen planet program. Returns whether there is something to see.
    fn set_planet(&self, map: &Map, camera: &Camera, index: usize, away: f32) -> bool {
        let gl = &self.gl;
        let body = &map.bodies[index];
        let look = body.look;
        let size = map.size(index);
        let spot = camera.spot(body.position);
        if away < size * 1.05 || spot.depth < 0.0 {
            return false;
        }
        let ringed = look.ring.is_some();
        let radius = size * spot.scale * if ringed { 2.4 } else { 1.2 };
        let screen = map.screen().size;
        if (spot.place + radius).cmplt(Vec2::ZERO).any()
            || (spot.place - radius).cmpgt(screen).any()
        {
            return false;
        }
        let fine = self.fine.iter().find(|(planet, _)| *planet == index);
        let coarse = || {
            let mut skins = self.skins.iter();
            skins.find(|(planet, _)| *planet == index)?.1.as_ref()
        };
        let Some(skin) = fine.map(|(_, skin)| skin).or_else(coarse) else {
            return false;
        };
        for (unit, texture) in (0..).zip(skin.textures()) {
            gl.active_texture(Gl::TEXTURE0 + unit);
            gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(texture));
        }
        gl.active_texture(Gl::TEXTURE0);

        let edge = size * if ringed { 2.3 } else { 1.1 };
        // From close by, a ball covers more than its radius.
        let reach = edge / (1.0 - (edge / away).powi(2)).max(0.05).sqrt();
        let [spin, drift] = body.turns(map.time);
        let rings = match look.ring {
            None => 0.0,
            Some(Ring::Ice) => 1.0,
            Some(Ring::Iron) => 2.0,
        };
        let war = if map.is_fought_over(index) { 1.0 } else { 0.0 };
        self.planet_program.set(
            gl,
            &[
                ("middle", Value::Three(body.position)),
                ("size", Value::One(size)),
                ("reach", Value::One(reach)),
                ("sun", Value::Three(map.sunlight(index, camera.position))),
                ("air", Value::Three(light(look.air))),
                ("thick", Value::One(look.air_thickness * 0.34)),
                ("tint", Value::Three(light(look.cloud))),
                ("glow", Value::Three(light(look.glow))),
                ("lit", Value::Two(look.lit)),
                ("rings", Value::One(rings)),
                ("far", Value::One(map.farness())),
                ("war", Value::One(war)),
                ("time", Value::One(map.time)),
                ("texels", Value::One(skin.size as f32)),
                ("spin", Value::Turn(spin)),
                ("drift", Value::Turn(drift)),
                ("skin", Value::Whole(0)),
                ("bump", Value::Whole(1)),
                ("veil", Value::Whole(2)),
                ("grit", Value::Whole(3)),
            ],
        );
        true
    }

    fn draw_ship(&self, map: &Map, camera: &Camera, ship: &Ship, choose: &impl Fn(&Program)) {
        let Some(yard) = self.yards.iter().find(|yard| yard.class == ship.class) else {
            return;
        };
        let gl = &self.gl;
        let body = &map.bodies[ship.planet];
        let pixels = ship.length * camera.spot(ship.position).scale;
        // Dark behind the planet.
        let sun = sunlight(ship);
        let from = ship.position - body.position;
        let along = from.dot(sun);
        let clear = (from - sun * along).length() / body.radius;
        let shine = match along {
            behind if behind < 0.0 => ((clear - 0.98) * 14.0).clamp(0.0, 1.0),
            _ => 1.0,
        };
        // What the planet sends back depends on how much of its day the ship can see.
        let out = from.normalize_or(Vec3::Y);
        let day = (0.5 + 0.5 * out.dot(sun)).powf(1.6);
        let ground = light(body.look.air) * 0.5 + light(body.look.paint[4]) * 0.7;

        let (engine, power) = ship.class.engine();
        let stern = ship.position - ship.ahead() * 0.5 * ship.length;
        choose(&self.beam_program);
        self.beam_program.set(
            gl,
            &[
                ("one", Value::Three(stern)),
                (
                    "two",
                    Value::Three(stern - ship.ahead() * 0.42 * ship.length),
                ),
                ("tint", Value::Three(engine)),
                ("power", Value::One(0.4 * power)),
                ("tail", Value::One(1.0)),
                ("wide", Value::One((0.05 * pixels).min(60.0))),
            ],
        );
        gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
        choose(&self.glow_program);
        self.set_glow(stern, ship.length * 0.24, engine, 0.6 * power);
        gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);

        // Its place in the picture of the shadows, if it has one.
        let close = is_close(ship, camera);
        let part = self.shade.as_ref().filter(|_| close).and_then(|shade| {
            let (_, _, onto) = shade.parts[ship.berth]?;
            gl.active_texture(Gl::TEXTURE4);
            gl.bind_texture(Gl::TEXTURE_2D, Some(&shade.picture));
            Some(onto)
        });
        gl.active_texture(Gl::TEXTURE5);
        gl.bind_texture(Gl::TEXTURE_3D, yard.solid.as_ref());
        gl.active_texture(Gl::TEXTURE0);
        let [middle, half] = yard.room;
        let high = 2.0 / SHIPS as f32;
        let tile = [
            (ship.berth % 2) as f32 * 0.5,
            (ship.berth / 2) as f32 * high,
            0.5,
            high,
        ];
        choose(&self.ship_program);
        self.ship_program.set(
            gl,
            &[
                ("middle", Value::Three(ship.position)),
                ("size", Value::One(ship.length)),
                ("turn", Value::Turn(ship.turn)),
                ("sun", Value::Three(sun)),
                ("tint", Value::Three(ship.colour)),
                ("fire", Value::Three(engine)),
                ("bounce", Value::Three(ground * day)),
                ("below", Value::Three(-out)),
                ("shine", Value::One(shine)),
                ("kind", Value::Whole(ship.class as i32)),
                ("heart", Value::Three(middle)),
                ("room", Value::Three(half)),
                ("onto", Value::Turn(part.unwrap_or_default())),
                ("dark", Value::One(if part.is_some() { 1.0 } else { 0.0 })),
                ("tile", Value::Four(tile)),
                ("grit", Value::Whole(3)),
                ("shade", Value::Whole(4)),
                ("solid", Value::Whole(5)),
            ],
        );
        gl.enable(Gl::DEPTH_TEST);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        let shape = if close { &yard.great } else { &yard.small };
        shape.draw(gl, Gl::TRIANGLES);
        gl.disable(Gl::DEPTH_TEST);
    }

    fn set_glow(&self, middle: Vec3, reach: f32, colour: Vec3, power: f32) {
        self.glow_program.set(
            &self.gl,
            &[
                ("middle", Value::Three(middle)),
                ("reach", Value::One(reach)),
                ("tint", Value::Three(colour)),
                ("power", Value::One(power)),
            ],
        );
    }

    fn draw_bombardment(&self, all: &Bombardment, choose: &impl Fn(&Program)) {
        let gl = &self.gl;
        for hit in &all.hits {
            match *hit {
                Hit::Flash {
                    middle,
                    reach,
                    colour,
                    power,
                } => {
                    choose(&self.glow_program);
                    self.set_glow(middle, reach, colour, power);
                }
                Hit::Strike {
                    middle,
                    one,
                    two,
                    age,
                    seed,
                } => {
                    choose(&self.strike_program);
                    self.strike_program.set(
                        gl,
                        &[
                            ("middle", Value::Three(middle)),
                            ("one", Value::Three(one)),
                            ("two", Value::Three(two)),
                            ("age", Value::One(age)),
                            ("seed", Value::One(seed)),
                        ],
                    );
                }
            }
            gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
        }
        if all.shots.is_empty() {
            return;
        }
        choose(&self.beam_program);
        for shot in &all.shots {
            self.beam_program.set(
                gl,
                &[
                    ("one", Value::Three(shot.from)),
                    ("two", Value::Three(shot.to)),
                    ("tint", Value::Three(shot.colour)),
                    ("power", Value::One(shot.power)),
                    ("tail", Value::One(if shot.shell { -1.0 } else { 0.0 })),
                    ("wide", Value::One(shot.width)),
                ],
            );
            gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
        }
    }
}

/// The direction of the star from a ship.
fn sunlight(ship: &Ship) -> Vec3 {
    -ship.position.normalize_or(Vec3::X)
}

/// Whether a ship is large enough on the screen to see its finest parts.
fn is_close(ship: &Ship, camera: &Camera) -> bool {
    camera.depth(ship.position) > 0.1
        && ship.length * camera.spot(ship.position).scale > SIMPLE_SHIP
}
