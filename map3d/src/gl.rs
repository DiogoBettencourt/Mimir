//! Small helpers around WebGL2.

use glam::{Mat3, Vec2, Vec3};
use js_sys::{Float32Array, Object};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlContextAttributes, WebGlFramebuffer,
    WebGlPowerPreference, WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation,
    WebGlVertexArrayObject,
};

use crate::{grit, hull::SOLID};

/// From the extension KHR_parallel_shader_compile.
const COMPLETION_STATUS: u32 = 0x91B1;
/// Comes before every shader.
const HEAD: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\n";

pub fn context(canvas: &HtmlCanvasElement) -> Result<Gl, String> {
    let wanted = WebGlContextAttributes::new();
    wanted.set_alpha(false);
    wanted.set_antialias(true);
    wanted.set_depth(true);
    wanted.set_stencil(false);
    wanted.set_power_preference(WebGlPowerPreference::HighPerformance);
    canvas
        .get_context_with_context_options("webgl2", &wanted)
        .ok()
        .flatten()
        .and_then(|context| context.dyn_into().ok())
        .ok_or_else(|| "This browser has no WebGL2, which the 3D map needs.".to_owned())
}

/// A value for a shader.
#[derive(Debug, Clone, Copy)]
pub enum Value<'a> {
    Whole(i32),
    One(f32),
    Two(Vec2),
    Three(Vec3),
    Four([f32; 4]),
    Turn(Mat3),
    /// A list of colours.
    Colours(&'a [f32]),
}

/// A program that the browser may still be compiling in the background.
pub struct Program {
    program: WebGlProgram,
    shaders: [WebGlShader; 2],
    /// Empty until the program is ready.
    places: Vec<(String, WebGlUniformLocation)>,
}

impl Program {
    pub fn start(gl: &Gl, vertex: &[&str], fragment: &[&str]) -> Result<Self, String> {
        let compile = |kind: u32, parts: &[&str]| {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(&shader, &format!("{HEAD}{}", parts.concat()));
            gl.compile_shader(&shader);
            Some(shader)
        };
        let link = || {
            let shaders = [
                compile(Gl::VERTEX_SHADER, vertex)?,
                compile(Gl::FRAGMENT_SHADER, fragment)?,
            ];
            let program = gl.create_program()?;
            for shader in &shaders {
                gl.attach_shader(&program, shader);
            }
            gl.link_program(&program);
            Some(Self {
                program,
                shaders,
                places: Vec::new(),
            })
        };
        link().ok_or_else(|| "The graphics chip is not available.".to_owned())
    }

    /// Whether using the program now would not make the page wait. `parallel` tells whether the
    /// browser can answer that.
    pub fn is_ready(&self, gl: &Gl, parallel: bool) -> bool {
        !parallel
            || gl
                .get_program_parameter(&self.program, COMPLETION_STATUS)
                .is_truthy()
    }

    /// Finds out whether the program works on this device, and what it can be given.
    pub fn finish(&mut self, gl: &Gl) -> Result<(), String> {
        let linked = gl.get_program_parameter(&self.program, Gl::LINK_STATUS);
        if !linked.is_truthy() && !gl.is_context_lost() {
            let mut message = gl.get_program_info_log(&self.program).unwrap_or_default();
            for shader in &self.shaders {
                message += &gl.get_shader_info_log(shader).unwrap_or_default();
            }
            return Err(format!("A shader does not work on this device: {message}"));
        }
        let count = gl.get_program_parameter(&self.program, Gl::ACTIVE_UNIFORMS);
        let count = count.as_f64().unwrap_or_default() as u32;
        self.places = (0..count)
            .filter_map(|index| {
                let name = gl.get_active_uniform(&self.program, index)?.name();
                let place = gl.get_uniform_location(&self.program, &name)?;
                Some((name.trim_end_matches("[0]").to_owned(), place))
            })
            .collect();
        Ok(())
    }

    pub fn choose(&self, gl: &Gl) {
        gl.use_program(Some(&self.program));
    }

    /// Gives values to the program, which must be the chosen one. It ignores those it has no use
    /// for.
    pub fn set(&self, gl: &Gl, values: &[(&str, Value)]) {
        for (name, value) in values {
            let Some((_, place)) = self.places.iter().find(|(known, _)| known == name) else {
                continue;
            };
            let place = Some(place);
            match value {
                Value::Whole(value) => gl.uniform1i(place, *value),
                Value::One(value) => gl.uniform1f(place, *value),
                Value::Two(value) => gl.uniform2f(place, value.x, value.y),
                Value::Three(value) => gl.uniform3f(place, value.x, value.y, value.z),
                Value::Four([x, y, z, w]) => gl.uniform4f(place, *x, *y, *z, *w),
                Value::Turn(value) => {
                    gl.uniform_matrix3fv_with_f32_array(place, false, value.as_ref());
                }
                Value::Colours(values) => gl.uniform3fv_with_f32_array(place, values),
            }
        }
    }
}

/// Whether the browser can compile shaders in the background and say when they are done.
pub fn compiles_in_parallel(gl: &Gl) -> bool {
    let extension: Result<Option<Object>, JsValue> =
        gl.get_extension("KHR_parallel_shader_compile");
    matches!(extension, Ok(Some(_)))
}

/// Corners kept on the graphics chip.
pub struct Shape {
    corners: WebGlVertexArrayObject,
    count: i32,
}

impl Shape {
    /// `sizes` holds how many numbers each part of a corner has.
    pub fn new(gl: &Gl, numbers: &[f32], sizes: &[i32]) -> Result<Self, String> {
        let create = || {
            let corners = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(&corners));
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&gl.create_buffer()?));
            Some(corners)
        };
        let corners = create().ok_or("The graphics chip is out of memory.")?;
        let copy = Float32Array::new_from_slice(numbers);
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &copy, Gl::STATIC_DRAW);

        let each = sizes.iter().sum::<i32>();
        let mut offset = 0;
        for (index, size) in (0..).zip(sizes) {
            gl.enable_vertex_attrib_array(index);
            gl.vertex_attrib_pointer_with_i32(index, *size, Gl::FLOAT, false, each * 4, offset);
            offset += size * 4;
        }
        gl.bind_vertex_array(None);
        Ok(Self {
            corners,
            count: numbers.len() as i32 / each,
        })
    }

    pub fn draw(&self, gl: &Gl, mode: u32) {
        gl.bind_vertex_array(Some(&self.corners));
        gl.draw_arrays(mode, 0, self.count);
        gl.bind_vertex_array(None);
    }
}

/// The cube of noise from grit.rs, with its smaller copies.
pub fn noise(gl: &Gl) -> Option<WebGlTexture> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_3D, Some(&texture));
    let size = grit::SIZE as i32;
    let levels = size.ilog2() as i32 + 1;
    gl.tex_storage_3d(Gl::TEXTURE_3D, levels, Gl::RGBA8, size, size, size);
    gl.tex_sub_image_3d_with_opt_u8_array(
        Gl::TEXTURE_3D,
        0,
        0,
        0,
        0,
        size,
        size,
        size,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        Some(&grit::pixels()),
    )
    .ok()?;
    gl.generate_mipmap(Gl::TEXTURE_3D);
    let filter = Gl::LINEAR_MIPMAP_LINEAR as i32;
    gl.tex_parameteri(Gl::TEXTURE_3D, Gl::TEXTURE_MIN_FILTER, filter);
    Some(texture)
}

/// Where a ship has walls, from hull.rs, with its smaller copies.
pub fn solid(gl: &Gl, points: &[u8]) -> Option<WebGlTexture> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_3D, Some(&texture));
    let [wide, high, deep] = SOLID.map(|size| size as i32);
    gl.tex_storage_3d(Gl::TEXTURE_3D, 6, Gl::R8, wide, high, deep);
    gl.tex_sub_image_3d_with_opt_u8_array(
        Gl::TEXTURE_3D,
        0,
        0,
        0,
        0,
        wide,
        high,
        deep,
        Gl::RED,
        Gl::UNSIGNED_BYTE,
        Some(points),
    )
    .ok()?;
    gl.generate_mipmap(Gl::TEXTURE_3D);
    let set = |name, value: u32| gl.tex_parameteri(Gl::TEXTURE_3D, name, value as i32);
    set(Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR);
    for side in [Gl::TEXTURE_WRAP_S, Gl::TEXTURE_WRAP_T, Gl::TEXTURE_WRAP_R] {
        set(side, Gl::CLAMP_TO_EDGE);
    }
    Some(texture)
}

/// A picture of how far away things are, and what is needed to draw it. A shader can ask it whether
/// something is in the shadow.
pub fn depths(gl: &Gl, wide: i32, high: i32) -> Option<(WebGlFramebuffer, WebGlTexture)> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::DEPTH_COMPONENT24, wide, high);
    let set = |name, value: u32| gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
    set(Gl::TEXTURE_MIN_FILTER, Gl::LINEAR);
    set(Gl::TEXTURE_MAG_FILTER, Gl::LINEAR);
    set(Gl::TEXTURE_COMPARE_MODE, Gl::COMPARE_REF_TO_TEXTURE);
    let frame = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&frame));
    let place = Gl::DEPTH_ATTACHMENT;
    gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, place, Gl::TEXTURE_2D, Some(&texture), 0);
    gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    Some((frame, texture))
}

/// An empty cube map with room for its smaller copies. `size` is the width of a side.
pub fn cube(gl: &Gl, size: i32) -> Option<WebGlTexture> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(&texture));
    let levels = size.ilog2() as i32 + 1;
    gl.tex_storage_2d(Gl::TEXTURE_CUBE_MAP, levels, Gl::RGBA8, size, size);
    let set = |name, value: u32| gl.tex_parameteri(Gl::TEXTURE_CUBE_MAP, name, value as i32);
    set(Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR);
    set(Gl::TEXTURE_MAG_FILTER, Gl::LINEAR);
    Some(texture)
}

/// Lets a program paint one side of cube maps, given as the places it writes to.
pub fn paint_side(gl: &Gl, textures: [Option<&WebGlTexture>; 2], side: u32) {
    let places = [Gl::COLOR_ATTACHMENT0, Gl::COLOR_ATTACHMENT1];
    for (place, texture) in places.into_iter().zip(textures) {
        let side = Gl::TEXTURE_CUBE_MAP_POSITIVE_X + side;
        gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, place, side, texture, 0);
    }
    write_to(gl, if textures[1].is_some() { 2 } else { 1 });
}

/// Sets how many of the attached textures the next program writes to.
pub fn write_to(gl: &Gl, count: usize) {
    let places = [Gl::COLOR_ATTACHMENT0, Gl::COLOR_ATTACHMENT1];
    let list: js_sys::Array = places[..count]
        .iter()
        .map(|&one| JsValue::from(one))
        .collect();
    gl.draw_buffers(&list);
}
