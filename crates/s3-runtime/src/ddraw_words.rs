//! The words of the game: the ones the guest writes down and the
//! launcher paints at the size of the window.
//!
//! The game writes its words in the surface it draws in and copies that
//! surface on the screen: the words of the screen are the words of the
//! surface that is on it.

use super::*;

impl Ddraw {
    /// Writes a word of the game down on a surface, for the launcher,
    /// which paints it at the size of the window. The same word drawn
    /// again takes the place of the old one.
    pub fn push_word(&mut self, surface: u32, word: OverlayText) {
        let words = self.words.entry(surface).or_default();
        words.retain(|old| {
            (old.x - word.x).abs() > WORD_NEAR || (old.y - word.y).abs() > WORD_NEAR
        });
        words.push(word);
    }

    /// The words that are on the screen: the ones of the primary.
    pub fn screen_words(&self) -> &[OverlayText] {
        let address = self.surfaces.iter().find(|s| s.primary).map(|s| s.address);
        match address.and_then(|address| self.words.get(&address)) {
            Some(words) => words,
            None => &[],
        }
    }
}

/// The words that were on the painted pixels are gone with them.
pub(super) fn erase_words(
    cpu: &mut Cpu,
    surface: &Surface,
    rect: Option<(u32, u32, u32, u32)>,
) {
    let Some(words) = cpu.ddraw.words.get_mut(&surface.address) else {
        return;
    };
    let (left, top, right, bottom) = rect.unwrap_or((0, 0, surface.width, surface.height));
    let left = left.min(surface.width);
    let top = top.min(surface.height);
    let right = right.min(surface.width);
    let bottom = bottom.min(surface.height);
    words.retain(|word| {
        let x = word.x as u32;
        let y = word.y as u32;
        !(x >= left && x < right && y >= top && y < bottom)
    });
}

/// The words of the source travel with the pixels they are drawn in.
///
/// The copy covers the words that were on the target: they are gone. The
/// words of the source stay there: the copy does not empty the place the
/// game draws in.
pub(super) fn carry_words(
    cpu: &mut Cpu,
    source: &Surface,
    target: &Surface,
    source_rect: Option<(u32, u32, u32, u32)>,
    target_rect: Option<(u32, u32, u32, u32)>,
) {
    let (sl, st, sr, sb) = source_rect.unwrap_or((0, 0, source.width, source.height));
    let (tl, tt, tr, tb) = target_rect.unwrap_or((0, 0, target.width, target.height));
    let mut travelling: Vec<OverlayText> = Vec::new();
    if let Some(words) = cpu.ddraw.words.get(&source.address) {
        travelling = words
            .iter()
            .filter(|word| {
                let x = word.x as u32;
                let y = word.y as u32;
                x >= sl && x < sr && y >= st && y < sb
            })
            .cloned()
            .collect();
    }
    erase_words(cpu, target, target_rect);
    if travelling.is_empty() {
        return;
    }
    let wide = (tr - tl) as i64;
    let tall = (tb - tt) as i64;
    let from_wide = (sr - sl).max(1) as i64;
    let from_tall = (sb - st).max(1) as i64;
    let words = cpu.ddraw.words.entry(target.address).or_default();
    for mut word in travelling {
        word.x = (tl as i64 + (word.x as i64 - sl as i64) * wide / from_wide) as i32;
        word.y = (tt as i64 + (word.y as i64 - st as i64) * tall / from_tall) as i32;
        word.height = (word.height as i64 * tall / from_tall) as i32;
        word.width = (word.width as i64 * wide / from_wide) as u32;
        words.push(word);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word of the game, as the guest writes it down.
    fn word(x: i32, y: i32, text: &str) -> OverlayText {
        OverlayText {
            x,
            y,
            height: 12,
            width: 30,
            colour: 0x00FF_FFFF,
            text: text.to_string(),
        }
    }

    #[test]
    fn the_words_of_the_old_screen_are_gone_with_the_pixels() {
        // The game paints the surface of the screen from scratch when
        // the screen changes: the words that were on it are gone.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let surface = cpu.ddraw.surfaces.first().unwrap().clone();
        cpu.ddraw.push_word(surface.address, word(10, 20, "Ciao"));
        assert_eq!(cpu.ddraw.screen_words().len(), 1);
        let fx = 0x0041_2000;
        cpu.mem.write_u32(fx, 100);
        cpu.mem.write_u32(fx + 80, 0x1234);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [fx, 0x400, 0, 0, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(blt(&mut cpu), 0x0040_0001);
        assert!(
            cpu.ddraw.screen_words().is_empty(),
            "the words of the old screen are gone with it"
        );
    }

    #[test]
    fn the_words_travel_with_the_copy_of_the_surface() {
        // The game writes the words in the surface it draws in and
        // copies that surface on the screen: the words are on the
        // screen with the pixels they are drawn in.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 800;
        cpu.ddraw.height = 600;
        crate::register_symbol("surface:0", 0x7FFF_0010);
        crate::register_symbol("surface:1", 0x7FFF_0020);
        let screen = create_surface_of(&mut cpu, 0x200);
        let picture = create_surface_of(&mut cpu, 0);
        let drawn = cpu.ddraw.surfaces.last().unwrap().clone();
        cpu.ddraw.push_word(drawn.address, word(10, 20, "Ciao"));
        let rect = 0x0041_5000;
        cpu.mem.write_u32(rect + 8, 800);
        cpu.mem.write_u32(rect + 12, 600);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0x10u32, rect, picture, 0, 0, screen] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 7), 0x0040_0001);
        assert_eq!(cpu.ddraw.screen_words().len(), 1);
        assert_eq!(cpu.ddraw.screen_words()[0].text, "Ciao");
        assert_eq!(cpu.ddraw.screen_words()[0].x, 10);
        // The words stay in the place the game draws in: the copy does
        // not empty it.
        assert_eq!(cpu.ddraw.words.get(&drawn.address).map(Vec::len), Some(1));
    }
}
