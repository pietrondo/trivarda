use super::*;

    #[test]
    fn a_button_with_an_empty_place_is_not_drawn() {
        // The launcher says that the button is gone with an empty place:
        // the guest draws nothing, or the button stays on the screen of
        // the game.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 200;
        cpu.ddraw.height = 100;
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();
        cpu.ddraw.launcher_button = Some(LauncherButton {
            rect: [0, 0, 0, 0],
            hovered: false,
            text: "Opzioni".to_string(),
        });
        draw_launcher_button(&mut cpu);
        let at = |cpu: &Cpu, x: u32, y: u32| {
            cpu.mem
                .read_u16(surface.address + y * surface.pitch + x * 2)
        };
        assert_eq!(at(&cpu, 0, 0), 0, "the screen of the game is untouched");
        assert!(cpu.ddraw.screen_words().is_empty());
    }

    #[test]
    fn the_change_of_the_mode_leaves_the_stack_of_the_game_where_it_was() {
        // The game pushes six words before the call to SetDisplayMode (the
        // width 800, the height 600, the depth of the pixels 16 and three
        // more) and the address of the return. The runtime has to take
        // exactly those six words: one too many and the game reads
        // rubbish from its stack after the change of the mode.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let stack = 0x0050_0000;
        cpu.sr(Reg::Esp, stack);
        cpu.push_u32(0);
        cpu.push_u32(0);
        cpu.push_u32(16);
        cpu.push_u32(600);
        cpu.push_u32(800);
        cpu.push_u32(0x0040_0000);
        cpu.push_u32(0x0050_1000);
        assert_eq!(set_display_mode(&mut cpu), 0x0050_1000);
        // The stack of the guest is the one it had before the call.
        assert_eq!(cpu.r(Reg::Esp), stack);
        assert_eq!(cpu.ddraw.width, 800);
        assert_eq!(cpu.ddraw.height, 600);
        assert_eq!(cpu.ddraw.bpp, 16);
    }


    #[test]
    fn the_surface_takes_the_mode_of_the_screen_when_the_game_does_not_ask_for_a_size() {
        // The game asks only for the caps of the surface of the screen and
        // leaves the width and the height of the description with what an
        // earlier use left there: the surface takes the mode of the screen,
        // as on Windows, and not the rubbish of the place.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 800;
        cpu.ddraw.height = 600;
        cpu.ddraw.bpp = 16;
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc, 108);
        cpu.mem.write_u32(desc + 4, 0x1);
        cpu.mem.write_u32(desc + 8, 85000);
        cpu.mem.write_u32(desc + 12, 90000);
        cpu.mem.write_u32(desc + 104, 0x200);
        let out = 0x0041_1000;
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0u32, out, desc, 0x0040_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(create_surface(&mut cpu), 0x0040_0001);
        let surface = surface_of(&cpu, cpu.mem.read_u32(out)).unwrap();
        assert_eq!((surface.width, surface.height), (800, 600));
    }


    #[test]
    fn the_surface_keeps_the_size_the_game_asks_for() {
        // When the flags of the description ask for the width and the
        // height, the surface takes them and not the mode of the screen.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 800;
        cpu.ddraw.height = 600;
        cpu.ddraw.bpp = 16;
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc, 108);
        cpu.mem.write_u32(desc + 4, 0x1 | 0x2 | 0x4);
        cpu.mem.write_u32(desc + 8, 870);
        cpu.mem.write_u32(desc + 12, 840);
        cpu.mem.write_u32(desc + 104, 0x200);
        let out = 0x0041_1000;
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0u32, out, desc, 0x0040_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(create_surface(&mut cpu), 0x0040_0001);
        let surface = surface_of(&cpu, cpu.mem.read_u32(out)).unwrap();
        assert_eq!((surface.width, surface.height), (840, 870));
    }


    /// Makes a surface with the description the test writes and gives
    /// back its size.
    fn surface_size_of(cpu: &mut Cpu, flags: u32, width: u32, height: u32, caps: u32) -> (u32, u32) {
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc, 108);
        cpu.mem.write_u32(desc + 4, flags);
        cpu.mem.write_u32(desc + 8, height);
        cpu.mem.write_u32(desc + 12, width);
        cpu.mem.write_u32(desc + 104, caps);
        let out = 0x0041_1000;
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0u32, out, desc, 0x0040_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(create_surface(cpu), 0x0040_0001);
        let surface = surface_of(cpu, cpu.mem.read_u32(out)).unwrap();
        (surface.width, surface.height)
    }

    #[test]
    fn the_sixteen_nine_choice_keeps_the_widest_mode_of_the_game() {
        // The game has no 16:9 of its own: its surfaces stay 1024x768
        // and the launcher stretches the picture to fill the screen, so
        // there is no black bar of a wider surface.
        std::env::set_var("TRIVARDA_GAME_RESOLUTION", "16:9");
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 1024;
        cpu.ddraw.height = 768;
        cpu.ddraw.bpp = 16;
        assert_eq!(surface_size_of(&mut cpu, 0x1, 0, 0, 0x200), (1024, 768));
        assert_eq!(
            surface_size_of(&mut cpu, 0x1 | 0x2 | 0x4, 1024, 768, 0x40),
            (1024, 768)
        );
        std::env::remove_var("TRIVARDA_GAME_RESOLUTION");
    }

    #[test]
    fn the_screen_is_the_surface_the_game_asks_with_the_caps_of_the_screen() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        assert_ne!(create_surface_of(&mut cpu, 0x200), 0);
        let surface = cpu.ddraw.surfaces.first().unwrap();
        assert!(surface.primary);
        // The screen has the mode of DirectDraw when the game does not
        // ask for another one.
        assert_eq!((surface.width, surface.height), (640, 480));
    }


    #[test]
    fn the_words_of_the_game_are_gone_with_the_pixels_the_game_writes() {
        // The game draws the world writing in the place it locks: the
        // words that were on those pixels are gone with them.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let surface = cpu.ddraw.surfaces.first().unwrap().clone();
        cpu.ddraw.push_word(
            surface.address,
            OverlayText {
                x: 10,
                y: 20,
                height: 12,
                width: 30,
                colour: 0x00FF_FFFF,
                text: "Ciao".to_string(),
            },
        );
        // The game locks the place it writes in.
        let rect = cpu.mem.alloc(16);
        cpu.mem.write_u32(rect + 8, 100);
        cpu.mem.write_u32(rect + 12, 100);
        let desc = cpu.mem.alloc(108);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0, 0, desc, rect, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 25), 0x0040_0001);
        assert_eq!(cpu.ddraw.screen_words().len(), 1);
        // The word is still there: the game has not written yet.
        // When it lets the place go, it has written, and the word is
        // gone with the pixels it was on.
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.push_u32(object);
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 32), 0x0040_0001);
        assert!(
            cpu.ddraw.screen_words().is_empty(),
            "the words are gone with the pixels the game writes"
        );
    }


    #[test]
    fn the_surface_answers_where_the_object_is_when_the_game_asks_for_its_interface() {
        // The game asks the surface for another interface and reads the
        // answer where it asked for it: with an empty answer it took the
        // object of someone else.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let out = 0x0041_2000;
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [out, 0x0041_3000, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0005);
        assert_eq!(surface_method(&mut cpu, 0), 0x0040_0005);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        assert_eq!(cpu.mem.read_u32(out), object);
    }


    #[test]
    fn the_surface_says_where_its_pixels_are() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc, 108);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [desc, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0007);
        assert_eq!(surface_method(&mut cpu, 22), 0x0040_0007);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        let surface = cpu.ddraw.surfaces.first().unwrap();
        assert_eq!(cpu.mem.read_u32(desc), 108);
        assert_eq!(cpu.mem.read_u32(desc + 8), 480);
        assert_eq!(cpu.mem.read_u32(desc + 12), 640);
        assert_eq!(cpu.mem.read_u32(desc + 84), 16);
        assert_eq!(cpu.mem.read_u32(desc + 104), 0x200);
        assert_eq!(cpu.mem.read_u32(desc + 36), surface.address);
    }


    #[test]
    fn surface_caps_pixel_format_and_lock_subrect() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let dd = new_object(&mut cpu);
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();

        let caps = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [caps, primary] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 14), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(caps), 0x200);

        let pf = cpu.mem.alloc(32);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [pf, primary] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 21), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(pf), 32);
        assert_eq!(cpu.mem.read_u32(pf + 12), 16);
        assert_eq!(cpu.mem.read_u32(pf + 16), 0xF800);

        let rect = cpu.mem.alloc(16);
        cpu.mem.write_u32(rect, 3);
        cpu.mem.write_u32(rect + 4, 2);
        cpu.mem.write_u32(rect + 8, 10);
        cpu.mem.write_u32(rect + 12, 8);
        let desc = cpu.mem.alloc(108);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0, 0, desc, rect, primary] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 25), 0x0040_0001);
        assert_eq!(
            cpu.mem.read_u32(desc + 36),
            surface.address + 2 * surface.pitch + 6
        );
        assert_eq!(cpu.mem.read_u32(desc + 12), 7);
        assert_eq!(cpu.mem.read_u32(desc + 8), 6);

        let gdi_out = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [gdi_out, dd] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dd_method(&mut cpu, 15), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(gdi_out), primary);

        let freq = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [freq, dd] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dd_method(&mut cpu, 16), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(freq), 60);

        let total = cpu.mem.alloc(4);
        let free = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [free, total, 0, dd] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dd_method(&mut cpu, 23), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(total), VIDEO_MEMORY_BYTES);
        assert_eq!(cpu.mem.read_u32(free), VIDEO_MEMORY_BYTES);
    }

    #[test]
    fn the_native_wide_switch_turns_mode_three_into_1280x720() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.mem.write_u32(0x0073_0F08, 3);
        cpu.mem.write_u32(0x0073_0F0C, 1024);
        cpu.mem.write_u32(0x0073_0F10, 768);
        // Off: the layout of mode 3 stays as it is.
        assert_eq!(
            apply_native_wide_with(&mut cpu, 1024, 768, false),
            (1024, 768)
        );
        assert_eq!(cpu.mem.read_u32(0x0073_0F0C), 1024);
        // On: only the 1024x768 request gets the wide layout.
        assert_eq!(
            apply_native_wide_with(&mut cpu, 800, 600, true),
            (800, 600)
        );
        assert_eq!(
            apply_native_wide_with(&mut cpu, 1024, 768, true),
            (1280, 720)
        );
        assert_eq!(cpu.mem.read_u32(0x0073_0F08), 3);
        assert_eq!(cpu.mem.read_u32(0x0073_0F0C), 1280);
        assert_eq!(cpu.mem.read_u32(0x0073_0F10), 720);
        assert_eq!(cpu.mem.read_u32(0x0073_0F18), 1048);
        assert_eq!(cpu.mem.read_u32(0x0073_0F1C), 720);
        assert_eq!(cpu.mem.read_u32(0x0073_0F20), 825);
        assert_eq!(cpu.mem.read_u32(0x0073_0F24), 232);
    }


