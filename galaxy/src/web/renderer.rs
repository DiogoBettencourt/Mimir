//! Draws the galaxy: a haze, and then all stars with a single call.

use glam::{DVec3, Vec2, Vec3};
use js_sys::{Float32Array, Uint8Array, Uint32Array};
use map3d::gl::{Program, Value, compiles_in_parallel};
use web_sys::{
    WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlTexture,
    WebGlVertexArrayObject,
};

use crate::{
    camera::{Camera, LENS},
    exact::mix,
    kind::palette,
    orrery::Orrery,
    pool::{BLOCK, Pool, ROW},
    shape::{MAP, Shape},
    sight::{Batch, Sight},
};

use super::film::{APPROACH, Battle, Film};

const FULL: &str = "The graphics chip is out of memory.";
/// Numbers in a batch.
const PARTS: i32 = (size_of::<Batch>() / 4) as i32;
/// Rows of stars without a change that are sent along, because each call costs more than they do.
const GAP: usize = 6;
/// Points along each side of the noise that breaks up the haze.
const NOISE: usize = 256;

pub struct Renderer {
    gl: Gl,
    parallel: bool,
    haze: Program,
    copy: Program,
    star: Program,
    /// What the replay adds, once it has been opened.
    film: Option<Stage>,
    ready: bool,
    map: WebGlTexture,
    noise: WebGlTexture,
    zones: WebGlTexture,
    /// Whether there is anything on that.
    zoned: bool,
    palette: WebGlTexture,
    stars: WebGlTexture,
    batches: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
    empty: WebGlVertexArrayObject,
    picture: WebGlFramebuffer,
    pixels: Option<(WebGlTexture, (i32, i32))>,
    /// The highest value on the map.
    most: f32,
    /// What the haze was last painted for.
    painted: Option<(DVec3, Vec3, Vec3, (i32, i32))>,
}

fn texture(gl: &Gl, filter: u32, wrap: u32) -> Option<WebGlTexture> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    for (name, value) in [
        (Gl::TEXTURE_MIN_FILTER, filter),
        (Gl::TEXTURE_MAG_FILTER, filter),
        (Gl::TEXTURE_WRAP_S, wrap),
        (Gl::TEXTURE_WRAP_T, wrap),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
    }
    Some(texture)
}

/// Fills a texture with bytes, of which each point has as many as its format says.
fn fill(gl: &Gl, (inside, format): (u32, u32), (width, height): (usize, usize), bytes: &[u8]) {
    gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
    let bytes = Uint8Array::new_from_slice(bytes);
    // It only fails when the array has the wrong type.
    let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        inside as i32,
        width as i32,
        height as i32,
        0,
        format,
        Gl::UNSIGNED_BYTE,
        Some(&bytes),
    );
}

/// Soft noise that repeats without an edge, coarse in red and fine in green.
fn noise() -> Vec<u8> {
    let layer = |x: usize, z: usize, cells: usize, seed: u64| {
        let place = |one: usize| one as f32 * cells as f32 / NOISE as f32;
        let (x, z) = (place(x), place(z));
        let soft = |share: f32| share * share * (3.0 - 2.0 * share);
        let (across, along) = (soft(x.fract()), soft(z.fract()));
        let corner = |right: usize, down: usize| {
            let (x, z) = ((x as usize + right) % cells, (z as usize + down) % cells);
            (mix((x + z * cells) as u64 + (seed << 32)) >> 56) as f32
        };
        let above = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * across;
        let below = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * across;
        above + (below - above) * along
    };
    let point = |x: usize, z: usize, first: usize, seed: u64| {
        let layers = [(1, 0.46), (2, 0.27), (4, 0.16), (8, 0.11)];
        let sum = layers.iter().zip(seed..);
        sum.map(|((finer, weight), seed)| layer(x, z, first * finer, seed) * weight)
            .sum::<f32>() as u8
    };
    (0..NOISE * NOISE)
        .flat_map(|index| {
            let (x, z) = (index % NOISE, index / NOISE);
            [point(x, z, 6, 1), point(x, z, 11, 9)]
        })
        .collect()
}

impl Renderer {
    pub fn new(gl: Gl, shape: &Shape, pool: &mut Pool) -> Result<Self, String> {
        // Asking for it switches it on.
        let parallel = compiles_in_parallel(&gl);
        let whole = include_str!("../shaders/fill.vert");
        let haze = Program::start(&gl, &[whole], &[include_str!("../shaders/haze.frag")])?;
        let copy = Program::start(&gl, &[whole], &[include_str!("../shaders/copy.frag")])?;
        let star = Program::start(
            &gl,
            &[include_str!("../shaders/star.vert")],
            &[include_str!("../shaders/star.frag")],
        )?;

        let map = texture(&gl, Gl::LINEAR, Gl::CLAMP_TO_EDGE).ok_or(FULL)?;
        let most = shape.disc.iter().copied().fold(0.0, f32::max);
        // Square roots keep more of the faint parts.
        let bytes = shape
            .disc
            .iter()
            .map(|one| ((one / most).sqrt() * 255.0) as u8);
        let bytes: Vec<u8> = bytes.collect();
        fill(&gl, (Gl::R8, Gl::RED), (MAP, MAP), &bytes);
        let noise_texture = texture(&gl, Gl::LINEAR, Gl::REPEAT).ok_or(FULL)?;
        fill(&gl, (Gl::RG8, Gl::RG), (NOISE, NOISE), &noise());
        let zones = texture(&gl, Gl::LINEAR, Gl::CLAMP_TO_EDGE).ok_or(FULL)?;
        fill(&gl, (Gl::RGBA8, Gl::RGBA), (1, 1), &[0; 4]);
        let palette_texture = texture(&gl, Gl::NEAREST, Gl::CLAMP_TO_EDGE).ok_or(FULL)?;
        fill(&gl, (Gl::RGBA8, Gl::RGBA), (256, 14), &palette());
        let stars = texture(&gl, Gl::NEAREST, Gl::CLAMP_TO_EDGE).ok_or(FULL)?;
        let (width, height) = ((ROW * BLOCK) as i32, pool.rows() as i32);
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RG32UI, width, height);
        pool.resend();

        let batches = gl.create_vertex_array().ok_or(FULL)?;
        let buffer = gl.create_buffer().ok_or(FULL)?;
        gl.bind_vertex_array(Some(&batches));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
        for (index, size, offset) in [(0, 4, 0), (1, 2, 16)] {
            gl.enable_vertex_attrib_array(index);
            gl.vertex_attrib_pointer_with_i32(index, size, Gl::FLOAT, false, PARTS * 4, offset);
            gl.vertex_attrib_divisor(index, 1);
        }
        gl.bind_vertex_array(None);
        Ok(Self {
            parallel,
            haze,
            copy,
            star,
            film: None,
            ready: false,
            map,
            noise: noise_texture,
            zones,
            zoned: false,
            palette: palette_texture,
            stars,
            batches,
            buffer,
            empty: gl.create_vertex_array().ok_or(FULL)?,
            picture: gl.create_framebuffer().ok_or(FULL)?,
            pixels: None,
            most,
            painted: None,
            gl,
        })
    }

    /// Whether the browser has compiled everything.
    pub fn is_ready(&mut self) -> Result<bool, String> {
        if !self.ready {
            let programs = [&mut self.haze, &mut self.copy, &mut self.star];
            if !programs
                .iter()
                .all(|one| one.is_ready(&self.gl, self.parallel))
            {
                return Ok(false);
            }
            for program in programs {
                program.finish(&self.gl)?;
            }
            self.ready = true;
        }
        Ok(true)
    }

    /// Shows the zones of a setting, as a picture from above. An empty one shows none.
    pub fn show_zones(&mut self, side: usize, picture: &[u8]) {
        self.zoned = !picture.is_empty();
        self.painted = None;
        if self.zoned {
            self.gl.active_texture(Gl::TEXTURE0);
            self.gl.bind_texture(Gl::TEXTURE_2D, Some(&self.zones));
            fill(&self.gl, (Gl::RGBA8, Gl::RGBA), (side, side), picture);
        }
    }

    /// Sends the stars that are new. Rows that are close together go in one call, with the few
    /// between them.
    pub fn send(&self, pool: &mut Pool) {
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.stars));
        let mut row = 0;
        while row < pool.rows() {
            if !pool.changed[row] {
                row += 1;
                continue;
            }
            let mut rows = 1;
            for (step, changed) in pool.changed[row..].iter().enumerate() {
                if step >= rows + GAP {
                    break;
                }
                if *changed {
                    rows = step + 1;
                }
            }
            let stars = &pool.stars[row * ROW * BLOCK..(row + rows) * ROW * BLOCK];
            // The browser reads straight from the memory of this program. Nothing else runs until
            // the call is over, so the memory cannot move.
            #[expect(unsafe_code)]
            let view = unsafe { Uint32Array::view(stars.as_flattened()) };
            let _ = gl
                .tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_array_buffer_view(
                    Gl::TEXTURE_2D,
                    0,
                    0,
                    row as i32,
                    (ROW * BLOCK) as i32,
                    rows as i32,
                    Gl::RG_INTEGER,
                    Gl::UNSIGNED_INT,
                    Some(&view),
                );
            pool.changed[row..row + rows].fill(false);
            row += rows;
        }
    }

    /// `ratio` is how many pixels a CSS pixel has.
    pub fn draw(
        &mut self,
        camera: &Camera,
        sight: &Sight,
        (width, height): (u32, u32),
        ratio: f32,
        steps: f32,
        film: Option<&Film>,
    ) -> Result<(), String> {
        let (batches, reach) = (&sight.batches[..], sight.reach);
        let size = camera.screen.size;
        let shift = (camera.screen.middle() / size - 0.5) * 2.0;
        let lens = [LENS * size.y / size.x, LENS, shift.x, -shift.y];
        let view = [
            ("lens", Value::Four(lens)),
            ("ahead", Value::Three(camera.ahead)),
            ("side", Value::Three(camera.right)),
            ("above", Value::Three(camera.up)),
        ];
        // In the replay, the galaxy is the dark stage for the colours.
        let shock = film.map(Film::shock);
        let dim = film.map_or(1.0, |film| film.dim(camera.eye));
        let flash = film.zip(shock).and_then(|(film, shock)| {
            let colour = film.battle.as_ref()?.colours[0];
            Some(colour.lerp(Vec3::ONE, 0.6) * shock.flash)
        });
        let small = (width.div_ceil(3) as i32, height.div_ceil(3) as i32);
        self.paint_haze(camera, &view, small, steps)?;

        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, width as i32, height as i32);
        gl.disable(Gl::BLEND);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, self.pixels.as_ref().map(|(one, _)| one));
        self.copy.choose(gl);
        self.copy.set(gl, &view);
        self.copy
            .set(gl, &[("haze", Value::Whole(0)), ("dim", Value::One(dim))]);
        let flash = flash.unwrap_or_default();
        self.copy.set(gl, &[("flash", Value::Three(flash))]);
        gl.bind_vertex_array(Some(&self.empty));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        gl.enable(Gl::BLEND);
        // Where many stars are close together, they get closer to white, but never burn out.
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_COLOR);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.stars));
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.palette));
        self.star.choose(gl);
        // From outside, the same number of stars shares a small part of the screen.
        let height = (camera.eye.y.abs() / 40_000.0).min(1.0) as f32;
        let gain = (1.0 - 0.5 * height.sqrt()) * dim.sqrt();
        self.star.set(gl, &view);
        self.star.set(
            gl,
            &[
                ("stars", Value::Whole(0)),
                ("palette", Value::Whole(1)),
                ("reach", Value::One(reach)),
                ("ratio", Value::One(ratio)),
                ("gain", Value::One(gain)),
                ("largest", Value::One(64.0 * ratio)),
            ],
        );
        gl.bind_vertex_array(Some(&self.batches));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        let pass = view;
        // Six numbers without gaps between them, so a list of batches is a list of numbers.
        #[expect(unsafe_code)]
        let view = unsafe {
            Float32Array::view_mut_raw(batches.as_ptr() as *mut f32, size_of_val(batches) / 4)
        };
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &view, Gl::STREAM_DRAW);
        gl.draw_arrays_instanced(Gl::POINTS, 0, BLOCK as i32, batches.len() as i32);
        if let Some(film) = film {
            // Nothing of it is needed before.
            if self.film.is_none() {
                self.film = Some(Stage::new(gl)?);
            }
            if let Some(stage) = &mut self.film
                && stage.is_ready(gl, self.parallel)?
            {
                gl.bind_vertex_array(Some(&self.empty));
                gl.active_texture(Gl::TEXTURE0);
                gl.bind_texture(Gl::TEXTURE_2D, Some(&self.noise));
                if let Some(system) = film.near(camera.eye) {
                    stage.worlds(gl, camera, &pass, film, system, ratio);
                }
                gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_COLOR);
                stage.battles(gl, camera, &pass, film);
            }
        }
        gl.bind_vertex_array(None);
        Ok(())
    }

    /// Paints the haze again if it looks different now. Between neighbouring stars it does not.
    fn paint_haze(
        &mut self,
        camera: &Camera,
        view: &[(&str, Value)],
        size: (i32, i32),
        steps: f32,
    ) -> Result<(), String> {
        if let Some((eye, ahead, up, before)) = &self.painted {
            let height = camera.eye.y.abs() + 40.0;
            let still = eye.distance(camera.eye) < height * 0.004;
            let same = ahead.abs_diff_eq(camera.ahead, 1e-5) && up.abs_diff_eq(camera.up, 1e-5);
            if still && same && *before == size {
                return Ok(());
            }
        }
        self.painted = Some((camera.eye, camera.ahead, camera.up, size));
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.picture));
        if self
            .pixels
            .as_ref()
            .is_none_or(|(_, before)| *before != size)
        {
            if let Some((old, _)) = self.pixels.take() {
                gl.delete_texture(Some(&old));
            }
            let pixels = texture(gl, Gl::LINEAR, Gl::CLAMP_TO_EDGE).ok_or(FULL)?;
            gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RGBA8, size.0, size.1);
            gl.framebuffer_texture_2d(
                Gl::FRAMEBUFFER,
                Gl::COLOR_ATTACHMENT0,
                Gl::TEXTURE_2D,
                Some(&pixels),
                0,
            );
            self.pixels = Some((pixels, size));
        }
        gl.viewport(0, 0, size.0, size.1);
        gl.disable(Gl::BLEND);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.map));
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.noise));
        gl.active_texture(Gl::TEXTURE2);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.zones));
        // Among the stars, there is nothing to see of them.
        let height = (camera.eye.y.abs() / 1000.0) as f32;
        let zoned = if self.zoned {
            ((height - 2.0) / 9.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.haze.choose(gl);
        self.haze.set(gl, view);
        self.haze.set(
            gl,
            &[
                ("map", Value::Whole(0)),
                ("noise", Value::Whole(1)),
                ("zones", Value::Whole(2)),
                ("zoned", Value::One(zoned)),
                ("eye", Value::Three((camera.eye / 1000.0).as_vec3())),
                ("steps", Value::One(steps)),
                ("most", Value::One(self.most)),
            ],
        );
        gl.bind_vertex_array(Some(&self.empty));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        Ok(())
    }

    /// The widest and highest picture this device can draw.
    pub fn limit(&self) -> Vec2 {
        let limit = self.gl.get_parameter(Gl::MAX_RENDERBUFFER_SIZE);
        let limit = limit.ok().and_then(|limit| limit.as_f64());
        Vec2::splat(limit.unwrap_or(4096.0) as f32)
    }
}

/// The ground of each kind of planet, low and high, and what glows there in the dark, in the order of
/// `PlanetKind::ALL`. The last number is how much of that there is.
const GROUNDS: [([Vec3; 3], f32); 5] = [
    // Hive worlds: grey and brown, and full of lights.
    (
        [
            Vec3::new(0.16, 0.15, 0.17),
            Vec3::new(0.62, 0.55, 0.47),
            Vec3::new(1.0, 0.72, 0.36),
        ],
        1.3,
    ),
    // Death worlds: jungle over dark water.
    (
        [
            Vec3::new(0.05, 0.16, 0.2),
            Vec3::new(0.3, 0.46, 0.17),
            Vec3::new(0.6, 1.0, 0.3),
        ],
        0.25,
    ),
    // Ice.
    (
        [
            Vec3::new(0.28, 0.45, 0.62),
            Vec3::new(0.76, 0.86, 0.95),
            Vec3::new(0.5, 0.8, 1.0),
        ],
        0.15,
    ),
    // Deserts.
    (
        [
            Vec3::new(0.45, 0.24, 0.12),
            Vec3::new(0.93, 0.72, 0.43),
            Vec3::new(1.0, 0.6, 0.25),
        ],
        0.2,
    ),
    // Forge worlds: rust, and rivers of fire.
    (
        [
            Vec3::new(0.12, 0.08, 0.08),
            Vec3::new(0.52, 0.27, 0.17),
            Vec3::new(1.0, 0.36, 0.08),
        ],
        1.6,
    ),
];

/// The programs of the replay.
struct Stage {
    world: Program,
    orbit: Program,
    strike: Program,
    trail: Program,
    ready: bool,
}

impl Stage {
    fn new(gl: &Gl) -> Result<Self, String> {
        let program = |points, colours| {
            Program::start(
                gl,
                &[include_str!("../shaders/view.glsl"), points],
                &[colours],
            )
        };
        Ok(Self {
            world: program(
                include_str!("../shaders/world.vert"),
                include_str!("../shaders/world.frag"),
            )?,
            orbit: program(
                include_str!("../shaders/orbit.vert"),
                include_str!("../shaders/orbit.frag"),
            )?,
            strike: program(
                include_str!("../shaders/strike.vert"),
                include_str!("../shaders/strike.frag"),
            )?,
            trail: program(
                include_str!("../shaders/trail.vert"),
                include_str!("../shaders/trail.frag"),
            )?,
            ready: false,
        })
    }

    fn is_ready(&mut self, gl: &Gl, parallel: bool) -> Result<bool, String> {
        if !self.ready {
            let programs = [
                &mut self.world,
                &mut self.orbit,
                &mut self.strike,
                &mut self.trail,
            ];
            if !programs.iter().all(|one| one.is_ready(gl, parallel)) {
                return Ok(false);
            }
            for program in programs {
                program.finish(gl)?;
            }
            self.ready = true;
        }
        Ok(true)
    }

    /// The star of a system with its planets, from the furthest to the closest.
    fn worlds(
        &self,
        gl: &Gl,
        camera: &Camera,
        view: &[(&str, Value)],
        film: &Film,
        system: &Orrery,
        ratio: f32,
    ) {
        let size = camera.screen.size;
        let star = (system.star - camera.eye).as_vec3();
        let mut worlds: Vec<_> = film.worlds(system).collect();
        let depth = |place: DVec3| (place - camera.eye).as_vec3().dot(camera.ahead);
        worlds.sort_unstable_by(|one, other| depth(other.place).total_cmp(&depth(one.place)));

        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        self.orbit.choose(gl);
        self.orbit.set(gl, view);
        for world in &worlds {
            let far = world.place.distance(system.star) as f32;
            // Lines that are close to each other would only flicker.
            let strength = (far * camera.scale() / star.length() / 60.0).min(1.0) * 0.2;
            let colour = Vec3::splat(0.6).lerp(world.now.truncate(), world.now.w) * strength;
            self.orbit.set(
                gl,
                &[
                    ("place", Value::Three(star)),
                    ("far", Value::One(far)),
                    ("colour", Value::Four(colour.extend(0.0).to_array())),
                ],
            );
            gl.draw_arrays(Gl::LINE_LOOP, 0, 128);
        }

        self.world.choose(gl);
        self.world.set(gl, view);
        self.world.set(gl, &[("noise", Value::Whole(0))]);
        let quad = |place: Vec3, radius: f64| {
            let pixels = radius as f32 * camera.scale() / place.dot(camera.ahead).max(1e-6);
            // Never so small that nobody can tell its colour.
            let pixels = pixels.max(1.5);
            // The square is 2.2 times as large as the planet.
            let size = Vec2::splat(pixels * 2.0) / size;
            self.world.set(
                gl,
                &[("place", Value::Three(place)), ("size", Value::Two(size))],
            );
            pixels
        };
        let mut shines = false;
        let sun = |stage: &Self| {
            quad(star, 0.125);
            stage
                .world
                .set(gl, &[("look", Value::Four([0.0, 0.0, 1.0, -1.0]))]);
            gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
        };
        for world in worlds {
            if !shines && depth(world.place) < depth(system.star) {
                shines = true;
                sun(self);
            }
            let place = (world.place - camera.eye).as_vec3();
            let pixels = quad(place, world.radius);
            // Some of the light comes from the side of the eye, so that nothing hides in the dark.
            let light = (star - place).normalize() - camera.ahead * 0.75 + camera.up * 0.25;
            let light = Vec3::new(
                light.dot(camera.right),
                light.dot(camera.up),
                -light.dot(camera.ahead),
            );
            let ([low, high, fire], lights) = GROUNDS[world.kind % GROUNDS.len()];
            let seed = (world.seed % 97) as f32 * 0.137;
            let turn = film.clock as f32 * 0.06 + seed;
            let look = [turn, seed, 1.0 / (pixels * ratio), lights];
            self.world.set(
                gl,
                &[
                    ("sun", Value::Three(light.normalize())),
                    ("low", Value::Three(low)),
                    ("high", Value::Three(high)),
                    ("fire", Value::Three(fire)),
                    ("was", Value::Four(world.was.to_array())),
                    ("now", Value::Four(world.now.to_array())),
                    ("look", Value::Four(look)),
                    ("taken", Value::Two(world.taken)),
                ],
            );
            gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
        }
        if !shines {
            sun(self);
        }
    }

    /// The ships of both sides, and then their battle, in front of the stars.
    fn battles(&self, gl: &Gl, camera: &Camera, view: &[(&str, Value)], film: &Film) {
        let size = camera.screen.size;
        let age = |battle: &Battle| (film.clock - battle.hit) as f32;
        if let Some(battle) = &film.battle
            && age(battle) < 0.35
        {
            self.trail.choose(gl);
            self.trail.set(gl, view);
            self.fleets(gl, camera, battle, age(battle));
        }
        self.strike.choose(gl);
        self.strike.set(gl, view);
        self.strike.set(gl, &[("noise", Value::Whole(0))]);
        let there = film.strikes().filter(|one| (-0.8..2.6).contains(&age(one)));
        for battle in there {
            let place = (battle.place - camera.eye).as_vec3();
            // From where the winner comes, as it looks from here.
            let from = (battle.from[0] - battle.place).as_vec3();
            let way = -Vec2::new(from.dot(camera.right), from.dot(camera.up));
            let wide = size.min_element() * (0.2 + 0.62 * battle.force * battle.force);
            self.strike.set(
                gl,
                &[
                    ("place", Value::Three(place)),
                    ("size", Value::Two(Vec2::splat(wide * 2.0) / size)),
                    ("age", Value::One(age(battle))),
                    ("tilt", Value::One((-camera.ahead.y).clamp(0.2, 1.0))),
                    ("force", Value::One(battle.force)),
                    ("way", Value::Two(way.try_normalize().unwrap_or(Vec2::X))),
                    ("winner", Value::Three(battle.colours[0])),
                    ("loser", Value::Three(battle.colours[1])),
                ],
            );
            // In the finale, nobody shoots.
            if age(battle) >= 0.0 || film.battle.is_some() {
                gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
            }
        }
    }

    fn fleets(&self, gl: &Gl, camera: &Camera, battle: &Battle, age: f32) {
        let size = camera.screen.size;
        let place = (battle.place - camera.eye).as_vec3();
        let ships = 3 + (battle.force * 5.0) as usize;
        for (from, colour) in battle.from.iter().zip(battle.colours) {
            let way = (battle.place - *from).as_vec3();
            let across = way.cross(Vec3::Y) * 0.11;
            for ship in 0..ships {
                // The first one is in the middle, and the others follow on both sides.
                let row = ship.div_ceil(2) as f32;
                let side = if ship % 2 == 0 { row } else { -row };
                let head = 1.0 + (age + 0.12 - 0.04 * row) / APPROACH as f32;
                let first = if ship == 0 { 1.0 } else { 0.6 };
                self.trail.set(
                    gl,
                    &[
                        ("from", Value::Three((*from - camera.eye).as_vec3())),
                        ("to", Value::Three(place)),
                        ("aside", Value::Three(across * side)),
                        ("lift", Value::One(way.length() * (0.16 + 0.02 * side))),
                        ("head", Value::One(head.clamp(0.0, 1.0))),
                        ("tail", Value::One(0.5 * (1.0 - age.max(0.0) / 0.35))),
                        ("ratio", Value::One(size.x / size.y)),
                        ("wide", Value::Two(Vec2::splat(11.0 * first / size.y))),
                        ("colour", Value::Three(colour)),
                        ("force", Value::One((0.6 + 0.4 * battle.force) * first)),
                    ],
                );
                gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 82);
            }
        }
    }
}
