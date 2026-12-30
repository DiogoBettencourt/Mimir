//! Paints the planets and the sky once, on the graphics chip. A planet takes several short steps,
//! so that the map keeps moving meanwhile.

use web_sys::{WebGl2RenderingContext as Gl, WebGlFramebuffer, WebGlTexture};

use crate::gl::{Program, Value, compiles_in_parallel, cube, paint_side, write_to};
use crate::{
    look::{Look, light},
    scene::Body,
};

const FILL: &str = include_str!("../shaders/fill.vert");
const NOISE: &str = include_str!("../shaders/noise.glsl");
const WORLD: &str = include_str!("../shaders/world.glsl");
const HEIGHT: &str = include_str!("../shaders/height.glsl");
const CITY: &str = include_str!("../shaders/city.glsl");

/// Width of a side of the sky, on a computer and on a phone.
const SKY: [i32; 2] = [1024, 512];

/// What the graphics chip knows about a planet.
pub struct Skin {
    /// Width of a side of the cube maps.
    pub size: i32,
    pub ground: WebGlTexture,
    pub bumps: WebGlTexture,
    /// Clouds, lights, fires and smoke.
    pub veil: WebGlTexture,
}

impl Skin {
    fn new(gl: &Gl, size: i32) -> Option<Self> {
        Some(Self {
            size,
            ground: cube(gl, size)?,
            bumps: cube(gl, size)?,
            veil: cube(gl, size)?,
        })
    }

    pub fn textures(&self) -> [&WebGlTexture; 3] {
        [&self.ground, &self.bumps, &self.veil]
    }

    pub fn delete(&self, gl: &Gl) {
        for texture in self.textures() {
            gl.delete_texture(Some(texture));
        }
    }
}

pub struct Painter {
    height: Program,
    surface: Program,
    veil: Program,
    milky: Program,
    frame: WebGlFramebuffer,
}

/// A planet that is being painted.
pub struct Painting {
    pub planet: usize,
    skin: Skin,
    /// The shape of the side of the cube that is being painted.
    shape: WebGlTexture,
    step: u32,
}

/// For each side of the cube, first its shape, then its colours, and then what lies over it.
const STEPS: u32 = 6 * 3;

impl Painter {
    pub fn new(gl: &Gl) -> Result<Self, String> {
        let start = |parts: &[&str]| Program::start(gl, &[FILL], parts);
        Ok(Self {
            height: start(&[NOISE, WORLD, include_str!("../shaders/ground.frag")])?,
            surface: start(&[
                NOISE,
                WORLD,
                HEIGHT,
                CITY,
                include_str!("../shaders/surface.frag"),
            ])?,
            veil: start(&[
                NOISE,
                WORLD,
                HEIGHT,
                CITY,
                include_str!("../shaders/veil.frag"),
            ])?,
            milky: start(&[NOISE, include_str!("../shaders/milky.frag")])?,
            frame: gl
                .create_framebuffer()
                .ok_or("The graphics chip is not available.")?,
        })
    }

    pub fn programs(&mut self) -> [&mut Program; 4] {
        [
            &mut self.height,
            &mut self.surface,
            &mut self.veil,
            &mut self.milky,
        ]
    }

    /// The sky with the band of the galaxy.
    pub fn sky(&self, gl: &Gl, phone: bool) -> Option<WebGlTexture> {
        let size = SKY[usize::from(phone)];
        let sky = cube(gl, size)?;
        gl.disable(Gl::BLEND);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.frame));
        gl.viewport(0, 0, size, size);
        self.milky.choose(gl);
        for side in 0..6 {
            paint_side(gl, [Some(&sky), None], side);
            let values = [
                ("face", Value::Whole(side as i32)),
                ("size", Value::One(size as f32)),
            ];
            self.milky.set(gl, &values);
            gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        }
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.generate_mipmap(Gl::TEXTURE_CUBE_MAP);
        Some(sky)
    }

    pub fn start(&self, gl: &Gl, planet: usize, size: i32) -> Option<Painting> {
        let skin = Skin::new(gl, size)?;
        let shape = gl.create_texture()?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&shape));
        // With a border of one texel.
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RGBA8, size + 2, size + 2);
        for name in [Gl::TEXTURE_MIN_FILTER, Gl::TEXTURE_MAG_FILTER] {
            gl.tex_parameteri(Gl::TEXTURE_2D, name, Gl::NEAREST as i32);
        }
        Some(Painting {
            planet,
            skin,
            shape,
            step: 0,
        })
    }

    /// Does the next step. Returns whether the planet is done.
    pub fn step(&self, gl: &Gl, painting: &mut Painting, body: &Body) -> bool {
        let (side, stage) = (painting.step / 3, painting.step % 3);
        let Painting { skin, shape, .. } = &*painting;
        gl.disable(Gl::BLEND);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.frame));
        let (program, width) = match stage {
            0 => (&self.height, skin.size + 2),
            1 => (&self.surface, skin.size),
            _ => (&self.veil, skin.size),
        };
        if stage == 0 {
            // It cannot be read and written at the same time.
            gl.bind_texture(Gl::TEXTURE_2D, None);
            let attach = |place, texture| {
                gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, place, Gl::TEXTURE_2D, texture, 0);
            };
            attach(Gl::COLOR_ATTACHMENT1, None);
            attach(Gl::COLOR_ATTACHMENT0, Some(shape));
            write_to(gl, 1);
        } else {
            gl.bind_texture(Gl::TEXTURE_2D, Some(shape));
            let targets = match stage {
                1 => [Some(&skin.ground), Some(&skin.bumps)],
                _ => [Some(&skin.veil), None],
            };
            paint_side(gl, targets, side);
        }
        program.choose(gl);
        let Look {
            hive,
            land,
            marks,
            paint,
            clouds,
            lit,
            ..
        } = *body.look;
        let paint = paint.map(|colour| light(colour).to_array());
        program.set(
            gl,
            &[
                ("face", Value::Whole(side as i32)),
                ("size", Value::One(skin.size as f32)),
                ("seed", Value::One(body.ground)),
                ("hive", Value::One(hive)),
                ("land", Value::Four(land)),
                ("marks", Value::Four(marks)),
                ("paint", Value::Colours(paint.as_flattened())),
                ("clouds", Value::Two(clouds)),
                ("lit", Value::Two(lit)),
                ("ground", Value::Whole(0)),
            ],
        );
        gl.viewport(0, 0, width, width);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        painting.step += 1;
        painting.step == STEPS
    }

    /// Makes the smaller copies of a planet that is done, for when it is far away.
    pub fn finish(&self, gl: &Gl, painting: Painting) -> Skin {
        gl.delete_texture(Some(&painting.shape));
        for texture in painting.skin.textures() {
            gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(texture));
            gl.generate_mipmap(Gl::TEXTURE_CUBE_MAP);
        }
        painting.skin
    }
}

/// Whether all programs are ready to use. Fails when one does not work on this device.
pub fn finish_all(gl: &Gl, programs: &mut [&mut Program]) -> Result<bool, String> {
    let parallel = compiles_in_parallel(gl);
    if !programs
        .iter()
        .all(|program| program.is_ready(gl, parallel))
    {
        return Ok(false);
    }
    for program in programs {
        program.finish(gl)?;
    }
    Ok(true)
}
