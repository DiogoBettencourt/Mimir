//! Small helpers around WebGL2.

use js_sys::{Float32Array, Object, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlContextAttributes,
    WebGlPowerPreference, WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation,
    WebGlVertexArrayObject,
};

/// From the extension KHR_parallel_shader_compile.
const COMPLETION_STATUS: u32 = 0x91B1;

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

/// A program that the browser may still be compiling in the background.
pub struct Program {
    pub program: WebGlProgram,
    shaders: [WebGlShader; 2],
}

impl Program {
    pub fn start(gl: &Gl, vertex: &[&str], fragment: &[&str]) -> Result<Self, String> {
        let compile = |kind: u32, parts: &[&str]| {
            let shader = gl.create_shader(kind)?;
            let source = format!("#version 300 es\n{}", parts.concat());
            gl.shader_source(&shader, &source);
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
            Some(Self { program, shaders })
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

    pub fn check(&self, gl: &Gl) -> Result<(), String> {
        let linked = gl.get_program_parameter(&self.program, Gl::LINK_STATUS);
        if linked.is_truthy() || gl.is_context_lost() {
            return Ok(());
        }
        let mut message = gl.get_program_info_log(&self.program).unwrap_or_default();
        for shader in &self.shaders {
            message += &gl.get_shader_info_log(shader).unwrap_or_default();
        }
        Err(format!("A shader does not work on this device: {message}"))
    }

    pub fn uniform(&self, gl: &Gl, name: &str) -> Option<WebGlUniformLocation> {
        gl.get_uniform_location(&self.program, name)
    }
}

/// Whether the browser can compile shaders in the background and say when they are done.
pub fn compiles_in_parallel(gl: &Gl) -> bool {
    let extension: Result<Option<Object>, JsValue> =
        gl.get_extension("KHR_parallel_shader_compile");
    matches!(extension, Ok(Some(_)))
}

/// Corners and triangles kept on the graphics chip.
pub struct Shape {
    pub vertex_array: WebGlVertexArrayObject,
    pub count: i32,
    buffers: [WebGlBuffer; 2],
}

impl Shape {
    pub fn delete(self, gl: &Gl) {
        gl.delete_vertex_array(Some(&self.vertex_array));
        for buffer in &self.buffers {
            gl.delete_buffer(Some(buffer));
        }
    }

    /// `sizes` holds how many numbers each part of a corner has.
    pub fn new(gl: &Gl, corners: &Float32Array, sizes: &[i32], indices: &[u16]) -> Option<Self> {
        let vertex_array = gl.create_vertex_array()?;
        let buffers = [gl.create_buffer()?, gl.create_buffer()?];
        gl.bind_vertex_array(Some(&vertex_array));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffers[0]));
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, corners, Gl::STATIC_DRAW);
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&buffers[1]));
        // SAFETY: the view is copied before anything else can move this memory.
        let view = unsafe { js_sys::Uint16Array::view(indices) };
        gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &view, Gl::STATIC_DRAW);

        let stride = sizes.iter().sum::<i32>() * 4;
        let mut offset = 0;
        for (index, size) in (0..).zip(sizes) {
            gl.enable_vertex_attrib_array(index);
            gl.vertex_attrib_pointer_with_i32(index, *size, Gl::FLOAT, false, stride, offset);
            offset += size * 4;
        }
        gl.bind_vertex_array(None);
        Some(Self {
            vertex_array,
            count: indices.len() as i32,
            buffers,
        })
    }
}

/// Uploads RGBA bytes laid out as in [`crate::sphere::CubeMap`]. `size` is the width of a face.
pub fn cube_texture(gl: &Gl, size: usize, srgb: bool, data: &Uint8Array) -> Option<WebGlTexture> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(&texture));
    let format = if srgb { Gl::SRGB8_ALPHA8 } else { Gl::RGBA8 };
    let levels = size.ilog2() + 1;
    let width = size as i32;
    gl.tex_storage_2d(Gl::TEXTURE_CUBE_MAP, levels as i32, format, width, width);

    let mut start = 0;
    for face in 0..6 {
        for level in 0..levels {
            let width = size as u32 >> level;
            // It can only fail when the pixels do not fit, and they do.
            let _ = gl
                .tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_array_buffer_view_and_src_offset(
                    Gl::TEXTURE_CUBE_MAP_POSITIVE_X + face,
                    level as i32,
                    0,
                    0,
                    width as i32,
                    width as i32,
                    Gl::RGBA,
                    Gl::UNSIGNED_BYTE,
                    data,
                    start,
                );
            start += width * width * 4;
        }
    }
    let set = |name, value: u32| gl.tex_parameteri(Gl::TEXTURE_CUBE_MAP, name, value as i32);
    set(Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR);
    set(Gl::TEXTURE_MAG_FILTER, Gl::LINEAR);
    Some(texture)
}
