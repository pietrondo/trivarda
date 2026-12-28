//! The run of the script of the bench: the steps of it and the way they
//! reach the window of the game.

use super::*;
use super::bench_report::*;
/// The game returned from its entry point by itself.
pub fn finish_normal(cpu: &Cpu, end: u32) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let Ok(mut guard) = BENCH.lock() else {
        return;
    };
    let Some(bench) = guard.as_mut() else {
        return;
    };
    if bench.done {
        return;
    }
    let stop = bench.out_dir.join("stop.png");
    let note = save_capture(Some(cpu), bench, &stop);
    bench.screenshots.push(note);
    let reason = format!("guest returned from entry at 0x{end:08X}");
    write_summary(bench, "completed", &reason, end, "(none)");
    bench.done = true;
}

pub(super) fn check_timeout() {
    let now = Instant::now();
    let frames = FRAMES.load(Ordering::Relaxed);
    let Ok(mut guard) = BENCH.try_lock() else {
        return;
    };
    let Some(bench) = guard.as_mut() else {
        return;
    };
    if bench.done {
        return;
    }
    if let Some(reason) = timeout_reason(bench, now, frames) {
        finish_expected(None, bench, &reason);
    }
}

pub(super) fn timeout_reason(bench: &Bench, now: Instant, frames: u64) -> Option<String> {
    match bench.script.timeout {
        Timeout::None => None,
        Timeout::Seconds(seconds) => {
            let elapsed = now.saturating_duration_since(bench.started).as_secs_f64();
            (elapsed >= seconds).then(|| format!("timeout after {}", format_seconds(seconds)))
        }
        Timeout::Frames(limit) => (frames >= limit).then(|| format!("timeout after {limit} frames")),
    }
}

pub(super) fn format_seconds(seconds: f64) -> String {
    if seconds.fract() == 0.0 {
        format!("{}s", seconds as u64)
    } else {
        format!("{seconds}s")
    }
}

pub(super) fn wait_ready(wait: &Wait, now: Instant, frames: u64, anchor_time: Instant, anchor_frame: u64) -> bool {
    if wait.seconds > 0.0 {
        let elapsed = now.saturating_duration_since(anchor_time).as_secs_f64();
        if elapsed < wait.seconds {
            return false;
        }
    }
    if wait.frames > 0 && frames.saturating_sub(anchor_frame) < wait.frames {
        return false;
    }
    true
}

pub(super) fn execute_op(cpu: &mut Cpu, bench: &mut Bench, op: &Op) {
    match op {
        Op::Move { x, y } => {
            cpu.window.move_mouse(*x, *y);
            crate::dinput::notify_events(cpu);
        }
        Op::Button { button, down } => {
            cpu.window.button(*button, *down);
            crate::dinput::notify_events(cpu);
        }
        Op::LauncherButton { rect, hovered, text } => {
            cpu.ddraw.launcher_button = Some(crate::ddraw::LauncherButton {
                rect: *rect,
                hovered: *hovered,
                text: text.clone(),
            });
        }
        Op::Wheel { delta } => {
            cpu.window.wheel(*delta);
            crate::dinput::notify_events(cpu);
        }
        Op::Key { code, down } => {
            cpu.window.key_event(*code, *down);
            crate::dinput::notify_events(cpu);
        }
        Op::Dot { region, rgb, tolerance, near } => {
            if let Some((width, height, pixels)) = crate::ddraw::primary_picture(cpu) {
                if let Some((x, y)) =
                    dots::find(width, height, &pixels, *region, *rgb, *tolerance, *near)
                {
                    cpu.window.move_mouse(x, y);
                    cpu.window.button(1, true);
                    cpu.window.button(1, false);
                    crate::dinput::notify_events(cpu);
                }
            }
        }
        Op::Screenshot { name } => {
            let path = bench.out_dir.join(format!("{name}.png"));
            let note = save_capture(Some(&*cpu), bench, &path);
            bench.screenshots.push(note);
        }
        Op::Quit => cpu.window.close(),
        Op::Pass => {}
    }
}

/// The picture of the screen, with the markers of the building places in
/// white, as the game of 1998 showed them.
///
/// The copy of the screen is the one that changes: the memory of the guest
/// keeps the colours of its own art, so the bench still finds the markers.
fn picture_of(cpu: &Cpu) -> Option<(u32, u32, Vec<u8>)> {
    let mut raw = Vec::new();
    let (width, height, bpp) = crate::ddraw::primary_raw_copy(cpu, &mut raw)?;
    let pixels = crate::ddraw::raw_to_rgb24(width, height, bpp, &raw);
    Some((width, height, pixels))
}

/// Writes the picture of the game, or a blank screen if none was drawn.
pub(super) fn save_capture(cpu: Option<&Cpu>, bench: &mut Bench, path: &PathBuf) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "screen.png".to_string());
    let (width, height, pixels, origin) = match cpu.and_then(picture_of) {
        Some((width, height, pixels)) => (width, height, pixels, "primary surface"),
        None if bench.last_frame.width > 0 && bench.last_frame.height > 0 => {
            let pixels = crate::ddraw::raw_to_rgb24(
                bench.last_frame.width,
                bench.last_frame.height,
                bench.last_frame.bpp,
                &bench.last_frame.raw,
            );
            (
                bench.last_frame.width,
                bench.last_frame.height,
                pixels,
                "last presented frame",
            )
        }
        None => (
            bench.mode.0.max(1),
            bench.mode.1.max(1),
            Vec::new(),
            "blank, no frame presented yet",
        ),
    };
    let length = width as usize * height as usize * 3;
    let rgb = if pixels.len() == length {
        pixels
    } else {
        vec![0u8; length]
    };
    let data = png(width, height, &rgb);
    match std::fs::write(path, data) {
        Ok(()) => format!("{name}: {width}x{height} ({origin})"),
        Err(error) => format!("{name}: {width}x{height} ({origin}) NOT WRITTEN: {error}"),
    }
}

pub(super) fn finish_expected(cpu: Option<&Cpu>, bench: &mut Bench, reason: &str) -> ! {
    let stop = bench.out_dir.join("stop.png");
    let note = save_capture(cpu, bench, &stop);
    bench.screenshots.push(note);
    let address = crate::CURRENT_EIP.load(Ordering::Relaxed);
    write_summary(bench, "completed", reason, address, "(none)");
    bench.done = true;
    std::process::exit(EXIT_OK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ops_reach_the_window_with_the_coordinates() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.window.register_class("game".to_string(), 0x0040_1000);
        assert_ne!(cpu.window.create_window("game"), 0);
        let now = Instant::now();
        let mut bench = Bench {
            out_dir: std::env::temp_dir(),
            script: Script {
                steps: Vec::new(),
                timeout: Timeout::None,
            },
            next: 0,
            started: now,
            anchor_time: now,
            anchor_frame: 0,
            mode: (640, 480),
            syscalls: HashMap::new(),
            total_calls: 0,
            screenshots: Vec::new(),
            last_frame: LastFrame::default(),
            done: false,
        };
        execute_op(&mut cpu, &mut bench, &Op::Move { x: 100, y: 50 });
        execute_op(&mut cpu, &mut bench, &Op::Button { button: 1, down: true });
        execute_op(&mut cpu, &mut bench, &Op::Button { button: 1, down: false });
        execute_op(&mut cpu, &mut bench, &Op::Wheel { delta: 120 });
        execute_op(&mut cpu, &mut bench, &Op::Key { code: 0x0D, down: true });
        execute_op(&mut cpu, &mut bench, &Op::Key { code: 0x0D, down: false });
        execute_op(&mut cpu, &mut bench, &Op::Quit);
        assert_eq!((cpu.window.mouse_x, cpu.window.mouse_y), (100, 50));
        let mut messages = Vec::new();
        while let Some(message) = cpu.window.take() {
            messages.push((message.message, message.wparam, message.lparam));
        }
        let place = (50u32 << 16) | 100;
        // Moving the mouse tells the window where the mouse is.
        assert_eq!(messages[0], (0x0200, 0, place));
        assert_eq!(messages[1], (0x0201, 1, place));
        assert_eq!(messages[2], (0x0202, 0, place));
        assert_eq!(messages[3], (0x020A, 120u32 << 16, place));
        assert_eq!(messages[4].0, 0x0100);
        assert_eq!(messages[4].1, 0x0D);
        assert_eq!(messages[5].0, 0x0101);
        assert_eq!(messages[6].0, 0x0012);
        assert_eq!(messages.len(), 7);
    }


    #[test]
    fn mouse_messages_report_the_buttons_still_held() {
        let mut window = crate::window::Window::new();
        window.create_window("game");
        window.key(0x10, true); // Shift.
        window.button(1, true);
        window.button(3, true);
        window.move_mouse(17, 23);
        window.button(1, false);
        window.wheel(-120);
        window.button(3, false);
        window.key(0x10, false);
        window.button(2, true);
        window.button(2, false);
        let mut messages = Vec::new();
        while let Some(message) = window.take() {
            messages.push((message.message, message.wparam));
        }
        assert_eq!(
            messages,
            [
                (0x0201, 0x05),
                (0x0207, 0x15),
                (0x0200, 0x15),
                (0x0202, 0x14),
                (0x020A, 0xFF88_0014),
                (0x0208, 0x04),
                (0x0204, 0x02),
                (0x0205, 0),
            ]
        );
    }


    #[test]
    fn click_interleaves_move_and_button_over_time() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.window.register_class("game".to_string(), 0x0040_1000);
        assert_ne!(cpu.window.create_window("game"), 0);
        let now = Instant::now();
        let mut bench = Bench {
            out_dir: std::env::temp_dir(),
            script: parse("click 100 50 left").unwrap(),
            next: 0,
            started: now,
            anchor_time: now,
            anchor_frame: 0,
            mode: (640, 480),
            syscalls: HashMap::new(),
            total_calls: 0,
            screenshots: Vec::new(),
            last_frame: LastFrame::default(),
            done: false,
        };
        let drain = |cpu: &mut Cpu| {
            let mut messages = Vec::new();
            while let Some(message) = cpu.window.take() {
                messages.push((message.message, message.wparam, message.lparam));
            }
            messages
        };
        let place = (50u32 << 16) | 100;
        assert!(!advance_steps(&mut cpu, &mut bench, now, 0));
        assert_eq!(drain(&mut cpu), [(0x0200, 0, place)]);
        assert_eq!((cpu.window.mouse_x, cpu.window.mouse_y), (100, 50));

        // The press and the release wait a moment and not a frame: the
        // clock moves with them.
        assert!(!advance_steps(
            &mut cpu,
            &mut bench,
            now + std::time::Duration::from_millis(50),
            1
        ));
        assert_eq!(drain(&mut cpu), [(0x0201, 1, place)]);

        assert!(advance_steps(
            &mut cpu,
            &mut bench,
            now + std::time::Duration::from_millis(100),
            2
        ));
        assert_eq!(drain(&mut cpu), [(0x0202, 0, place)]);
    }


    #[test]
    fn drag_interleaves_move_press_steps_and_release_across_frames() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.window.register_class("game".to_string(), 0x0040_1000);
        assert_ne!(cpu.window.create_window("game"), 0);
        let now = Instant::now();
        let mut bench = Bench {
            out_dir: std::env::temp_dir(),
            script: parse("drag 10 20 30 40 left 2").unwrap(),
            next: 0,
            started: now,
            anchor_time: now,
            anchor_frame: 0,
            mode: (640, 480),
            syscalls: HashMap::new(),
            total_calls: 0,
            screenshots: Vec::new(),
            last_frame: LastFrame::default(),
            done: false,
        };
        let drain = |cpu: &mut Cpu| {
            let mut messages = Vec::new();
            while let Some(message) = cpu.window.take() {
                messages.push((message.message, message.wparam, message.lparam));
            }
            messages
        };
        let p0 = (20u32 << 16) | 10;
        let p1 = (30u32 << 16) | 20;
        let p2 = (40u32 << 16) | 30;
        assert!(!advance_steps(&mut cpu, &mut bench, now, 0));
        assert_eq!(drain(&mut cpu), [(0x0200, 0, p0)]);

        assert!(!advance_steps(&mut cpu, &mut bench, now, 1));
        assert_eq!(drain(&mut cpu), [(0x0201, 1, p0)]);

        assert!(!advance_steps(&mut cpu, &mut bench, now, 2));
        assert_eq!(drain(&mut cpu), [(0x0200, 1, p1)]);

        assert!(!advance_steps(&mut cpu, &mut bench, now, 3));
        assert_eq!(drain(&mut cpu), [(0x0200, 1, p2)]);

        assert!(advance_steps(&mut cpu, &mut bench, now, 4));
        assert_eq!(drain(&mut cpu), [(0x0202, 0, p2)]);
    }


}
