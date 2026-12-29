//! The Windows text backend: the system fonts through GDI.
//!
//! The game asks for a face and a size the way Windows 1998 did. Here the
//! guest's LOGFONT is handed to the real GDI of the machine, which supplies
//! the glyphs, metrics and antialiasing; only the resulting coverage mask is
//! copied into the guest surface or its monochrome DIB.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;

use crate::font::{Font, GlyphMask, Metrics};

const TRANSPARENT: i32 = 1;
const DIB_RGB_COLORS: u32 = 0;
const ANTIALIASED_QUALITY: u8 = 4;
const LEFT_MARGIN: usize = 2;

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colours: [u32; 1],
}

#[repr(C)]
struct LogFontW {
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u8,
    underline: u8,
    strike_out: u8,
    charset: u8,
    out_precision: u8,
    clip_precision: u8,
    quality: u8,
    pitch_and_family: u8,
    face_name: [u16; 32],
}

#[repr(C)]
struct TextMetricW {
    height: i32,
    ascent: i32,
    descent: i32,
    internal_leading: i32,
    external_leading: i32,
    ave_char_width: i32,
    max_char_width: i32,
    weight: i32,
    overhang: i32,
    // The strikethrough of the font: tmStrikeOut of Windows, which sits
    // between tmOverhang and tmDigitizedAspectX. Without it every field
    // after it would be read one word too early, and the call of Windows
    // would write past the end of the struct.
    #[allow(dead_code)]
    strike_out: i32,
    digitized_aspect_x: i32,
    digitized_aspect_y: i32,
    first_char: u8,
    last_char: u8,
    default_char: u8,
    break_char: u8,
    italic: u8,
    underlined: u8,
    struck_out: u8,
    pitch_and_family: u8,
    charset: u8,
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    fn CreateFontIndirectW(logfont: *const LogFontW) -> *mut c_void;
    fn GetTextMetricsW(hdc: *mut c_void, metrics: *mut TextMetricW) -> i32;
    fn GetTextExtentPoint32W(
        hdc: *mut c_void,
        text: *const u16,
        length: i32,
        size: *mut Size,
    ) -> i32;
    fn SetTextColor(hdc: *mut c_void, colour: u32) -> u32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, length: i32) -> i32;
}

struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    bits: *mut u8,
    width: usize,
    height: usize,
}

struct State {
    dc: *mut c_void,
    canvas: Option<Canvas>,
    fonts: HashMap<Font, *mut c_void>,
    metrics: HashMap<Font, Metrics>,
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(mut canvas) = self.canvas.take() {
            canvas.release();
        }
        for font in self.fonts.values() {
            // SAFETY: the handle comes from `CreateFontIndirectW` and is deleted
            // here once, when the state that owns it goes away.
            unsafe {
                DeleteObject(*font);
            }
        }
        if !self.dc.is_null() {
            // SAFETY: the device context comes from `CreateCompatibleDC` and
            // is deleted here once, when the state that owns it goes away.
            unsafe {
                DeleteDC(self.dc);
            }
        }
    }
}

impl Canvas {
    fn release(&mut self) {
        if !self.dc.is_null() {
            // SAFETY: the device context comes from `CreateCompatibleDC` and
            // is deleted here once, when the canvas that owns it goes away.
            unsafe {
                DeleteDC(self.dc);
            }
            self.dc = null_mut();
        }
        if !self.bitmap.is_null() {
            // SAFETY: the bitmap comes from `CreateDIBSection` and is deleted
            // here once, after the device context that holds it is gone.
            unsafe {
                DeleteObject(self.bitmap);
            }
            self.bitmap = null_mut();
        }
    }
}

impl State {
    fn new() -> Option<State> {
        // SAFETY: a null parent gives a device context of the screen; the
        // handle is checked right after and kept by the state that owns it.
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return None;
        }
        Some(State {
            dc,
            canvas: None,
            fonts: HashMap::new(),
            metrics: HashMap::new(),
        })
    }

    fn font(&mut self, font: &Font) -> Option<*mut c_void> {
        if let Some(handle) = self.fonts.get(font) {
            return Some(*handle);
        }
        let mut face = [0u16; 32];
        let name = if font.face.trim().is_empty() { "Arial" } else { font.face.as_str() };
        for (slot, ch) in name.chars().take(31).enumerate() {
            face[slot] = ch as u16;
        }
        let charset = font.charset; // ANSI_CHARSET; accented text arrives as Unicode.
        let logfont = LogFontW {
            height: if font.height == 0 { -12 } else { font.height },
            width: font.width,
            escapement: 0,
            orientation: 0,
            weight: if font.weight == 0 { 400 } else { font.weight as i32 },
            italic: u8::from(font.italic),
            underline: u8::from(font.underline),
            strike_out: u8::from(font.strike_out),
            charset,
            out_precision: 0,
            clip_precision: 0,
            quality: ANTIALIASED_QUALITY,
            pitch_and_family: 0,
            face_name: face,
        };
        // SAFETY: `logfont` is a `LogFontW` of the size Windows expects;
        // the handle is checked right after and kept by the state that owns it.
        let handle = unsafe { CreateFontIndirectW(&logfont) };
        if handle.is_null() {
            return None;
        }
        self.fonts.insert(font.clone(), handle);
        Some(handle)
    }

    fn select_font(&mut self, font: &Font) -> Option<*mut c_void> {
        let handle = self.font(font)?;
        // SAFETY: the device context and the font handle are both alive and
        // owned by this state; the font is only selected, never deleted here.
        unsafe {
            SelectObject(self.dc, handle);
        }
        Some(handle)
    }

    fn ensure_canvas(&mut self, width: usize, height: usize) -> bool {
        let needed = self
            .canvas
            .as_ref()
            .map_or(true, |c| c.width < width || c.height < height);
        if needed {
            let new_width = width.max(64);
            let new_height = height.max(16);
            let info = BitmapInfo {
                header: BitmapInfoHeader {
                    size: 40,
                    width: new_width as i32,
                    height: -(new_height as i32),
                    planes: 1,
                    bit_count: 32,
                    compression: 0,
                    size_image: 0,
                    x_pels_per_meter: 0,
                    y_pels_per_meter: 0,
                    clr_used: 0,
                    clr_important: 0,
                },
                colours: [0],
            };
            let mut bits: *mut c_void = null_mut();
            // SAFETY: a null parent gives a device context of the screen; the
            // handle is checked right after and kept by the canvas that owns it.
            let dc = unsafe { CreateCompatibleDC(null_mut()) };
            if dc.is_null() {
                return false;
            }
            // SAFETY: `info` is a `BitmapInfo` of the size Windows expects,
            // `dc` is a live device context and `bits` is a place to put the
            // pixels; both handles are checked right after.
            let bitmap =
                unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
            if bitmap.is_null() || bits.is_null() {
                // SAFETY: `dc` is a live device context that is dropped here.
                unsafe {
                    DeleteDC(dc);
                }
                return false;
            }
            // SAFETY: `dc` and `bitmap` are live handles of this canvas.
            unsafe {
                SelectObject(dc, bitmap);
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, 0x00FF_FFFF);
            }
            if let Some(old) = self.canvas.replace(Canvas {
                dc,
                bitmap,
                bits: bits as *mut u8,
                width: new_width,
                height: new_height,
            }) {
                let mut old = old;
                old.release();
            }
        }
        true
    }
}

thread_local! {
    static GDI: RefCell<Option<State>> = RefCell::new(None);
}

fn with_state<R>(run: impl FnOnce(&mut State) -> Option<R>) -> Option<R> {
    GDI.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = State::new();
        }
        let state = slot.as_mut()?;
        run(state)
    })
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn metrics(font: &Font) -> Option<Metrics> {
    with_state(|state| {
        if let Some(metrics) = state.metrics.get(font) {
            return Some(*metrics);
        }
        state.select_font(font)?;
        // SAFETY: `TextMetricW` is a plain block of bytes that Windows
        // fills; zeroing it gives a well formed value for the fields that
        // the call below leaves untouched.
        let mut text_metrics: TextMetricW = unsafe { std::mem::zeroed() };
        // SAFETY: the device context is alive and the metrics are a
        // `TextMetricW` of the size Windows expects.
        if unsafe { GetTextMetricsW(state.dc, &mut text_metrics) } == 0 {
            return None;
        }
        let metrics = Metrics {
            height: text_metrics.height.max(1) as u32,
            ascent: text_metrics.ascent.max(0) as u32,
            descent: text_metrics.descent.max(0) as u32,
            internal_leading: text_metrics.internal_leading.max(0) as u32,
            external_leading: text_metrics.external_leading.max(0) as u32,
            ave_char_width: text_metrics.ave_char_width.max(1) as u32,
            max_char_width: text_metrics.max_char_width.max(1) as u32,
            weight: font.weight,
            italic: font.italic,
            underline: font.underline,
            strike_out: font.strike_out,
            charset: font.charset,
        };
        state.metrics.insert(font.clone(), metrics);
        Some(metrics)
    })
}

pub(crate) fn extent(text: &str, font: &Font) -> Option<(u32, u32)> {
    with_state(|state| {
        state.select_font(font)?;
        let utf16 = wide(text);
        let mut size = Size { cx: 0, cy: 0 };
        // SAFETY: the device context is alive, the text is a slice of the
        // UTF-16 of the word and `size` is a `Size` of two words.
        let ok = unsafe {
            GetTextExtentPoint32W(state.dc, utf16.as_ptr(), utf16.len() as i32, &mut size)
        };
        if ok == 0 {
            return None;
        }
        Some((size.cx.max(0) as u32, size.cy.max(0) as u32))
    })
}

pub(crate) fn render_line(text: &str, font: &Font) -> Option<GlyphMask> {
    if text.is_empty() {
        return None;
    }
    with_state(|state| {
        let font_metrics = {
            // SAFETY: `TextMetricW` is a plain block of bytes that Windows
            // fills; zeroing it gives a well formed value for the fields that
            // the call below leaves untouched.
            let mut text_metrics: TextMetricW = unsafe { std::mem::zeroed() };
            state.select_font(font)?;
            // SAFETY: the device context is alive and the metrics are a
            // `TextMetricW` of the size Windows expects.
            if unsafe { GetTextMetricsW(state.dc, &mut text_metrics) } == 0 {
                return None;
            }
            text_metrics
        };
        let utf16 = wide(text);
        let mut size = Size { cx: 0, cy: 0 };
        state.select_font(font)?;
        // SAFETY: the device context is alive, the text is a slice of the
        // UTF-16 of the word and `size` is a `Size` of two words.
        if unsafe {
            GetTextExtentPoint32W(state.dc, utf16.as_ptr(), utf16.len() as i32, &mut size)
        } == 0
        {
            return None;
        }
        let width = size.cx.max(0) as usize;
        let height = font_metrics.height.max(1) as usize;
        let canvas_width = width + LEFT_MARGIN * 2;
        let canvas_height = height + 2;
        if !state.ensure_canvas(canvas_width, canvas_height) {
            return None;
        }
        let handle = state.font(font)?;
        let canvas = state.canvas.as_ref()?;
        // SAFETY: the canvas holds a live device context and the font
        // handle comes from the state that owns it.
        unsafe {
            SelectObject(canvas.dc, handle);
            SetBkMode(canvas.dc, TRANSPARENT);
            SetTextColor(canvas.dc, 0x00FF_FFFF);
        }
        let stride = canvas.width * 4;
        for row in 0..canvas_height {
            let start = row * stride;
            // SAFETY: the canvas is at least `canvas_height` rows of
            // `canvas.width` pixels of four bytes, so the row that is
            // cleared lies inside the pixels of the bitmap.
            unsafe {
                std::ptr::write_bytes(canvas.bits.add(start), 0, canvas_width * 4);
            }
        }
        // SAFETY: the canvas holds a live device context and the text is a
        // slice of the UTF-16 of the word.
        let drawn = unsafe {
            TextOutW(
                canvas.dc,
                LEFT_MARGIN as i32,
                0,
                utf16.as_ptr(),
                utf16.len() as i32,
            )
        };
        if drawn == 0 {
            return None;
        }
        let mut alpha = vec![0u8; canvas_width * height];
        for row in 0..height {
            let source = row * stride;
            for col in 0..canvas_width {
                let at = source + col * 4;
                // SAFETY: the pixel lies inside the row of the canvas: the
                // rows are of `canvas.width` pixels of four bytes and the
                // canvas is at least `canvas_width` pixels wide.
                let pixel = unsafe {
                    [
                        *canvas.bits.add(at),
                        *canvas.bits.add(at + 1),
                        *canvas.bits.add(at + 2),
                    ]
                };
                alpha[row * canvas_width + col] = pixel[0].max(pixel[1]).max(pixel[2]);
            }
        }
        Some(GlyphMask {
            width: canvas_width as u32,
            height: height as u32,
            offset_x: -(LEFT_MARGIN as i32),
            alpha,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The structs handed to Windows must have the size Windows expects:
    /// a field in the wrong place writes past the end of the struct.
    #[test]
    fn the_windows_structs_have_the_size_of_windows() {
        assert_eq!(std::mem::size_of::<TextMetricW>(), 60);
        assert_eq!(std::mem::size_of::<LogFontW>(), 92);
        assert_eq!(std::mem::size_of::<BitmapInfo>(), 44);
    }
}
