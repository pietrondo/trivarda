//! The upscaling of the picture of the game in the window.
//!
//! The picture of the game is drawn on the CPU at 640x480, 800x600 or
//! 1024x768 and the window of the player is often wider: the launcher
//! doubles the picture with an edge-aware filter (Scale2x / EPX), so the
//! straight edges stay sharp and the diagonal ones become smooth instead
//! of a block of pixels or a blur. The GPU does the last scaling.

use eframe::egui;

/// Doubles the picture, keeping the edges.
///
/// Every pixel of the picture gives four pixels. A pixel next to a
/// diagonal edge takes the colour of its neighbour on that edge; every
/// other pixel keeps its colour. The size of the result is twice the
/// size of the source on both sides.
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
            let up_left = if c == a && c != d && a != b { a } else { e };
            let up_right = if a == b && a != c && b != d { b } else { e };
            let down_left = if d == c && d != b && c != a { c } else { e };
            let down_right = if b == d && b != a && d != c { d } else { e };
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
}
