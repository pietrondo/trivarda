//! GPU upscaling of the frame with AMD FidelityFX FSR 1 (EASU + RCAS).
//!
//! The frame of the game is drawn at 640x480, 800x600 or 1024x768 on the
//! CPU and the window is usually bigger. The launcher hands the picture to
//! the graphics card: a fragment shader upscales it with the edge-adaptive
//! spatial upsampling of FidelityFX Super Resolution 1 EASU, renders that
//! into a texture of the viewport and a second pass sharpens it with the
//! Robust Contrast Adaptive Sharpening (RCAS). Straight edges stay sharp,
//! diagonals stay smooth and the filter works at any size of the window
//! and with the camera zoom.
//!
//! The shaders are GLSL ports of `FsrEasuF` and `FsrRcasF` from the MIT
//! licensed AMD FidelityFX-FSR headers (see CREDITS.md). When the driver
//! has no shader interface for them (OpenGL 2.x), the callback does
//! nothing and the picture drawn underneath with the ordinary filter
//! stays visible.

use std::num::NonZeroU32;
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

const EASU: &str = r#"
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

const RCAS: &str = r#"
#ifdef GL_ES
precision highp float;
#endif
uniform sampler2D u_tex;
uniform vec2 u_outSize;
uniform float u_sharpness;
#if NEW_SHADER_INTERFACE
out vec4 frag_color;
#define gl_FragColor frag_color
#endif

float safe_rcp(float x) { return x > 0.0 ? 1.0 / x : 0.0; }
float luma(vec3 c) { return c.b * 0.5 + (c.r * 0.5 + c.g); }

vec3 rcas_load(ivec2 p) {
    ivec2 size = ivec2(u_outSize);
    p = clamp(p, ivec2(0), size - ivec2(1));
    return texelFetch(u_tex, p, 0).rgb;
}

void main() {
    ivec2 p = ivec2(int(gl_FragCoord.x), int(gl_FragCoord.y));
    vec3 b = rcas_load(p + ivec2(0, -1));
    vec3 d = rcas_load(p + ivec2(-1, 0));
    vec3 e = rcas_load(p);
    vec3 f = rcas_load(p + ivec2(1, 0));
    vec3 h = rcas_load(p + ivec2(0, 1));

    float bL = luma(b), dL = luma(d), eL = luma(e), fL = luma(f), hL = luma(h);
    float nz = 0.25 * bL + 0.25 * dL + 0.25 * fL + 0.25 * hL - eL;
    float range = max(max(max(bL, dL), eL), max(fL, hL))
        - min(min(min(bL, dL), eL), min(fL, hL));
    nz = clamp(abs(nz) * safe_rcp(range), 0.0, 1.0);
    nz = -0.5 * nz + 1.0;

    vec3 mn4 = min(min(b, d), min(f, h));
    vec3 mx4 = max(max(b, d), max(f, h));
    vec3 hitMin = min(mn4, e) / (4.0 * mx4);
    vec3 hitMax = (vec3(1.0) - max(mx4, e)) / (4.0 * mn4 - vec3(4.0));
    vec3 lobes = max(-hitMin, hitMax);
    float lobe = max(-0.1875, min(max(lobes.r, max(lobes.g, lobes.b)), 0.0));
    lobe = lobe * u_sharpness * nz;
    float rcpL = 1.0 / (4.0 * lobe + 1.0);
    vec3 pix = (lobe * (b + d + h + f) + e) * rcpL;
    gl_FragColor = vec4(pix, 1.0);
}
"#;

/// The constant that turns the stops of RCAS into its sharpness.
const RCAS_SHARPNESS: f32 = 0.2;

struct Stage {
    program: glow::Program,
    u_tex: Option<glow::UniformLocation>,
    u_out: Option<glow::UniformLocation>,
    u_sharpness: Option<glow::UniformLocation>,
}

struct Target {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    width: i32,
    height: i32,
}

struct Program {
    easu: Stage,
    rcas: Stage,
    vao: glow::VertexArray,
    target: Option<Target>,
}

static CACHE: OnceLock<Mutex<Option<Program>>> = OnceLock::new();
static FAILED: AtomicBool = AtomicBool::new(false);

/// Adds the upscaling passes of the frame to the painter.
///
/// The texture stays bound as it is: the shaders read it directly at the
/// size of its pixels and draw every pixel of `rect` in the viewport.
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
    let Some(source) = painter.texture(texture_id) else {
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
    let Some(state) = cache.as_mut() else {
        return;
    };
    unsafe {
        if !prepare_target(gl, state, viewport.width_px, viewport.height_px) {
            return;
        }
        let Some(target) = &state.target else {
            return;
        };
        let previous_fbo = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
        let blend = gl.is_enabled(glow::BLEND);
        let scissor = gl.is_enabled(glow::SCISSOR_TEST);
        let mut box_px = [0i32; 4];
        gl.get_parameter_i32_slice(glow::SCISSOR_BOX, &mut box_px);
        gl.disable(glow::BLEND);
        gl.bind_vertex_array(Some(state.vao));

        // Pass 1: EASU into the texture of the viewport.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
        gl.disable(glow::SCISSOR_TEST);
        gl.viewport(0, 0, target.width, target.height);
        gl.use_program(Some(state.easu.program));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(source));
        gl.uniform_1_i32(state.easu.u_tex.as_ref(), 0);
        gl.uniform_2_f32(
            state.easu.u_out.as_ref(),
            viewport.width_px as f32,
            viewport.height_px as f32,
        );
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

        // Pass 2: RCAS on the upscaled texture, back to the screen.
        if previous_fbo != 0 {
            gl.bind_framebuffer(glow::FRAMEBUFFER, NonZeroU32::new(previous_fbo as u32).map(glow::NativeFramebuffer));
        } else {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        gl.viewport(
            viewport.left_px,
            viewport.from_bottom_px,
            viewport.width_px,
            viewport.height_px,
        );
        if scissor {
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(box_px[0], box_px[1], box_px[2], box_px[3]);
        }
        gl.use_program(Some(state.rcas.program));
        gl.bind_texture(glow::TEXTURE_2D, Some(target.texture));
        gl.uniform_1_i32(state.rcas.u_tex.as_ref(), 0);
        gl.uniform_2_f32(
            state.rcas.u_out.as_ref(),
            viewport.width_px as f32,
            viewport.height_px as f32,
        );
        gl.uniform_1_f32(
            state.rcas.u_sharpness.as_ref(),
            (-RCAS_SHARPNESS).exp2(),
        );
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

        gl.bind_vertex_array(None);
        if blend {
            gl.enable(glow::BLEND);
        }
    }
}

/// Makes the offscreen texture of the viewport, if it is missing or its
/// size changed. The caller holds the lock of the cache.
unsafe fn prepare_target(gl: &glow::Context, state: &mut Program, width: i32, height: i32) -> bool {
    if state
        .target
        .as_ref()
        .is_some_and(|target| target.width == width && target.height == height)
    {
        return true;
    }
    if let Some(old) = state.target.take() {
        gl.delete_framebuffer(old.framebuffer);
        gl.delete_texture(old.texture);
    }
    let Ok(texture) = gl.create_texture() else {
        return false;
    };
    let Ok(framebuffer) = gl.create_framebuffer() else {
        gl.delete_texture(texture);
        return false;
    };
    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA8 as i32,
        width,
        height,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        glow::PixelUnpackData::Slice(None),
    );
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
    gl.framebuffer_texture_2d(
        glow::FRAMEBUFFER,
        glow::COLOR_ATTACHMENT0,
        glow::TEXTURE_2D,
        Some(texture),
        0,
    );
    let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    if !complete {
        eprintln!("gpu upscaler: the framebuffer of the viewport is not complete");
        gl.delete_framebuffer(framebuffer);
        gl.delete_texture(texture);
        return false;
    }
    state.target = Some(Target {
        texture,
        framebuffer,
        width,
        height,
    });
    true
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

unsafe fn link(gl: &glow::Context, header: &str, fragment: &str) -> Option<Stage> {
    let vertex = compile(gl, glow::VERTEX_SHADER, &format!("{header}{VERTEX}"))?;
    let fragment = match compile(gl, glow::FRAGMENT_SHADER, &format!("{header}{fragment}")) {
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
    gl.bind_attrib_location(program, 0, "a_pos");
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
    Some(Stage {
        u_tex: gl.get_uniform_location(program, "u_tex"),
        u_out: gl.get_uniform_location(program, "u_outSize"),
        u_sharpness: gl.get_uniform_location(program, "u_sharpness"),
        program,
    })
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
    let easu = link(gl, &header, EASU)?;
    let rcas = match link(gl, &header, RCAS) {
        Some(stage) => stage,
        None => {
            gl.delete_program(easu.program);
            return None;
        }
    };
    let Ok(vao) = gl.create_vertex_array() else {
        gl.delete_program(easu.program);
        gl.delete_program(rcas.program);
        return None;
    };
    let Ok(vbo) = gl.create_buffer() else {
        gl.delete_program(easu.program);
        gl.delete_program(rcas.program);
        gl.delete_vertex_array(vao);
        return None;
    };
    let vertices: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
    let bytes = std::slice::from_raw_parts(vertices.as_ptr() as *const u8, 32);
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
    gl.bind_vertex_array(None);
    gl.bind_buffer(glow::ARRAY_BUFFER, None);
    Some(Program {
        easu,
        rcas,
        vao,
        target: None,
    })
}
