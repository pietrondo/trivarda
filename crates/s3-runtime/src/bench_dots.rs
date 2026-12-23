//! Coloured placement dots of a building mode on the game screen.

/// Finds the leftmost dot of the chosen colour in the rectangle, or the
/// dot nearest to `near` when it is given.
///
/// A dot is a small connected group of pixels whose channels are within
/// `tolerance` of `rgb`; the returned point is its centre in screen pixels.
pub fn find(
    width: u32,
    height: u32,
    pixels: &[u8],
    region: [i32; 4],
    rgb: [u8; 3],
    tolerance: i16,
    near: Option<(i32, i32)>,
) -> Option<(i32, i32)> {
    let (w, h) = (width as i32, height as i32);
    if w <= 0 || h <= 0 || pixels.len() != (w * h * 3) as usize {
        return None;
    }
    let x0 = region[0].clamp(0, w);
    let x1 = region[2].clamp(0, w);
    let y0 = region[1].clamp(0, h);
    let y1 = region[3].clamp(0, h);
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let matches = |x: i32, y: i32| -> bool {
        let i = ((y * w + x) * 3) as usize;
        (i16::from(pixels[i]) - i16::from(rgb[0])).abs() <= tolerance
            && (i16::from(pixels[i + 1]) - i16::from(rgb[1])).abs() <= tolerance
            && (i16::from(pixels[i + 2]) - i16::from(rgb[2])).abs() <= tolerance
    };
    let mut seen = vec![false; (w * h) as usize];
    let mut best: Option<(i32, i32)> = None;
    for y in y0..y1 {
        for x in x0..x1 {
            let index = (y * w + x) as usize;
            if seen[index] || !matches(x, y) {
                continue;
            }
            let mut stack = vec![(x, y)];
            seen[index] = true;
            let mut sum = (0i64, 0i64, 0i64);
            while let Some((cx, cy)) = stack.pop() {
                sum.0 += i64::from(cx);
                sum.1 += i64::from(cy);
                sum.2 += 1;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx < x0 || nx >= x1 || ny < y0 || ny >= y1 {
                        continue;
                    }
                    let ni = (ny * w + nx) as usize;
                    if !seen[ni] && matches(nx, ny) {
                        seen[ni] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            if (2..=80).contains(&sum.2) {
                let mx = (sum.0 / sum.2) as i32;
                let my = (sum.1 / sum.2) as i32;
                let better = match (near, best) {
                    (Some((nx, ny)), Some((bx, by))) => {
                        (mx - nx).pow(2) + (my - ny).pow(2)
                            < (bx - nx).pow(2) + (by - ny).pow(2)
                    }
                    (Some(_), None) => true,
                    (None, Some((bx, by))) => (mx, my) < (bx, by),
                    (None, None) => true,
                };
                if better {
                    best = Some((mx, my));
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn finds_the_leftmost_dot_of_that_colour() {
        let (w, h) = (20u32, 12u32);
        let mut pixels = vec![10u8; (w * h * 3) as usize];
        for (x, y) in [(14usize, 4usize), (15, 4), (14, 5), (15, 5), (6, 7), (7, 7), (6, 8), (7, 8)] {
            let i = (y * w as usize + x) * 3;
            pixels[i..i + 3].copy_from_slice(&[56, 252, 136]);
        }
        assert_eq!(
            find(w, h, &pixels, [0, 0, 20, 12], [56, 252, 136], 12, None),
            Some((6, 7))
        );
        assert_eq!(
            find(w, h, &pixels, [10, 0, 20, 12], [56, 252, 136], 12, None),
            Some((14, 4))
        );
        assert_eq!(
            find(w, h, &pixels, [0, 0, 20, 12], [248, 224, 120], 12, None),
            None
        );
        assert_eq!(
            find(w, h, &pixels, [0, 0, 20, 12], [56, 252, 136], 12, Some((14, 4))),
            Some((14, 4))
        );
        assert_eq!(
            find(w, h, &pixels, [0, 0, 20, 12], [56, 252, 136], 12, Some((6, 7))),
            Some((6, 7))
        );
    }
}
