use super::*;
use std::path::{Path, PathBuf};

/// The file where the guest writes the picture of the screen.
pub(super) fn frame_path(data_dir: &Path) -> PathBuf {
    data_dir.join("frame.raw")
}

/// The file where the launcher writes what the player does.
pub(super) fn input_path(data_dir: &Path) -> PathBuf {
    data_dir.join("input.txt")
}

/// Reads the words of the game that the guest wrote down.
///
/// The guest paints the words in the surface of the game, which the
/// launcher then enlarges: the font of the game becomes a block of
/// pixels. The guest writes the words down instead, and the launcher
/// paints them at the size of the window, where the font is sharp.
pub(super) fn read_overlay(
    data_dir: &Path,
) -> Vec<(i32, i32, i32, u32, egui::Color32, String)> {
    let Ok(text) = std::fs::read_to_string(data_dir.join("overlay.txt")) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.splitn(8, ' ').collect();
            if fields.len() < 7 {
                return None;
            }
            // The width of the word came with the words of the game: the
            // words of an old run have none, and keep the size of the
            // font of the game.
            let (width, red, green, blue, word) = if fields.len() == 8 {
                (
                    fields[3].parse::<u32>().ok()?,
                    fields[4],
                    fields[5],
                    fields[6],
                    fields[7],
                )
            } else {
                (0, fields[3], fields[4], fields[5], fields[6])
            };
            let x = fields[0].parse::<i32>().ok()?;
            let y = fields[1].parse::<i32>().ok()?;
            let height = fields[2].parse::<i32>().ok()?;
            let red = red.parse::<u8>().ok()?;
            let green = green.parse::<u8>().ok()?;
            let blue = blue.parse::<u8>().ok()?;
            Some((
                x,
                y,
                height,
                width,
                egui::Color32::from_rgb(red, green, blue),
                word.to_string(),
            ))
        })
        .collect()
}

/// Reads the picture of the screen of the game and makes a texture of it.
///
/// The picture is written by the guest: a width, a height, a mode and then
/// the pixels: mode 2 is RGB565 little endian (two bytes each), mode 3 is
/// RGB bytes (three bytes each).
pub(super) fn decode_frame_pixels(
    width: usize,
    height: usize,
    mode: usize,
    pixels: &[u8],
) -> Option<egui::ColorImage> {
    if width == 0 || height == 0 {
        return None;
    }
    let count = width.checked_mul(height)?;
    let mut image = egui::ColorImage::new([width, height], egui::Color32::BLACK);
    match mode {
        2 => {
            if pixels.len() < count * 2 {
                return None;
            }
            for (pixel, chunk) in image
                .pixels
                .iter_mut()
                .zip(pixels[..count * 2].chunks_exact(2))
            {
                let value = u16::from_le_bytes([chunk[0], chunk[1]]) as u32;
                let r = ((value >> 11) & 0x1F) as u8;
                let g = ((value >> 5) & 0x3F) as u8;
                let b = (value & 0x1F) as u8;
                *pixel = egui::Color32::from_rgb(
                    (r << 3) | (r >> 2),
                    (g << 2) | (g >> 4),
                    (b << 3) | (b >> 2),
                );
            }
        }
        3 => {
            if pixels.len() < count * 3 {
                return None;
            }
            for (pixel, chunk) in image
                .pixels
                .iter_mut()
                .zip(pixels[..count * 3].chunks_exact(3))
            {
                *pixel = egui::Color32::from_rgb(chunk[0], chunk[1], chunk[2]);
            }
        }
        _ => return None,
    }
    Some(image)
}

pub(super) fn load_frame(data_dir: &Path) -> Option<(egui::ColorImage, (usize, usize))> {
    let data = std::fs::read(frame_path(data_dir)).ok()?;
    if data.len() < 12 {
        return None;
    }
    let width = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let height = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let mode = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    let image = decode_frame_pixels(width, height, mode, &data[12..])?;
    Some((image, (width, height)))
}

/// The stamp of the frame file, to skip reading it when the guest did not
/// draw a new one.
pub(super) fn frame_stamp(data_dir: &Path) -> Option<(std::time::SystemTime, u64)> {
    let metadata = std::fs::metadata(frame_path(data_dir)).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Convert a window-space click to guest pixels, including letterbox and DPI scaling.
pub(super) fn mouse_command(pressed: bool, number: usize, pos: egui::Pos2, rect: egui::Rect, size: (usize, usize)) -> String {
    let relative = pos - rect.min;
    let x = (relative.x * size.0 as f32 / rect.width()).floor() as i32;
    let y = (relative.y * size.1 as f32 / rect.height()).floor() as i32;
    let x = x.clamp(0, size.0 as i32 - 1);
    let y = y.clamp(0, size.1 as i32 - 1);
    let action = if pressed { "d" } else { "u" };
    format!("{action} {number} {x} {y}\n")
}

/// The rectangle of the game picture inside an area.
/// `stretch` fills the area as far as the shape of the picture allows and
/// the sides of the area take the colour of the frame of the game; `fit`
/// and `original` preserve the aspect ratio (fullscreen upgrades
/// `original`).
pub(super) fn game_rect(
    area: egui::Rect,
    size: (usize, usize),
    mode: &str,
    fullscreen: bool,
) -> (egui::Rect, f32) {
    if size.0 == 0 || size.1 == 0 || area.width() <= 0.0 || area.height() <= 0.0 {
        return (area, 1.0);
    }
    let fit = (area.width() / size.0 as f32).min(area.height() / size.1 as f32);
    if mode == "stretch" {
        // The picture of the game of 1999 has no 16:9 of its own: a
        // stretched picture bends its frame and its interface. The picture
        // keeps its shape here and the sides of the window take the colour
        // of the frame of the game.
        let scale = fit.max(0.0001);
        let rect = egui::Rect::from_center_size(
            area.center(),
            egui::vec2(size.0 as f32 * scale, size.1 as f32 * scale),
        );
        return (rect, scale);
    }
    let scale = if fullscreen || mode == "fit" { fit } else { fit.min(1.0) };
    let rect = egui::Rect::from_center_size(
        area.center(),
        egui::vec2(size.0 as f32 * scale, size.1 as f32 * scale),
    );
    (rect, scale.max(0.0001))
}

/// The colour of the frame of the game, taken from the edge of the picture.
///
/// The sides of a wide screen take it, so that the window has no black
/// band and no bent picture.
pub(super) fn edge_colour(image: &egui::ColorImage) -> egui::Color32 {
    if image.pixels.is_empty() || image.size[0] == 0 || image.size[1] == 0 {
        return egui::Color32::BLACK;
    }
    let row = image.size[1] / 2;
    let index = (row * image.size[0]).min(image.pixels.len() - 1);
    image.pixels[index]
}

#[cfg(test)]
fn send_game_button(
    game: egui::Rect, options: egui::Rect, options_open: bool,
    position: egui::Pos2, pressed: bool, already_down: bool,
) -> bool {
    send_game_button_in(game, &[options], options_open, position, pressed, already_down)
}

pub(super) fn send_game_button_in(
    game: egui::Rect, controls: &[egui::Rect], options_open: bool,
    position: egui::Pos2, pressed: bool, already_down: bool,
) -> bool {
    if pressed {
        !options_open
            && game.contains(position)
            && !controls.iter().any(|control| control.contains(position))
    } else {
        already_down
    }
}

impl Launcher {
    /// Writes what the player does in the file the guest reads.
    pub(super) fn write_input(&self, line: &str) {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(input_path(&self.data_dir))
        {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_reads_sixteen_bit_frames_and_keeps_the_pixels() {
        let dir = std::env::temp_dir().join(format!(
            "trivarda-frame-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut file = Vec::new();
        file.extend_from_slice(&2u32.to_le_bytes());
        file.extend_from_slice(&1u32.to_le_bytes());
        file.extend_from_slice(&2u32.to_le_bytes());
        file.extend_from_slice(&0xF800u16.to_le_bytes());
        file.extend_from_slice(&0x07E0u16.to_le_bytes());
        std::fs::write(frame_path(&dir), &file).unwrap();
        let (image, size) = load_frame(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(size, (2, 1));
        assert_eq!(image.pixels[0], egui::Color32::from_rgb(255, 0, 0));
        assert_eq!(image.pixels[1], egui::Color32::from_rgb(0, 255, 0));
    }

    #[test]
    fn the_launcher_reads_shared_memory_frames_and_skips_unchanged_sequence() {
        let name = format!("trivarda-launcher-shm-{}", std::process::id());
        let reader = s3_runtime::frame_shm::FrameShm::create(&name).expect("create shm");
        let mut writer = s3_runtime::frame_shm::FrameShm::open(&name).expect("open shm");
        let mut raw = Vec::new();
        raw.extend_from_slice(&0xF800u16.to_le_bytes());
        raw.extend_from_slice(&0x07E0u16.to_le_bytes());
        assert!(writer.write_rgb565_rows(2, 1, 4, &raw));
        let mut buf = Vec::new();
        let (seq, width, height, mode) = reader.read_copy(0, &mut buf).expect("read shm");
        let image = decode_frame_pixels(width as usize, height as usize, mode as usize, &buf)
            .expect("decode rgb565");
        assert_eq!((width, height), (2, 1));
        assert_eq!(image.pixels[0], egui::Color32::from_rgb(255, 0, 0));
        assert_eq!(image.pixels[1], egui::Color32::from_rgb(0, 255, 0));
        assert!(reader.read_copy(seq, &mut buf).is_none());
    }

    #[test]
    fn in_game_options_capture_clicks_without_stranding_guest_buttons() {
        let game = egui::Rect::from_min_size(egui::pos2(16.0, 48.0), egui::vec2(800.0, 600.0));
        let options = egui::Rect::from_min_size(egui::pos2(300.0, 300.0), egui::vec2(80.0, 24.0));
        let point = options.center();
        assert!(game.contains(point));
        assert!(!send_game_button(game, options, false, point, true, false));
        assert!(!send_game_button(game, options, true, game.center(), true, false));
        assert!(send_game_button(game, options, false, game.center(), true, false));
        assert!(send_game_button(game, options, true, point, false, true));
        assert!(!send_game_button(game, options, true, point, false, false));
    }

    #[test]
    fn click_packet_includes_scaled_game_coordinates() {
        let rect = egui::Rect::from_min_size(egui::pos2(20.0, 60.0), egui::vec2(400.0, 300.0));
        assert_eq!(mouse_command(true, 1, egui::pos2(103.0, 77.0), rect, (800, 600)), "d 1 166 34\n");
        assert_eq!(mouse_command(false, 1, egui::pos2(421.0, 400.0), rect, (800, 600)), "u 1 799 599\n");
    }

    #[test]
    fn fullscreen_and_fit_scale_the_picture_without_distorting_it() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        let (full, scale) = game_rect(screen, (640, 480), "original", true);
        assert!(scale > 1.0, "fullscreen scales up even when original is configured");
        assert!((full.width() / full.height() - 4.0 / 3.0).abs() < 0.001);
        assert!((full.height() - 1080.0).abs() < 0.01);
        assert!((full.center() - screen.center()).length() < 0.01);

        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 680.0));
        let (original, original_scale) = game_rect(window, (640, 480), "original", false);
        assert!((original_scale - 1.0).abs() < 0.001, "original never scales up in a window");
        assert!((original.width() - 640.0).abs() < 0.01);
        let (fit, fit_scale) = game_rect(window, (640, 480), "fit", false);
        assert!(fit_scale > 1.0);
        assert!((fit.height() - 680.0).abs() < 0.01);
        assert!((fit.width() / fit.height() - 4.0 / 3.0).abs() < 0.001);
        assert!((fit.center() - window.center()).length() < 0.01);
    }
}
