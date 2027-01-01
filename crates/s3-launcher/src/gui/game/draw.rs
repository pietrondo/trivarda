use super::*;
use super::super::brand::{show_logo, START_BRAND_TIME};
use super::super::frame::*;
use super::super::keys::remap_key;
use super::super::palette::PARCHMENT;

impl Launcher {
    /// The window of the game: the picture it draws and what the player
    /// does with the mouse and with the keys.
    pub(in crate::gui) fn draw_game(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.key_pressed(egui::Key::F11)) {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        // The window of the game wears the colours and the face of the
        // menu of the game: the panel of the options speaks like the game.
        ctx.set_visuals(game_menu::visuals());
        let mut style = (*ctx.style()).clone();
        game_menu::style(&mut style);
        ctx.set_style(style);
        let language = self.language.clone();
        let tr = move |key: &str| i18n::t(&language, key).to_string();
        let stop_label = tr("gui_stop");
        let back_label = tr("gui_back");
        let mut stop = false;
        let mut back = false;
        let mut options = false;
        // A click outside the panel closes it and goes to the game: the
        // player who clicks "Campaign" does not have to close it first.
        if self.game_options {
            let panel = super::super::settings::options_panel_rect(ctx.screen_rect());
            let outside = ctx.input(|input| {
                let escape = input.key_pressed(egui::Key::Escape);
                let press = input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            ..
                        } if !panel.contains(*pos)
                    )
                });
                escape || press
            });
            if outside {
                self.game_options = false;
            }
        }
        let mut blocked = self.game_options;

        // When the game stops, the launcher comes back.
        let finished = self
            .game
            .as_mut()
            .and_then(|game| game.child.try_wait().ok().flatten());
        if let Some(status) = finished {
            // The code of the game says what happened: the player can
            // report it with the log.
            if status.success() {
                self.log(format!("the game closed: {status}"));
                self.status = i18n::t(&self.language, "gui_closed").to_string();
            } else {
                self.log(format!("the game stopped: {status}"));
                let code = status
                    .code()
                    .map_or_else(|| "signal".to_string(), |code| code.to_string());
                self.status = i18n::t(&self.language, "gui_stopped").replace("{}", &code);
            }
            self.stop_game();
            self.set_fullscreen(ctx, false);
            ctx.request_repaint();
            return;
        }

        // The picture of the screen of the game, when it is new.
        let filter = if self.settings.screen_filter == "smooth"
            || self.settings.bigger_pictures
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
                        fresh_frame = Some((image, (width as usize, height as usize), Some(seq), None));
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
            let upload = if self.settings.bigger_pictures {
                crate::upscale::edge_upscale(&image)
            } else {
                image
            };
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

        // The toolbar is part of the window when windowed; in fullscreen the
        // picture takes the whole screen and the controls float over it.
        if !self.fullscreen {
            egui::TopBottomPanel::top("game-toolbar")
                .frame(
                    egui::Frame::new()
                        .fill(game_menu::BACKGROUND)
                        .inner_margin(egui::Margin::symmetric(8, 4)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(stop_label.clone()).clicked() {
                            stop = true;
                        }
                        if ui.button(back_label.clone()).clicked() {
                            back = true;
                        }
                        if ui.button(tr("game_options")).clicked() {
                            options = true;
                        }
                        if let Some(logo) = &self.logo {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                show_logo(ui, logo, egui::vec2(74.0, 40.0));
                            });
                        }
                    });
                });
        }

        if options {
            self.game_options = true;
            blocked = true;
        }
        let option_label = game_menu::option_word(&self.settings.game_language).to_string();
        let menu_slot = self
            .game
            .as_ref()
            .and_then(|game| game.menu_slot)
            .map(|(slot, _)| slot);
        let mut picture_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::ZERO);
        let mut scale = 1.0f32;
        let mut dimensions = (0usize, 0usize);
        let mut painted = false;
        let mut controls: Vec<egui::Rect> = Vec::new();

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::BLACK)
                    .inner_margin(if self.fullscreen {
                        egui::Margin::same(0)
                    } else {
                        egui::Margin::symmetric(4, 4)
                    }),
            )
            .show(ctx, |ui| {
                let available = ui.available_rect_before_wrap();
                if let Some(logo) = &self.logo {
                    let brand_time = self
                        .building_since
                        .and_then(|started| START_BRAND_TIME.checked_sub(started.elapsed()));
                    let waiting = self.game.as_ref().is_some_and(|game| game.texture.is_none());
                    if waiting || brand_time.is_some() {
                        ui.vertical_centered(|ui| {
                            ui.add_space((available.height() * 0.1).max(0.0));
                            show_logo(
                                ui,
                                logo,
                                egui::vec2(
                                    available.width().min(460.0),
                                    (available.height() * 0.7).max(1.0),
                                ),
                            );
                            if waiting {
                                ui.label(egui::RichText::new(tr("gui_waiting")).color(PARCHMENT));
                            }
                        });
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                        return;
                    }
                }
                let (width, height) = self
                    .game
                    .as_ref()
                    .map(|game| game.size)
                    .unwrap_or((640, 480));
                if width == 0 || height == 0 {
                    ui.label(egui::RichText::new(tr("gui_waiting")).color(PARCHMENT));
                    return;
                }
                let (base_rect, _game_scale) = game_rect(
                    available,
                    (width, height),
                    self.picture_scale(),
                    self.fullscreen,
                );
                let zoom = if let Some(game) = self.game.as_mut() {
                    if !self.game_options {
                        let (ctrl_scroll, reset_zoom) = ctx.input(|input| {
                            let scroll = if input.modifiers.ctrl {
                                input.smooth_scroll_delta.y
                            } else {
                                0.0
                            };
                            let reset = input.modifiers.ctrl && input.key_pressed(egui::Key::Num0);
                            (scroll, reset)
                        });
                        if reset_zoom {
                            game.zoom = 1.0;
                        } else if ctrl_scroll.abs() > 0.1 {
                            game.zoom = (game.zoom + ctrl_scroll * 0.0025).clamp(1.0, 3.0);
                        }
                    }
                    game.zoom.clamp(1.0, 3.0)
                } else {
                    1.0
                };
                let rect = egui::Rect::from_center_size(base_rect.center(), base_rect.size() * zoom);
                picture_rect = rect;

                scale = _game_scale * zoom;
                dimensions = (width, height);
                if let Some(game) = self.game.as_ref() {
                    let painter = ui.painter().with_clip_rect(available);
                    if rect.width() < available.width() - 0.5
                        || rect.height() < available.height() - 0.5
                    {
                        painter.rect_filled(available, egui::CornerRadius::ZERO, egui::Color32::BLACK);
                    }
                    if let Some(texture) = &game.texture {
                        painter.image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                    // The words of the game, painted at the size of the
                    // window: the font of the game is sharp here, while
                    // in the picture of the game it is a block of pixels.
                    let across = rect.width() / dimensions.0 as f32;
                    let down = rect.height() / dimensions.1 as f32;
                    for (x, y, height, width, colour, word) in &game.overlay {
                        let size = game_menu::overlay_size(
                            &ui.painter(),
                            word,
                            *width as f32 * across,
                            *height as f32 * down,
                        );
                        ui.painter().text(
                            egui::pos2(
                                rect.min.x + *x as f32 * across,
                                rect.min.y + *y as f32 * down,
                            ),
                            egui::Align2::LEFT_TOP,
                            word.clone(),
                            game_menu::font_id(size),
                            *colour,
                        );
                    }
                }
                if let Some(slot) = menu_slot {
                    let button = game_menu::place(slot, picture_rect, dimensions);
                    // The button of the launcher wears the same look of the
                    // menu of the game: the light colour and the hand of
                    // the pointer when it is on it.
                    let hovered = ctx
                        .input(|input| input.pointer.hover_pos())
                        .is_some_and(|pos| button.contains(pos));
                    // The guest draws the button with the font of the game:
                    // the launcher only says where it is and what it says.
                    let line = format!(
                        "b {} {} {} {} {} {}",
                        slot.min.x as i32,
                        slot.min.y as i32,
                        slot.max.x as i32,
                        slot.max.y as i32,
                        if hovered { 1 } else { 0 },
                        option_label
                    );
                    if self.game.as_ref().and_then(|game| game.button_sent.as_deref())
                        != Some(line.as_str())
                    {
                        self.write_input(&format!("{line}\n"));
                        if let Some(game) = self.game.as_mut() {
                            game.button_sent = Some(line);
                        }
                    }
                    if hovered {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    if ui
                        .interact(button, ui.id().with("game-menu-options"), egui::Sense::click())
                        .clicked()
                    {
                        self.game_options = true;
                        blocked = true;
                    }
                    controls.push(button);
                } else {
                    // The game is not in its menu: the button of the
                    // launcher goes away with it, or it stays on the
                    // screen of the game.
                    let line = "b 0 0 0 0 0";
                    if self.game.as_ref().and_then(|game| game.button_sent.as_deref())
                        != Some(line)
                    {
                        self.write_input(&format!("{line}\n"));
                        if let Some(game) = self.game.as_mut() {
                            game.button_sent = Some(line.to_string());
                        }
                    }
                }
                painted = true;
            });

        // The buttons of the launcher are a small tab in the corner: the
        // picture of the game is not covered until the player opens them.
        let screen = ctx.screen_rect();
        let tab = corner_tab(screen);
        let pointer = ctx.input(|input| input.pointer.hover_pos());
        if self.fullscreen && painted {
            if pointer.is_some_and(|pos| tab.contains(pos)) {
                self.controls_open = true;
            } else if self.controls_open
                && !pointer.is_some_and(|pos| self.controls_rect.contains(pos))
            {
                self.controls_open = false;
            }
            if self.controls_open || self.game_options {
                egui::Area::new(egui::Id::new("trivarda-game-controls"))
                    .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-6.0, 6.0))
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        let frame = egui::Frame::new()
                            .fill(egui::Color32::from_black_alpha(184))
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::symmetric(6, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let stop_button = ui.button(stop_label.clone());
                                    controls.push(stop_button.rect);
                                    if stop_button.clicked() {
                                        stop = true;
                                    }
                                    let back_button = ui.button(back_label.clone());
                                    controls.push(back_button.rect);
                                    if back_button.clicked() {
                                        back = true;
                                    }
                                    let options_button = ui.button(tr("game_options"));
                                    controls.push(options_button.rect);
                                    if options_button.clicked() {
                                        self.game_options = true;
                                        blocked = true;
                                    }
                                });
                            });
                        self.controls_rect = frame.response.rect;
                    });
            } else {
                // The tab of the corner, in the colours of the game.
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("trivarda-game-tab"),
                ));
                painter.rect_filled(tab, 0.0, game_menu::FILL);
                painter.rect_stroke(
                    tab,
                    0.0,
                    egui::Stroke::new(1.0, game_menu::DARK),
                    egui::StrokeKind::Inside,
                );
                for line in 0..3 {
                    let y = tab.top() + 6.0 + line as f32 * 5.0;
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(tab.left() + 6.0, y),
                            egui::vec2(12.0, 2.0),
                        ),
                        0.0,
                        game_menu::DARK,
                    );
                }
                controls.push(tab);
            }
        }

        if painted {
            if let Some(pointer) = ctx
                .input(|input| input.pointer.hover_pos())
                .filter(|pos| {
                    !blocked
                        && picture_rect.contains(*pos)
                        && !controls.iter().any(|control| control.contains(*pos))
                })
            {
                let _ = scale;
                let x = ((pointer.x - picture_rect.min.x) * dimensions.0 as f32 / picture_rect.width()).floor() as i32;
                let y = ((pointer.y - picture_rect.min.y) * dimensions.1 as f32 / picture_rect.height()).floor() as i32;
                let x = x.clamp(0, dimensions.0 as i32 - 1);
                let y = y.clamp(0, dimensions.1 as i32 - 1);
                let changed = self.game.as_ref().map(|game| game.mouse != (x, y)).unwrap_or(true);
                if changed {
                    if let Some(game) = self.game.as_mut() {
                        game.mouse = (x, y);
                    }
                    self.write_input(&format!("m {x} {y}\n"));
                }
            }
            // The buttons of the mouse.
            for event in ctx.input(|input| input.events.clone()) {
                if let egui::Event::PointerButton { pos, button, pressed, .. } = event {
                    let number = match button {
                        egui::PointerButton::Primary => 1,
                        egui::PointerButton::Secondary => 2,
                        egui::PointerButton::Middle => 3,
                        _ => continue,
                    };
                    let Some(game) = self.game.as_mut() else { continue };
                    let slot = &mut game.mouse_down[number - 1];
                    if !send_game_button_in(picture_rect, &controls, blocked, pos, pressed, *slot) {
                        continue;
                    }
                    *slot = pressed;
                    self.write_input(&mouse_command(
                        pressed,
                        number,
                        pos,
                        picture_rect,
                        dimensions,
                    ));
                } else if let egui::Event::MouseWheel { delta, .. } = event {
                    if !blocked && delta.y != 0.0 {
                        let notches = (delta.y / 50.0).round() as i32;
                        let step = if notches == 0 {
                            if delta.y > 0.0 { 120 } else { -120 }
                        } else {
                            notches * 120
                        };
                        self.write_input(&format!("w {step}\n"));
                    }
                }
            }
        }

        if self.game_options {
            self.draw_options(ctx);
        }

        // Releases must still reach the guest for keys it saw pressed
        // before the options panel opened.
        if self.rebinding_target.is_none() {
            let shift = ctx.input(|input| input.modifiers.shift);
            let shift_change = if let Some(game) = self.game.as_mut() {
                let slot = &mut game.keys_down[0x10];
                if *slot != shift && !(shift && blocked) {
                    *slot = shift;
                    Some(shift)
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(down) = shift_change {
                let code = 0x10u32;
                self.write_input(&format!("k {code} {}\n", u8::from(down)));
            }
            for event in ctx.input(|input| input.events.clone()) {
                if let egui::Event::Key { key, pressed, .. } = event {
                    if key == egui::Key::F11 {
                        continue;
                    }
                    let Some(code) = remap_key(key, &self.settings.controls) else { continue };
                    let Some(game) = self.game.as_mut() else { continue };
                    let slot = &mut game.keys_down[code as usize];
                    if (pressed && blocked) || (!pressed && !*slot) {
                        continue;
                    }
                    *slot = pressed;
                    self.write_input(&format!("k {code} {}\n", u8::from(pressed)));
                }
            }
        }

        if self.settings.gamepad_enabled && !blocked && painted {
            if let Some(curr) = self.gamepad.poll() {
                let prev = self.gamepad.prev;
                self.gamepad.prev = curr;
                let actions = crate::gamepad::translate_pad(prev, curr, &mut self.gamepad.cursor, dimensions);
                for action in actions {
                    match action {
                        crate::gamepad::PadAction::Move(x, y) => {
                            if let Some(game) = self.game.as_mut() {
                                game.mouse = (x, y);
                            }
                            self.write_input(&format!("m {x} {y}\n"));
                        }
                        crate::gamepad::PadAction::MouseButton(button, down) => {
                            let (x, y) = (self.gamepad.cursor.0.round() as i32, self.gamepad.cursor.1.round() as i32);
                            let tag = if down { "d" } else { "u" };
                            self.write_input(&format!("{tag} {button} {x} {y}\n"));
                        }
                        crate::gamepad::PadAction::Wheel(delta) => {
                            self.write_input(&format!("w {delta}\n"));
                        }
                        crate::gamepad::PadAction::Key(code, down) => {
                            self.write_input(&format!("k {code} {}\n", u8::from(down)));
                        }
                    }
                }
            }
        }

        if stop || back {
            self.stop_game();
            if self.fullscreen {
                self.set_fullscreen(ctx, false);
            }
        }
        if self.game.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(8));
        }
    }
}
