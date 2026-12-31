//! The upscaling of the picture of the game in the window.
//!
//! The picture of the game is drawn on the CPU at 640x480, 800x600 or
//! 1024x768 and the window of the player is often wider: the launcher
//! doubles the picture with an edge-aware filter (Scale2x / EPX), so the
//! straight edges stay sharp and the diagonal ones become smooth instead
//! of a block of pixels or a blur. The GPU does the last scaling.

use eframe::egui;

/// Approximate perceptual brightness (`0..=255`) for contrast-preserving UI scaling.
fn luma(color: egui::Color32) -> i32 {
    (color.r() as i32 * 3 + color.g() as i32 * 4 + color.b() as i32) / 8
}

/// Minimum brightness gap treated as a crisp UI border or bitmap-font stroke.
const UI_CONTRAST_THRESHOLD: i32 = 110;

/// Doubles the picture, keeping the edges.
///
/// Every pixel of the picture gives four pixels. A pixel next to a
/// diagonal edge takes the colour of its neighbour on that edge; every
/// other pixel keeps its colour. High-contrast 1-pixel UI corners (menu
/// borders, bitmap text, tooltips) stay sharp instead of being rounded.
/// The size of the result is twice the size of the source on both sides.
pub fn edge_upscale(image: &egui::ColorImage) -> egui::ColorImage {
    let width = image.size[0];
    let height = image.size[1];
    let mut pixels = vec![egui::Color32::TRANSPARENT; width * height * 4];
    if width == 0 || height == 0 {
        return egui::ColorImage {
            size: [width * 2, height * 2],
            pixels,
        };
    }
    let source = &image.pixels;
    let at = |x: usize, y: usize| source[y * width + x];
    let clamped = |x: isize, y: isize| {
        let x = x.clamp(0, width as isize - 1) as usize;
        let y = y.clamp(0, height as isize - 1) as usize;
        source[y * width + x]
    };
    let row = width * 2;
    for y in 0..height {
        for x in 0..width {
            let e = at(x, y);
            let a = clamped(x as isize, y as isize - 1);
            let b = clamped(x as isize + 1, y as isize);
            let c = clamped(x as isize - 1, y as isize);
            let d = clamped(x as isize, y as isize + 1);
            let e_luma = luma(e);
            let smooth = |neighbor: egui::Color32| (luma(neighbor) - e_luma).abs() < UI_CONTRAST_THRESHOLD;
            let up_left = if c == a && c != d && a != b && smooth(a) { a } else { e };
            let up_right = if a == b && a != c && b != d && smooth(b) { b } else { e };
            let down_left = if d == c && d != b && c != a && smooth(c) { c } else { e };
            let down_right = if b == d && b != a && d != c && smooth(d) { d } else { e };
            let mut out = (y * 2) * row + x * 2;
            pixels[out] = up_left;
            pixels[out + 1] = up_right;
            out += row;
            pixels[out] = down_left;
            pixels[out + 1] = down_right;
        }
    }
    egui::ColorImage {
        size: [width * 2, height * 2],
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_of(size: [usize; 2], colours: &[u8]) -> egui::ColorImage {
        let pixels = colours
            .iter()
            .map(|value| egui::Color32::from_gray(*value))
            .collect();
        egui::ColorImage { size, pixels }
    }

    #[test]
    fn the_upscale_doubles_the_size() {
        let image = image_of([2, 2], &[0, 10, 20, 30]);
        let bigger = edge_upscale(&image);
        assert_eq!(bigger.size, [4, 4]);
        assert_eq!(bigger.pixels.len(), 16);
    }

    #[test]
    fn a_flat_colour_stays_flat() {
        let image = image_of([2, 2], &[7; 4]);
        let bigger = edge_upscale(&image);
        assert!(bigger.pixels.iter().all(|pixel| *pixel == egui::Color32::from_gray(7)));
    }

    #[test]
    fn a_diagonal_edge_is_smoothed() {
        // A A B
        // A B B
        // B B B
        let image = image_of([3, 3], &[0, 0, 9, 0, 9, 9, 9, 9, 9]);
        let bigger = edge_upscale(&image);
        assert_eq!(bigger.size, [6, 6]);
        // The up-left pixel of the B in the middle takes the A on its
        // diagonal: the staircase is filled instead of staying a block.
        assert_eq!(bigger.pixels[2 * 6 + 2], egui::Color32::from_gray(0));
    }

    #[test]
    fn high_contrast_ui_corner_stays_sharp() {
        // White bitmap-font / border corner on a dark menu background.
        let image = image_of(
            [3, 3],
            &[
                20, 20, 20,
                20, 240, 240,
                20, 240, 20,
            ],
        );
        let bigger = edge_upscale(&image);
        assert_eq!(bigger.pixels[2 * 6 + 2], egui::Color32::from_gray(240));
    }
}
