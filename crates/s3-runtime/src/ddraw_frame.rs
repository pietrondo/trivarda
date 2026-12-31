//! The picture of the game: the frame that is shown and the file it goes
//! to.

use super::*;
/// What the surface is.
pub(super) fn get_surface_desc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let surface = match surface_of(cpu, args[0]) {
        Some(surface) => surface,
        None => return finish(cpu, S_NOT_IMPLEMENTED, continuation),
    };
    if args[1] != 0 {
        write_desc(
            cpu,
            args[1],
            surface.width,
            surface.height,
            surface.bpp,
            surface.pitch,
            caps_of(&surface),
        );
        cpu.mem.write_u32(args[1] + 36, surface.address);
    }
    finish(cpu, S_OK, continuation)
}

/// The surface a guest address stands for.
pub(super) fn surface_of(cpu: &Cpu, object: u32) -> Option<Surface> {
    if object == 0 {
        return None;
    }
    let number = cpu.mem.read_u32(object + 4);
    cpu.ddraw.surfaces.get(number as usize).cloned()
}

/// A rectangle of the game: left, top, right, bottom.
pub(super) fn read_rect(cpu: &Cpu, pointer: u32) -> Option<(u32, u32, u32, u32)> {
    if pointer == 0 {
        return None;
    }
    Some((
        (cpu.mem.read_u32(pointer) as i32).max(0) as u32,
        (cpu.mem.read_u32(pointer + 4) as i32).max(0) as u32,
        (cpu.mem.read_u32(pointer + 8) as i32).max(0) as u32,
        (cpu.mem.read_u32(pointer + 12) as i32).max(0) as u32,
    ))
}

/// Copies or scales pixels from `source` to `target`, optionally skipping
/// the pixels of the colour `src_key`.
pub(super) fn blit_surface(
    cpu: &mut Cpu,
    source: &Surface,
    target: &Surface,
    source_rect: Option<(u32, u32, u32, u32)>,
    target_rect: Option<(u32, u32, u32, u32)>,
    src_key: Option<u32>,
) {
    let bytes = source.bpp / 8;
    if bytes == 0 || source.bpp != target.bpp {
        return;
    }
    let (sl, st, sr, sb) = source_rect.unwrap_or((0, 0, source.width, source.height));
    let (tl, tt, tr, tb) = target_rect.unwrap_or((0, 0, target.width, target.height));
    let sl = sl.min(source.width);
    let st = st.min(source.height);
    let sw = sr.min(source.width).saturating_sub(sl);
    let sh = sb.min(source.height).saturating_sub(st);
    let tl = tl.min(target.width);
    let tt = tt.min(target.height);
    let tw = tr.min(target.width).saturating_sub(tl);
    let th = tb.min(target.height).saturating_sub(tt);
    if sw == 0 || sh == 0 || tw == 0 || th == 0 {
        return;
    }
    if src_key.is_none() && sw == tw && sh == th {
        copy_surface(cpu, source, target, source_rect, target_rect);
        return;
    }
    let read_pixel = |cpu: &Cpu, addr: u32| -> u32 {
        match bytes {
            2 => cpu.mem.read_u16(addr) as u32,
            4 => cpu.mem.read_u32(addr),
            _ => cpu.mem.read_u8(addr) as u32,
        }
    };
    for dy in 0..th {
        let sy = st + (dy as u64 * sh as u64 / th as u64) as u32;
        for dx in 0..tw {
            let sx = sl + (dx as u64 * sw as u64 / tw as u64) as u32;
            let from = source.address + sy * source.pitch + sx * bytes;
            let pixel = read_pixel(cpu, from);
            if let Some(key) = src_key {
                if pixel == key {
                    continue;
                }
            }
            let to = target.address + (tt + dy) * target.pitch + (tl + dx) * bytes;
            match bytes {
                2 => cpu.mem.write_u16(to, pixel as u16),
                4 => cpu.mem.write_u32(to, pixel),
                _ => cpu.mem.write_u8(to, pixel as u8),
            }
        }
    }
}

/// Copies the pixels of a surface on another one.
pub(super) fn copy_surface(
    cpu: &mut Cpu,
    source: &Surface,
    target: &Surface,
    source_rect: Option<(u32, u32, u32, u32)>,
    target_rect: Option<(u32, u32, u32, u32)>,
) {
    let bytes = source.bpp / 8;
    // Do not reinterpret a different pixel format as our row stride.
    if bytes == 0 || source.bpp != target.bpp {
        return;
    }
    let (source_left, source_top, source_right, source_bottom) =
        source_rect.unwrap_or((0, 0, source.width, source.height));
    let (target_left, target_top, target_right, target_bottom) =
        target_rect.unwrap_or((0, 0, target.width, target.height));
    let width = source_right
        .min(source.width)
        .saturating_sub(source_left)
        .min(target_right.min(target.width).saturating_sub(target_left));
    let height = source_bottom
        .min(source.height)
        .saturating_sub(source_top)
        .min(target_bottom.min(target.height).saturating_sub(target_top));
    if width == 0 || height == 0 {
        return;
    }
    let row_bytes = width as usize * bytes as usize;
    if source_left == 0
        && target_left == 0
        && row_bytes == source.pitch as usize
        && source.pitch == target.pitch
    {
        let from = source.address + source_top * source.pitch;
        let to = target.address + target_top * target.pitch;
        cpu.mem.copy_bytes(from, to, row_bytes * height as usize);
        return;
    }
    for row in 0..height {
        let from =
            source.address + (source_top + row) * source.pitch + source_left * bytes;
        let to = target.address + (target_top + row) * target.pitch + target_left * bytes;
        cpu.mem.copy_bytes(from, to, row_bytes);
    }
}

/// Copies the raw packed pixels of the primary surface into `out`, reusing its allocation.
pub(crate) fn primary_raw_copy(cpu: &Cpu, out: &mut Vec<u8>) -> Option<(u32, u32, u32)> {
    let surface = cpu.ddraw.primary()?;
    if surface.width == 0 || surface.height == 0 {
        return None;
    }
    let bytes = surface.bpp / 8;
    if bytes == 0 {
        return None;
    }
    let row_bytes = (surface.width as usize).checked_mul(bytes as usize)?;
    let total = row_bytes.checked_mul(surface.height as usize)?;
    let needed = (surface.pitch as usize).checked_mul(surface.height as usize)?;
    if surface.pitch as usize >= row_bytes && cpu.mem.is_readable(surface.address, needed) {
        let source = cpu.mem.bytes(surface.address, needed);
        out.clear();
        if surface.pitch as usize == row_bytes {
            out.extend_from_slice(&source[..total]);
        } else {
            out.reserve(total);
            for row in 0..surface.height as usize {
                let start = row * surface.pitch as usize;
                out.extend_from_slice(&source[start..start + row_bytes]);
            }
        }
        white_markers_in(out.as_mut_slice());
        return Some((surface.width, surface.height, surface.bpp));
    }
    None
}

/// Converts tightly packed raw primary-surface pixels into RGB24 bytes.
pub(crate) fn raw_to_rgb24(width: u32, height: u32, bpp: u32, raw: &[u8]) -> Vec<u8> {
    let bytes = (bpp / 8) as usize;
    let count = width as usize * height as usize;
    if bytes == 0 || raw.len() < count * bytes {
        return Vec::new();
    }
    let mut picture = Vec::with_capacity(count * 3);
    for chunk in raw[..count * bytes].chunks_exact(bytes) {
        let (red, green, blue) = match bytes {
            2 => {
                let colour = u16::from_le_bytes([chunk[0], chunk[1]]) as u32;
                (
                    ((colour >> 11) & 0x1F) << 3,
                    ((colour >> 5) & 0x3F) << 2,
                    (colour & 0x1F) << 3,
                )
            }
            4 => {
                let colour = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                (
                    (colour >> 16) & 0xFF,
                    (colour >> 8) & 0xFF,
                    colour & 0xFF,
                )
            }
            _ => (chunk[0] as u32, chunk[0] as u32, chunk[0] as u32),
        };
        picture.push(red as u8);
        picture.push(green as u8);
        picture.push(blue as u8);
    }
    picture
}

/// The pixels of the screen: three bytes of colour for every pixel.
pub fn primary_picture(cpu: &Cpu) -> Option<(u32, u32, Vec<u8>)> {
    let surface = cpu.ddraw.primary()?.clone();
    if surface.width == 0 || surface.height == 0 {
        return None;
    }
    let bytes = surface.bpp / 8;
    if bytes == 0 {
        return None;
    }
    let needed = surface.pitch as u64 * surface.height as u64;
    if needed > usize::MAX as u64 || !cpu.mem.is_readable(surface.address, needed as usize) {
        return None;
    }
    let source = cpu.mem.bytes(surface.address, needed as usize);
    let mut picture = Vec::with_capacity((surface.width * surface.height * 3) as usize);
    for row in 0..surface.height {
        let row_start = (row * surface.pitch) as usize;
        for column in 0..surface.width {
            let at = row_start + (column * bytes) as usize;
            let colour = match bytes {
                2 => u16::from_le_bytes([source[at], source[at + 1]]) as u32,
                4 => u32::from_le_bytes([
                    source[at],
                    source[at + 1],
                    source[at + 2],
                    source[at + 3],
                ]),
                _ => source[at] as u32,
            };
            let (red, green, blue) = match bytes {
                2 => (
                    ((colour >> 11) & 0x1F) << 3,
                    ((colour >> 5) & 0x3F) << 2,
                    (colour & 0x1F) << 3,
                ),
                4 => (
                    (colour >> 16) & 0xFF,
                    (colour >> 8) & 0xFF,
                    colour & 0xFF,
                ),
                _ => (colour, colour, colour),
            };
            picture.push(red as u8);
            picture.push(green as u8);
            picture.push(blue as u8);
        }
    }
    Some((surface.width, surface.height, picture))
}

/// How long the picture of the screen is kept before it is written
/// again.
pub(super) const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// The white of the art of the game.
const WHITE: u16 = 0xFFFD;

/// Tells if the colour is one of the sprite of the marker of a building
/// place.
///
/// The sixteen colours of that sprite belong to it alone: no other picture
/// of the game has them.
fn is_marker_colour(value: u16) -> bool {
    matches!(value,
        0x87D6 | 0x7FF6 | 0x4FF2 | 0x3FB0 | 0x8FF7 | 0x77F5 | 0x3FF1 | 0x1FEF
        | 0x47F1 | 0x37F0 | 0x0FED | 0x072B | 0x1E4A | 0x06EB | 0x062A | 0x04C7)
}

/// Draws the markers of the building places in white, as the game of 1998
/// did: the guest draws them with the green sprite of its own art.
fn white_markers(cpu: &mut Cpu) {
    let Some(surface) = cpu.ddraw.primary().cloned() else {
        return;
    };
    if surface.bpp != 16 {
        return;
    }
    for row in 0..surface.height {
        let start = surface.address + row * surface.pitch;
        for column in 0..surface.width {
            let at = start + column * 2;
            if is_marker_colour(cpu.mem.read_u16(at)) {
                cpu.mem.write_u16(at, WHITE);
            }
        }
    }
}

/// Puts the markers of a copy of the screen in white: the memory of the
/// guest keeps its own colours, so the game still finds them.
fn white_markers_in(raw: &mut [u8]) {
    for word in raw.chunks_exact_mut(2) {
        let value = u16::from_le_bytes([word[0], word[1]]);
        if is_marker_colour(value) {
            word.copy_from_slice(&WHITE.to_le_bytes());
        }
    }
}

/// Writes the picture of the screen, if the last one is old enough.
///
/// The copy of the whole screen is the most expensive work of the runtime
/// and the game draws the world with many blits: the picture is written
/// once per frame, not at every blit.
pub(super) fn dump_frame(cpu: &mut Cpu) {
    if crate::bench::active() {
        // The bench counts the frames the game draws.
        crate::bench::frame_presented(cpu);
    }
    if let Some(last) = cpu.ddraw.last_dump {
        if last.elapsed() < FRAME_INTERVAL {
            return;
        }
    }
    dump_picture(cpu);
}

/// Writes the picture of the screen now.
///
/// The game gives control back when it has drawn its frame: that is the
/// moment the picture of the screen is whole.
pub(crate) fn dump_picture(cpu: &mut Cpu) {
    // The button of the launcher is part of the picture of the game.
    draw_launcher_button(cpu);
    write_overlay(cpu);
    if crate::bench::active() {
        // The bench keeps the picture only for the screenshots.
        if cpu
            .ddraw
            .last_dump
            .map_or(true, |last| last.elapsed() >= FRAME_INTERVAL)
        {
            cpu.ddraw.last_dump = Some(Instant::now());
            crate::bench::keep_picture(cpu);
        }
        restore_pixels(cpu);
        return;
    }
    cpu.ddraw.last_dump = Some(Instant::now());
    write_picture(cpu);
    // The button of the launcher is not part of the picture of the game:
    // the game finds its own pixels again.
    restore_pixels(cpu);
}

/// Writes the picture of the screen, if the last one is old enough.
///
/// The guest gives control back many times a second: the picture of the
/// screen is written once per frame, not at every yield.
pub(crate) fn dump_picture_if_due(cpu: &mut Cpu) {
    if cpu
        .ddraw
        .last_dump
        .map_or(false, |last| last.elapsed() < FRAME_INTERVAL)
    {
        return;
    }
    dump_picture(cpu);
}

/// Writes the words of the game for the launcher, which paints them
/// at the size of the window.
///
/// The file is written again only when the words change: the launcher
/// reads it with the picture.
pub(super) fn write_overlay(cpu: &mut Cpu) {
    if !cpu.ddraw.overlay_on {
        return;
    }
    let text = overlay_text(cpu);
    if cpu.ddraw.overlay_text == text {
        // The same words as the last time: the file is already right.
        return;
    }
    let Some(folder) = crate::data_dir() else {
        return;
    };
    let path = folder.join("overlay.txt");
    let temp = folder.join("overlay.tmp");
    // The file is written and then renamed: the launcher never reads
    // half of it.
    if std::fs::write(&temp, &text).is_ok() {
        if std::fs::rename(&temp, &path).is_ok() {
            cpu.ddraw.overlay_text = text;
            return;
        }
    }
    // The rename failed, the launcher was reading the file: write it in
    // place and try again the next time the words change.
    if std::fs::write(&path, &text).is_ok() {
        cpu.ddraw.overlay_text = text;
    }
}



/// Writes the picture of the screen to the file the launcher shows.
///
/// The live picture is written as the raw pixels of the screen (mode 2:
/// RGB565 rows, mode 3: RGB bytes), so the guest only copies it and the
/// launcher expands it for the GPU texture.
pub(super) fn write_picture(cpu: &mut Cpu) {
    // The markers of the building places are white, as in the game of 1998.
    white_markers(cpu);
    if cpu.ddraw.frame_shm.is_some() {
        let Some(surface) = cpu.ddraw.primary().cloned() else {
            return;
        };
        let bytes = surface.bpp / 8;
        if bytes == 2 {
            let Some(needed) = (surface.pitch as usize).checked_mul(surface.height as usize) else {
                return;
            };
            if !cpu.mem.is_readable(surface.address, needed) {
                return;
            }
            if let Some(shm) = cpu.ddraw.frame_shm.as_mut() {
                let source = cpu.mem.bytes(surface.address, needed);
                shm.write_rgb565_rows(
                    surface.width,
                    surface.height,
                    surface.pitch as usize,
                    source,
                );
            }
            return;
        }
        let Some((width, height, picture)) = primary_picture(cpu) else {
            return;
        };
        if let Some(shm) = cpu.ddraw.frame_shm.as_mut() {
            shm.write_rgb24(width, height, &picture);
        }
        return;
    }
    let Some(path) = cpu.ddraw.frame_path.clone() else {
        return;
    };
    let Some(surface) = cpu.ddraw.primary().cloned() else {
        return;
    };
    let bytes = surface.bpp / 8;
    if bytes == 2 {
        let Some(needed) = (surface.pitch as usize).checked_mul(surface.height as usize) else {
            return;
        };
        if needed as u64 > usize::MAX as u64 || !cpu.mem.is_readable(surface.address, needed) {
            return;
        }
        let source = cpu.mem.bytes(surface.address, needed);
        let row_bytes = surface.width as usize * 2;
        let mut file = Vec::with_capacity(12 + row_bytes * surface.height as usize);
        file.extend_from_slice(&surface.width.to_le_bytes());
        file.extend_from_slice(&surface.height.to_le_bytes());
        file.extend_from_slice(&2u32.to_le_bytes());
        for row in 0..surface.height as usize {
            let start = row * surface.pitch as usize;
            file.extend_from_slice(&source[start..start + row_bytes]);
        }
        let _ = std::fs::write(path, file);
        return;
    }
    let Some((width, height, picture)) = primary_picture(cpu) else {
        return;
    };
    let mut file = Vec::with_capacity(picture.len() + 12);
    file.extend_from_slice(&width.to_le_bytes());
    file.extend_from_slice(&height.to_le_bytes());
    file.extend_from_slice(&3u32.to_le_bytes());
    file.extend_from_slice(&picture);
    let _ = std::fs::write(path, file);
}

/// Builds the table of an object: it points to the functions of the

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_file_keeps_the_sixteen_bit_pixels() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 2;
        cpu.ddraw.height = 2;
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();
        cpu.mem.write_u16(surface.address, 0xF800);
        cpu.mem.write_u16(surface.address + 2, 0x07E0);
        cpu.mem.write_u16(surface.address + surface.pitch, 0x001F);
        let path = std::env::temp_dir().join(format!("trivarda-frame-{}.raw", std::process::id()));
        cpu.ddraw.frame_path = Some(path.clone());
        dump_frame(&mut cpu);
        let data = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(&data[0..4], &2u32.to_le_bytes());
        assert_eq!(&data[4..8], &2u32.to_le_bytes());
        assert_eq!(&data[8..12], &2u32.to_le_bytes());
        assert_eq!(&data[12..14], &0xF800u16.to_le_bytes());
        assert_eq!(&data[14..16], &0x07E0u16.to_le_bytes());
        assert_eq!(&data[16..18], &0x001Fu16.to_le_bytes());
        assert_eq!(data.len(), 12 + 8);
    }


    #[test]
    fn fast_copy_honours_the_destination_without_wrapping_scanlines() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 4;
        cpu.ddraw.height = 3;
        let target = create_surface_of(&mut cpu, 0);
        let picture = create_surface_of(&mut cpu, 0);
        let surface = surface_of(&cpu, target).unwrap();
        let drawn = surface_of(&cpu, picture).unwrap();
        cpu.mem.write_u16(drawn.address, 0x2468);
        cpu.mem.write_u16(drawn.address + 2, 0x5555);
        let rect = 0x0041_5000;
        cpu.mem.write_u32(rect + 8, 2);
        cpu.mem.write_u32(rect + 12, 1);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0, rect, picture, 1, 3, target] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(blt_fast(&mut cpu), 0x0040_0001);
        assert_eq!(cpu.mem.read_u16(surface.address), 0);
        assert_eq!(
            cpu.mem.read_u16(surface.address + surface.pitch + 6),
            0x2468
        );
        assert_eq!(cpu.mem.read_u16(surface.address + surface.pitch * 2), 0);
    }


    #[test]
    fn the_markers_of_the_buildings_are_white() {
        // The guest draws the marker of a building place with its own
        // green sprite; the game of 1998 showed it in white.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 4;
        cpu.ddraw.height = 2;
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();
        cpu.mem.write_u16(surface.address, 0x3FF1);
        cpu.mem.write_u16(surface.address + 2, 0x07E0);
        // The copy of the screen has the marker in white.
        let mut copy = Vec::new();
        assert!(primary_raw_copy(&cpu, &mut copy).is_some());
        assert_eq!(u16::from_le_bytes([copy[0], copy[1]]), WHITE);
        // The memory of the guest keeps its own colours.
        assert_eq!(cpu.mem.read_u16(surface.address), 0x3FF1);
        // The screen of the game has the marker in white.
        white_markers(&mut cpu);
        assert_eq!(cpu.mem.read_u16(surface.address), WHITE);
        assert_eq!(cpu.mem.read_u16(surface.address + 2), 0x07E0);
    }

    #[test]
    fn dump_frame_prefers_shared_memory_over_file() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 2;
        cpu.ddraw.height = 2;
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();
        cpu.mem.write_u16(surface.address, 0xF800);
        cpu.mem.write_u16(surface.address + 2, 0x07E0);
        cpu.mem.write_u16(surface.address + surface.pitch, 0x001F);
        cpu.mem.write_u16(surface.address + surface.pitch + 2, 0xFFFF);
        let name = format!("trivarda-ddraw-shm-{}", std::process::id());
        let reader = crate::frame_shm::FrameShm::create(&name).expect("create shm");
        cpu.ddraw.frame_shm = Some(crate::frame_shm::FrameShm::open(&name).expect("open shm"));
        let path = std::env::temp_dir().join(format!(
            "trivarda-unused-frame-{}.raw",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        cpu.ddraw.frame_path = Some(path.clone());
        dump_frame(&mut cpu);
        assert!(!path.exists(), "shared memory path must skip frame.raw");
        let mut buf = Vec::new();
        let (seq, w, h, mode) = reader.read_copy(0, &mut buf).expect("read shm frame");
        assert!(seq > 0);
        assert_eq!((w, h, mode), (2, 2, crate::frame_shm::MODE_RGB565));
        assert_eq!(&buf[0..2], &0xF800u16.to_le_bytes());
        assert_eq!(&buf[2..4], &0x07E0u16.to_le_bytes());
        assert_eq!(&buf[4..6], &0x001Fu16.to_le_bytes());
        assert_eq!(&buf[6..8], &0xFFFFu16.to_le_bytes());
    }


}


