//! GPU upscaling of the frame with AMD FidelityFX FSR 1 EASU.
//!
//! The frame of the game is drawn at 640x480, 800x600 or 1024x768 on the
//! CPU and the window is usually bigger. The launcher hands the picture to
//! the graphics card and a fragment shader upscales it with the
//! edge-adaptive spatial upsampling of FidelityFX Super Resolution 1:
//! straight edges stay sharp, diagonals stay smooth and the filter works
//! at any size of the window and with the camera zoom.
//!
//! The shader is a GLSL port of `FsrEasuF` from the MIT licensed AMD
//! FidelityFX-FSR headers (see CREDITS.md). When the driver has no shader
//! interface for it (OpenGL 2.x), the callback does nothing and the
//! picture drawn underneath with the ordinary filter stays visible.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui;
use eframe::egui_glow::{CallbackFn, Painter, ShaderVersion};
use eframe::glow::{self, HasContext};

const VERTEX: &str = r#"
#if NEW_SHADER_INTERFACE
in vec2 a_pos;
#else
attribute vec2 a_pos;
#endif
void main() {
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const FRAGMENT: &str = r#"
#ifdef GL_ES
precision highp float;
#endif
uniform sampler2D u_tex;
uniform vec2 u_outSize;
#if NEW_SHADER_INTERFACE
out vec4 frag_color;
#define gl_FragColor frag_color
#endif

float safe_rcp(float x) { return x > 0.0 ? 1.0 / x : 0.0; }
float luma(vec3 c) { return c.b * 0.5 + (c.r * 0.5 + c.g); }

#if SRGB_INPUT
vec3 gamma_from_linear(vec3 rgb) {
    bvec3 cutoff = lessThan(rgb, vec3(0.0031308));
    vec3 lower = rgb * vec3(12.92);
    vec3 higher = vec3(1.055) * pow(rgb, vec3(1.0 / 2.4)) - vec3(0.055);
    return mix(higher, lower, vec3(cutoff));
}
#endif

vec3 easu_sample(ivec2 p) {
    ivec2 size = textureSize(u_tex, 0);
    p = clamp(p, ivec2(0), size - ivec2(1));
    vec3 rgb = texelFetch(u_tex, p, 0).rgb;
#if SRGB_INPUT
    rgb = gamma_from_linear(rgb);
#endif
    return rgb;
}

void easu_set(inout vec2 dir, inout float len, float w,
              float lA, float lB, float lC, float lD, float lE) {
    float dc = lD - lC;
    float cb = lC - lB;
    float lenX = safe_rcp(max(abs(dc), abs(cb)));
    float dirX = lD - lB;
    dir.x += dirX * w;
    lenX = clamp(abs(dirX) * lenX, 0.0, 1.0);
    lenX *= lenX;
    len += lenX * w;
    float ec = lE - lC;
    float ca = lC - lA;
    float lenY = safe_rcp(max(abs(ec), abs(ca)));
    float dirY = lE - lA;
    dir.y += dirY * w;
    lenY = clamp(abs(dirY) * lenY, 0.0, 1.0);
    lenY *= lenY;
    len += lenY * w;
}

void easu_tap(inout vec3 aC, inout float aW, vec2 off, vec2 dir, vec2 len,
              float lob, float clp, vec3 c) {
    vec2 v;
    v.x = off.x * dir.x + off.y * dir.y;
    v.y = off.x * (-dir.y) + off.y * dir.x;
    v *= len;
    float d2 = v.x * v.x + v.y * v.y;
    d2 = min(d2, clp);
    float wB = (2.0 / 5.0) * d2 - 1.0;
    float wA = lob * d2 - 1.0;
    wB *= wB;
    wA *= wA;
    wB = (25.0 / 16.0) * wB - (25.0 / 16.0 - 1.0);
    float w = wB * wA;
    aC += c * w;
    aW += w;
}

void main() {
    vec2 inSize = vec2(textureSize(u_tex, 0));
    vec2 scale = inSize / u_outSize;
    vec2 ip = floor(vec2(gl_FragCoord.x, u_outSize.y - gl_FragCoord.y));
    vec2 pp = ip * scale + 0.5 * scale - 0.5;
    vec2 fp = floor(pp);
    pp -= fp;
    int fx = int(fp.x);
    int fy = int(fp.y);

    vec3 b = easu_sample(ivec2(fx, fy - 1));
    vec3 c = easu_sample(ivec2(fx + 1, fy - 1));
    vec3 e = easu_sample(ivec2(fx - 1, fy));
    vec3 f = easu_sample(ivec2(fx, fy));
    vec3 g = easu_sample(ivec2(fx + 1, fy));
    vec3 h = easu_sample(ivec2(fx + 2, fy));
    vec3 i = easu_sample(ivec2(fx - 1, fy + 1));
    vec3 j = easu_sample(ivec2(fx, fy + 1));
    vec3 k = easu_sample(ivec2(fx + 1, fy + 1));
    vec3 l = easu_sample(ivec2(fx + 2, fy + 1));
    vec3 n = easu_sample(ivec2(fx, fy + 2));
    vec3 o = easu_sample(ivec2(fx + 1, fy + 2));

    float bL = luma(b), cL = luma(c), eL = luma(e), fL = luma(f);
    float gL = luma(g), hL = luma(h), iL = luma(i), jL = luma(j);
    float kL = luma(k), lL = luma(l), nL = luma(n), oL = luma(o);

    vec2 dir = vec2(0.0);
    float len = 0.0;
    easu_set(dir, len, (1.0 - pp.x) * (1.0 - pp.y), bL, eL, fL, gL, jL);
    easu_set(dir, len, pp.x * (1.0 - pp.y), cL, fL, gL, hL, kL);
    easu_set(dir, len, (1.0 - pp.x) * pp.y, fL, iL, jL, kL, nL);
    easu_set(dir, len, pp.x * pp.y, gL, jL, kL, lL, oL);

    vec2 dir2 = dir * dir;
    float dirR = dir2.x + dir2.y;
    if (dirR < 1.0 / 32768.0) {
        dir = vec2(1.0, 0.0);
    } else {
        dir *= inversesqrt(dirR);
    }
    len *= 0.5;
    len *= len;
    float stretch = (dir.x * dir.x + dir.y * dir.y)
        * safe_rcp(max(abs(dir.x), abs(dir.y)));
    vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
    float lob = 0.5 + ((0.25 - 0.04) - 0.5) * len;
    float clp = safe_rcp(lob);

    vec3 min4 = min(min(f, g), min(j, k));
    vec3 max4 = max(max(f, g), max(j, k));
    vec3 aC = vec3(0.0);
    float aW = 0.0;
    easu_tap(aC, aW, vec2(0.0, -1.0) - pp, dir, len2, lob, clp, b);
    easu_tap(aC, aW, vec2(1.0, -1.0) - pp, dir, len2, lob, clp, c);
    easu_tap(aC, aW, vec2(-1.0, 1.0) - pp, dir, len2, lob, clp, i);
    easu_tap(aC, aW, vec2(0.0, 1.0) - pp, dir, len2, lob, clp, j);
    easu_tap(aC, aW, vec2(0.0, 0.0) - pp, dir, len2, lob, clp, f);
    easu_tap(aC, aW, vec2(-1.0, 0.0) - pp, dir, len2, lob, clp, e);
    easu_tap(aC, aW, vec2(1.0, 1.0) - pp, dir, len2, lob, clp, k);
    easu_tap(aC, aW, vec2(2.0, 1.0) - pp, dir, len2, lob, clp, l);
    easu_tap(aC, aW, vec2(2.0, 0.0) - pp, dir, len2, lob, clp, h);
    easu_tap(aC, aW, vec2(1.0, 0.0) - pp, dir, len2, lob, clp, g);
    easu_tap(aC, aW, vec2(1.0, 2.0) - pp, dir, len2, lob, clp, o);
    easu_tap(aC, aW, vec2(0.0, 2.0) - pp, dir, len2, lob, clp, n);

    vec3 pix = min(max4, max(min4, aC * safe_rcp(aW)));
    gl_FragColor = vec4(pix, 1.0);
}
"#;

struct Program {
    program: glow::Program,
    vao: glow::VertexArray,
    u_tex: Option<glow::UniformLocation>,
    u_out: Option<glow::UniformLocation>,
}

static CACHE: OnceLock<Mutex<Option<Program>>> = OnceLock::new();
static FAILED: AtomicBool = AtomicBool::new(false);

/// Adds the upscaling pass of the frame to the painter.
///
/// The texture stays bound as it is: the shader reads it directly at the
/// size of its pixels and draws every pixel of `rect` in the viewport.
pub fn paint(ui: &egui::Painter, rect: egui::Rect, texture_id: egui::TextureId) {
    ui.add(egui::PaintCallback {
        rect,
        callback: Arc::new(CallbackFn::new(move |info, painter| {
            draw(&info, painter, texture_id);
        })),
    });
}

fn draw(info: &egui::PaintCallbackInfo, painter: &Painter, texture_id: egui::TextureId) {
    if FAILED.load(Ordering::Relaxed) {
        return;
    }
    let gl = painter.gl();
    let Some(texture) = painter.texture(texture_id) else {
        return;
    };
    let viewport = info.viewport_in_pixels();
    if viewport.width_px <= 0 || viewport.height_px <= 0 {
        return;
    }
    let mut cache = CACHE.get_or_init(|| Mutex::new(None)).lock().unwrap();
    if cache.is_none() {
        *cache = unsafe { build(gl) };
        if cache.is_none() {
            FAILED.store(true, Ordering::Relaxed);
            return;
        }
    }
    let Some(state) = cache.as_ref() else {
        return;
    };
    unsafe {
        gl.use_program(Some(state.program));
        gl.bind_vertex_array(Some(state.vao));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.uniform_1_i32(state.u_tex.as_ref(), 0);
        gl.uniform_2_f32(
            state.u_out.as_ref(),
            viewport.width_px as f32,
            viewport.height_px as f32,
        );
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        gl.bind_vertex_array(None);
    }
}

unsafe fn compile(gl: &glow::Context, kind: u32, source: &str) -> Option<glow::Shader> {
    let shader = gl.create_shader(kind).ok()?;
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        eprintln!("gpu upscaler shader: {}", gl.get_shader_info_log(shader));
        gl.delete_shader(shader);
        return None;
    }
    Some(shader)
}

unsafe fn build(gl: &glow::Context) -> Option<Program> {
    let version = ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
        return None;
    }
    let srgb = version == ShaderVersion::Es300
        || gl
            .supported_extensions()
            .iter()
            .any(|extension| extension.contains("sRGB"));
    let header = format!(
        "{}\n#define NEW_SHADER_INTERFACE {}\n#define SRGB_INPUT {}\n",
        version.version_declaration(),
        u8::from(version.is_new_shader_interface()),
        u8::from(srgb)
    );
    let vertex = compile(gl, glow::VERTEX_SHADER, &format!("{header}{VERTEX}"))?;
    let fragment = match compile(gl, glow::FRAGMENT_SHADER, &format!("{header}{FRAGMENT}")) {
        Some(shader) => shader,
        None => {
            gl.delete_shader(vertex);
            return None;
        }
    };
    let program = match gl.create_program() {
        Ok(program) => program,
        Err(_) => {
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            return None;
        }
    };
    gl.attach_shader(program, vertex);
    gl.attach_shader(program, fragment);
    gl.link_program(program);
    let linked = gl.get_program_link_status(program);
    if !linked {
        eprintln!("gpu upscaler link: {}", gl.get_program_info_log(program));
    }
    gl.detach_shader(program, vertex);
    gl.detach_shader(program, fragment);
    gl.delete_shader(vertex);
    gl.delete_shader(fragment);
    if !linked {
        gl.delete_program(program);
        return None;
    }
    let vao = gl.create_vertex_array().ok()?;
    let vbo = gl.create_buffer().ok()?;
    let vertices: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
    let bytes = std::slice::from_raw_parts(vertices.as_ptr() as *const u8, 32);
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
    let location = gl.get_attrib_location(program, "a_pos");
    if let Some(location) = location {
        gl.enable_vertex_attrib_array(location);
        gl.vertex_attrib_pointer_f32(location, 2, glow::FLOAT, false, 0, 0);
    }
    gl.bind_vertex_array(None);
    gl.bind_buffer(glow::ARRAY_BUFFER, None);
    let u_tex = gl.get_uniform_location(program, "u_tex");
    let u_out = gl.get_uniform_location(program, "u_outSize");
    Some(Program {
        program,
        vao,
        u_tex,
        u_out,
    })
}
