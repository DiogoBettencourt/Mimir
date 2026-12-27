//! Draws the map straight to the canvas with WebGL2, in one pass.

use glam::{Mat4, Quat, Vec3, Vec4, camera::rh::proj::opengl::perspective};
use js_sys::Float32Array;
use web_sys::{WebGl2RenderingContext as Gl, WebGlTexture, WebGlUniformLocation};

use super::{
    bake::Part,
    gl::{Program, Shape, compiles_in_parallel, cube_texture},
};
use crate::{
    camera::FIELD_OF_VIEW,
    map::Map,
    scene::{self, Body, Glow, GlowCorner},
    sphere::sphere_indices,
};

/// Squares along each edge of a planet's six faces.
pub const DIVISIONS: u16 = 48;
/// Planets smaller than this many pixels, from middle to edge, are drawn with a quarter of the
/// triangles.
const FAR_AWAY: f32 = 160.0;
const NEAR: f32 = 0.1;
/// Height of the outer edge of the air, as in common.glsl.
const AIR_HEIGHT: f32 = 1.16;

const COMMON: &str = include_str!("../shaders/common.glsl");
const LIGHT: &str = include_str!("../shaders/light.glsl");
const AIR: &str = include_str!("../shaders/air.glsl");

/// Places of `u_planet` in the shaders, four numbers each.
type PlanetUniforms = [Vec4; 6];

struct PlanetProgram {
    program: Program,
    clip: Option<WebGlUniformLocation>,
    planet: Option<WebGlUniformLocation>,
}

struct GlowProgram {
    program: Program,
    clip: Option<WebGlUniformLocation>,
    colour: Option<WebGlUniformLocation>,
    core: Option<WebGlUniformLocation>,
    line: Option<WebGlUniformLocation>,
    pixel: Option<WebGlUniformLocation>,
}

/// What the graphics chip knows about one planet. Parts are missing until they are generated.
#[derive(Default)]
struct PlanetParts {
    orbit: Option<Shape>,
    ground: Option<Shape>,
    colour: Option<WebGlTexture>,
    normal: Option<WebGlTexture>,
    clouds: Option<WebGlTexture>,
}

impl PlanetParts {
    fn delete(self, gl: &Gl) {
        for shape in [self.orbit, self.ground].into_iter().flatten() {
            shape.delete(gl);
        }
        for texture in [self.colour, self.normal, self.clouds] {
            gl.delete_texture(texture.as_ref());
        }
    }

    fn is_complete(&self) -> bool {
        self.ground.is_some() && self.normal.is_some() && self.clouds.is_some()
    }
}

/// Where a planet is this frame.
#[derive(Clone, Copy)]
struct Placed {
    index: usize,
    /// How far in front of the eye.
    depth: f32,
    /// In pixels, from middle to edge.
    size: f32,
    clip: Mat4,
    uniforms: PlanetUniforms,
}

pub struct Renderer {
    gl: Gl,
    /// Whether the browser says when a program is ready.
    parallel: bool,
    ready: bool,
    /// By whether air and clouds are drawn.
    planet_programs: [[PlanetProgram; 2]; 2],
    halo_program: PlanetProgram,
    glow_program: GlowProgram,
    planets: Vec<PlanetParts>,
    /// Triangles of the full and the simpler planet, one after the other.
    planet_indices: Vec<u16>,
    full_count: i32,
    halo: Shape,
    stars: Shape,
    sun: Shape,
    /// Shows who holds a star.
    holder: Shape,
    line: Shape,
    /// Planets to draw this frame, nearest first. Kept, so that no frame needs new memory.
    placed: Vec<Placed>,
}

impl Renderer {
    /// Starts compiling the shaders and uploads everything except the planets.
    pub fn new(gl: Gl) -> Result<Self, String> {
        let parallel = compiles_in_parallel(&gl);
        let planet = |air: bool, clouds: bool| {
            let program = Program::start(
                &gl,
                &[COMMON, include_str!("../shaders/planet.vert")],
                &[
                    if air { "#define SHOW_AIR\n" } else { "" },
                    if clouds { "#define SHOW_CLOUDS\n" } else { "" },
                    COMMON,
                    LIGHT,
                    AIR,
                    include_str!("../shaders/planet.frag"),
                ],
            )?;
            Ok::<_, String>(PlanetProgram::new(program))
        };
        let planet_programs = [
            [planet(false, false)?, planet(false, true)?],
            [planet(true, false)?, planet(true, true)?],
        ];
        let halo_program = PlanetProgram::new(Program::start(
            &gl,
            &[COMMON, include_str!("../shaders/halo.vert")],
            &[COMMON, LIGHT, AIR, include_str!("../shaders/halo.frag")],
        )?);
        let glow_program = GlowProgram {
            program: Program::start(
                &gl,
                &[COMMON, include_str!("../shaders/glow.vert")],
                &[COMMON, LIGHT, include_str!("../shaders/glow.frag")],
            )?,
            clip: None,
            colour: None,
            core: None,
            line: None,
            pixel: None,
        };

        let mut planet_indices = sphere_indices(DIVISIONS, 1);
        let full_count = planet_indices.len() as i32;
        planet_indices.extend(sphere_indices(DIVISIONS, 2));

        let shapes = || {
            Some([
                halo_shape(&gl)?,
                glow_shape(&gl, &scene::stars())?,
                glow_shape(&gl, &scene::disc())?,
                glow_shape(&gl, &scene::ring(1.0, scene::HOLDER_WIDTH, Vec3::Z))?,
                glow_shape(&gl, &scene::line())?,
            ])
        };
        let [halo, stars, sun, holder, line] =
            shapes().ok_or("The graphics chip is out of memory.")?;

        let [r, g, b] = scene::CLEAR_COLOUR;
        gl.clear_color(r, g, b, 1.0);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        gl.cull_face(Gl::BACK);
        // Adds light. The canvas holds sRGB, where plain adding would burn out bright places.
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_COLOR);

        Ok(Self {
            gl,
            parallel,
            ready: false,
            planet_programs,
            halo_program,
            glow_program,
            planets: Vec::new(),
            planet_indices,
            full_count,
            halo,
            stars,
            sun,
            holder,
            line,
            placed: Vec::new(),
        })
    }

    /// Makes room for these planets, instead of those before.
    pub fn visit(&mut self, bodies: &[Body]) {
        let gl = &self.gl;
        for planet in self.planets.drain(..) {
            planet.delete(gl);
        }
        let orbits = bodies.iter().map(|body| PlanetParts {
            orbit: glow_shape(gl, &scene::orbit(body)),
            ..PlanetParts::default()
        });
        self.planets.extend(orbits);
    }

    /// Whether every shader is compiled. Fails when one does not work on this device.
    pub fn is_ready(&mut self) -> Result<bool, String> {
        if self.ready {
            return Ok(true);
        }
        let gl = &self.gl;
        let planets = || self.planet_programs.iter().flatten();
        let programs = || {
            planets()
                .chain([&self.halo_program])
                .map(|planet| &planet.program)
                .chain([&self.glow_program.program])
        };
        if !programs().all(|program| program.is_ready(gl, self.parallel)) {
            return Ok(false);
        }
        for program in programs() {
            program.check(gl)?;
        }

        for planet in self
            .planet_programs
            .iter_mut()
            .flatten()
            .chain([&mut self.halo_program])
        {
            planet.clip = planet.program.uniform(gl, "u_clip");
            planet.planet = planet.program.uniform(gl, "u_planet");
            gl.use_program(Some(&planet.program.program));
            for (unit, name) in ["u_colour_map", "u_normal_map", "u_cloud_map"]
                .into_iter()
                .enumerate()
            {
                gl.uniform1i(planet.program.uniform(gl, name).as_ref(), unit as i32);
            }
        }
        let glow = &mut self.glow_program;
        glow.clip = glow.program.uniform(gl, "u_clip");
        glow.colour = glow.program.uniform(gl, "u_colour");
        glow.core = glow.program.uniform(gl, "u_core");
        glow.line = glow.program.uniform(gl, "u_line");
        glow.pixel = glow.program.uniform(gl, "u_pixel");
        self.ready = true;
        Ok(true)
    }

    /// Takes a finished part of a planet. Finer textures replace coarser ones.
    pub fn add(&mut self, index: usize, part: &Part) {
        let gl = &self.gl;
        let planet = &mut self.planets[index];
        let replace = |old: &mut Option<WebGlTexture>, size, srgb, data| {
            gl.delete_texture(old.as_ref());
            *old = cube_texture(gl, size, srgb, data);
        };
        match part {
            Part::Ground(corners) => {
                planet.ground = Shape::new(gl, corners, &[3], &self.planet_indices);
            }
            Part::Surface {
                size,
                colour,
                normal,
            } => {
                replace(&mut planet.colour, *size, true, colour);
                replace(&mut planet.normal, *size, false, normal);
            }
            Part::Clouds { size, map } => replace(&mut planet.clouds, *size, false, map),
        }
    }

    pub fn draw(&mut self, map: &Map, (width, height): (u32, u32)) {
        let gl = &self.gl;
        let half = (FIELD_OF_VIEW / 2.0).tan();
        let view = map.eye.view();
        let projection = perspective(FIELD_OF_VIEW, map.aspect(), NEAR, scene::FAR);
        let clip = projection * view;

        self.placed.clear();
        let bodies = map.bodies.iter().filter(|_| map.system().is_some());
        for (index, body) in bodies.enumerate() {
            if !self.planets[index].is_complete() {
                continue;
            }
            let centre = view.transform_point3(body.position);
            let reach = body.radius * AIR_HEIGHT;
            if !is_in_view(centre, reach, half, map.aspect()) {
                continue;
            }
            let rotation = body.rotation(map.time);
            let place = Mat4::from_scale_rotation_translation(
                Vec3::splat(body.radius),
                rotation,
                body.position,
            );
            let inside = |point: Vec3| {
                (rotation.inverse() * (point - body.position) / body.radius).extend(0.0)
            };
            self.placed.push(Placed {
                index,
                depth: -centre.z,
                size: body.radius / -centre.z / half * height as f32 / 2.0,
                clip: clip * place,
                uniforms: [
                    inside(map.eye.position),
                    inside(Vec3::ZERO),
                    body.look.glow,
                    body.look.clouds,
                    body.look.air,
                    body.cloud_turns(map.time),
                ],
            });
        }
        self.placed
            .sort_unstable_by(|a, b| a.depth.total_cmp(&b.depth));

        gl.viewport(0, 0, width as i32, height as i32);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);

        // Solid things first, nearest first, so that nothing hidden is worked out.
        gl.disable(Gl::BLEND);
        gl.enable(Gl::CULL_FACE);
        let program = &self.planet_programs[usize::from(map.air)][usize::from(map.clouds)];
        gl.use_program(Some(&program.program.program));
        for placed in &self.placed {
            let parts = &self.planets[placed.index];
            let Some(ground) = &parts.ground else {
                continue;
            };
            for (unit, texture) in (0..).zip([&parts.colour, &parts.normal, &parts.clouds]) {
                gl.active_texture(Gl::TEXTURE0 + unit);
                gl.bind_texture(Gl::TEXTURE_CUBE_MAP, texture.as_ref());
            }
            program.set(gl, placed);
            gl.bind_vertex_array(Some(&ground.vertex_array));
            let (count, start) = if placed.size > FAR_AWAY {
                (self.full_count, 0)
            } else {
                (ground.count - self.full_count, self.full_count * 2)
            };
            gl.draw_elements_with_i32(Gl::TRIANGLES, count, Gl::UNSIGNED_SHORT, start);
        }

        // Everything else is see-through, so it goes from far to near.
        gl.enable(Gl::BLEND);
        gl.disable(Gl::CULL_FACE);
        gl.depth_mask(false);
        self.draw_glow(&self.stars, clip, scene::STARS_COLOUR, 0.0);
        if map.system().is_none() {
            self.draw_galaxy(map, clip, 2.0 * half / height as f32);
            gl.depth_mask(true);
            return;
        }
        let sun_depth = -view.transform_point3(Vec3::ZERO).z;
        if map.air {
            self.draw_halos(|placed| placed.depth >= sun_depth);
        }
        let facing = |centre: Vec3, size: f32, turn: Quat| {
            clip * Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, centre)
        };
        let sun = facing(Vec3::ZERO, scene::SUN_RADIUS, map.eye.rotation);
        self.draw_glow(&self.sun, sun, scene::SUN_COLOUR, scene::SUN_CORE);
        // The program is still in use from drawing the sun.
        let line = map.eye.position.extend(scene::ORBIT_HALF_WIDTH);
        gl.uniform4fv_with_f32_array(self.glow_program.line.as_ref(), line.as_ref());
        let pixel = 2.0 * half / height as f32;
        gl.uniform1f(self.glow_program.pixel.as_ref(), pixel);
        for (index, (parts, body)) in self.planets.iter().zip(&map.bodies).enumerate() {
            // Up close, its own orbit would cut a planet in half.
            if let Some(orbit) = &parts.orbit
                && map.selection() != Some(index)
            {
                self.draw_glow(orbit, clip, body.orbit, 0.0);
            }
        }
        gl.uniform4f(self.glow_program.line.as_ref(), 0.0, 0.0, 0.0, 0.0);
        if map.air {
            self.draw_halos(|placed| placed.depth < sun_depth);
        }
        gl.depth_mask(true);
    }

    /// `pixel` is the size of a pixel one unit away.
    fn draw_galaxy(&self, map: &Map, clip: Mat4, pixel: f32) {
        let eye = map.eye.position;
        let facing = |centre: Vec3, size: f32| {
            let size = Vec3::splat(size);
            clip * Mat4::from_scale_rotation_translation(size, map.eye.rotation, centre)
        };
        let middle = facing(Vec3::ZERO, scene::MIDDLE_HAZE_RADIUS);
        self.draw_glow(&self.sun, middle, scene::MIDDLE_HAZE_COLOUR, 0.0);
        for star in map
            .galaxy
            .stars
            .iter()
            .filter(|star| !star.holders.is_empty())
        {
            let share = scene::HAZE / star.holders.len() as f32;
            for colour in &star.holders {
                let haze = facing(star.position, scene::HAZE_RADIUS);
                self.draw_glow(&self.sun, haze, colour.truncate().extend(share), 0.0);
            }
        }
        for road in &map.galaxy.roads {
            let [from, to] = road.ends;
            let middle = (from + to) / 2.0;
            let to_eye = eye - middle;
            let along = (to - from) / 2.0;
            // Turned towards the eye, and never thinner than the screen can show.
            let width = scene::ROUTE_HALF_WIDTH.max(1.2 * pixel * to_eye.length());
            let across = along.cross(to_eye).normalize_or_zero();
            let place = Mat4::from_cols(
                along.extend(0.0),
                (across * width).extend(0.0),
                to_eye.normalize_or_zero().extend(0.0),
                middle.extend(1.0),
            );
            self.draw_glow(&self.line, clip * place, road.colour, 0.0);
        }
        for star in &map.galaxy.stars {
            let light = facing(star.position, scene::STAR_RADIUS);
            self.draw_glow(&self.sun, light, star.colour, scene::STAR_CORE);
            for (step, colour) in (0..).zip(&star.holders) {
                let size = scene::HOLDER_RADIUS + scene::HOLDER_STEP * step as f32;
                self.draw_glow(&self.holder, facing(star.position, size), *colour, 0.0);
            }
        }
    }

    fn draw_halos(&self, wanted: impl Fn(&Placed) -> bool) {
        let gl = &self.gl;
        gl.use_program(Some(&self.halo_program.program.program));
        gl.bind_vertex_array(Some(&self.halo.vertex_array));
        for placed in self.placed.iter().rev().filter(|placed| wanted(placed)) {
            self.halo_program.set(gl, placed);
            draw(gl, &self.halo);
        }
    }

    fn draw_glow(&self, shape: &Shape, clip: Mat4, colour: Vec4, core: f32) {
        let gl = &self.gl;
        let program = &self.glow_program;
        gl.use_program(Some(&program.program.program));
        gl.uniform_matrix4fv_with_f32_array(program.clip.as_ref(), false, clip.as_ref());
        gl.uniform4fv_with_f32_array(program.colour.as_ref(), colour.as_ref());
        gl.uniform1f(program.core.as_ref(), core);
        gl.bind_vertex_array(Some(&shape.vertex_array));
        draw(gl, shape);
    }
}

impl PlanetProgram {
    fn new(program: Program) -> Self {
        Self {
            program,
            clip: None,
            planet: None,
        }
    }

    fn set(&self, gl: &Gl, placed: &Placed) {
        gl.uniform_matrix4fv_with_f32_array(self.clip.as_ref(), false, placed.clip.as_ref());
        let numbers = placed.uniforms.map(|part| part.to_array());
        gl.uniform4fv_with_f32_array(self.planet.as_ref(), numbers.as_flattened());
    }
}

fn draw(gl: &Gl, shape: &Shape) {
    gl.draw_elements_with_i32(Gl::TRIANGLES, shape.count, Gl::UNSIGNED_SHORT, 0);
}

/// Whether a ball may be on the screen. `centre` is as seen from the eye, which looks along -Z.
fn is_in_view(centre: Vec3, radius: f32, half: f32, aspect: f32) -> bool {
    let depth = -centre.z;
    let beside = |across: f32, half: f32| {
        (across.abs() - depth * half) / (1.0 + half * half).sqrt() < radius
    };
    depth > -radius && beside(centre.x, half * aspect) && beside(centre.y, half)
}

fn glow_shape(gl: &Gl, glow: &Glow) -> Option<Shape> {
    let corners: Vec<f32> = glow
        .corners
        .iter()
        .flat_map(
            |GlowCorner {
                 position: [x, y, z],
                 place: [u, v],
                 brightness,
             }| { [*x, *y, *z, *u, *v, *brightness] },
        )
        .collect();
    let corners = Float32Array::new_from_slice(&corners);
    Shape::new(gl, &corners, &[3, 2, 1], &glow.indices)
}

/// The ring that halo.vert puts around a planet.
fn halo_shape(gl: &Gl) -> Option<Shape> {
    const SIDES: u16 = 64;
    let mut corners = Vec::new();
    let mut indices = Vec::new();
    for side in 0..SIDES {
        let angle = f32::from(side) / f32::from(SIDES) * std::f32::consts::TAU;
        for edge in [0.0, 1.0] {
            corners.extend([angle.cos(), angle.sin(), edge]);
        }
        let [a, b] = [side * 2, (side + 1) % SIDES * 2];
        indices.extend([a, a + 1, b, a + 1, b + 1, b]);
    }
    let corners = Float32Array::new_from_slice(&corners);
    Shape::new(gl, &corners, &[3], &indices)
}
