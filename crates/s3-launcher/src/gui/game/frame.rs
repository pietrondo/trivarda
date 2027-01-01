//! The frame of the game that the window of the launcher shows.

use super::*;
use super::super::frame::*;

impl Launcher {
    /// Takes the new frame of the game, puts it in the texture and notes
    /// the size. A game that draws nothing is reported once in the log.
    pub(super) fn refresh_frames(&mut self, ctx: &egui::Context) {
        let filter = if self.settings.screen_filter == "smooth" || self.settings.bigger_pictures
        {
            egui::TextureOptions::LINEAR
        } else {
            egui::TextureOptions::NEAREST
        };
        let mut fresh_frame = None;
        if let Some(game) = self.game.as_mut() {
            if let Some(shm) = &game.frame_shm {
                if let Some((seq, width, height, mode)) =
                    shm.read_copy(game.frame_seq, &mut game.frame_buf)
                {
                    if let Some(image) = decode_frame_pixels(
                        width as usize,
                        height as usize,
                        mode as usize,
                        &game.frame_buf,
                    ) {
                        fresh_frame =
                            Some((image, (width as usize, height as usize), Some(seq), None));
                    }
                }
            } else {
                let stamp = frame_stamp(&self.data_dir);
                if game.frame_seen != stamp {
                    if let Some((image, size)) = load_frame(&self.data_dir) {
                        fresh_frame = Some((image, size, None, stamp));
                    }
                }
            }
        }
        let fullscreen = self.fullscreen;
        if let Some((image, size, seq, stamp)) = fresh_frame {
            // The button that the launcher drew the last time is hidden
            // in the picture: or the place of the next one would move
            // every frame and the button would walk down the menu.
            let previous = self
                .game
                .as_ref()
                .and_then(|game| game.menu_slot)
                .filter(|(_, used)| *used == size)
                .map(|(slot, _)| slot);
            let slot = game_menu::free_slot(&image, previous);
            let upload = image;
            let folder = self.data_dir.clone();
            if let Some(game) = self.game.as_mut() {
                game.overlay = crate::gui::frame::read_overlay(&folder);
                game.menu_slot = slot.map(|slot| (slot, size));
                if let Some(texture) = &mut game.texture {
                    texture.set(upload, filter);
                } else {
                    game.texture = Some(ctx.load_texture("frame", upload, filter));
                }
                game.size = size;
                // The game can change the mode while it runs (the F1 key):
                // the window follows it, so the picture stays whole.
                if game.applied_size != Some(size) {
                    game.applied_size = Some(size);
                    if !fullscreen {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                            size.0 as f32 + PICTURE_MARGIN,
                            size.1 as f32 + TOOLBAR_HEIGHT + PICTURE_MARGIN,
                        )));
                    }
                }
                if let Some(seq) = seq {
                    game.frame_seq = seq;
                } else {
                    game.frame_seen = stamp;
                }
            }
        }

        // A game that draws nothing did not start: say it once, so the
        // player can report it with the log.
        let silent = self.game.as_mut().is_some_and(|game| {
            game.texture.is_none()
                && !game.no_frame_warned
                && game.started.elapsed() > std::time::Duration::from_secs(20)
        });
        if silent {
            if let Some(game) = self.game.as_mut() {
                game.no_frame_warned = true;
            }
            let message = format!(
                "the game did not draw anything in 20 seconds; the log is at {}",
                self.log_file().display()
            );
            self.log(message.clone());
            self.status = message;
        }
    }
}
