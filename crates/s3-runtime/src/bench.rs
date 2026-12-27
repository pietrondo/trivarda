//! The test bench of the translated game.
//!
//! A script drives the game from the command line: it moves the mouse,
//! clicks, drags, turns the wheel and presses keys, waits in seconds or in
//! frames, takes screenshots as PNG and leaves after the script or a
//! timeout. When the game stops, the bench writes a short summary instead
//! of the whole trace. The game has no window of its own: the surface of
//! DirectDraw lives in guest memory, so the bench is headless by design.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use crate::Cpu;

#[path = "bench_dots.rs"]
mod dots;

/// The bench completed its script or its timeout.
pub const EXIT_OK: i32 = 0;
/// The runtime stopped the game, for example on an instruction it does
/// not translate.
pub const EXIT_STOPPED: i32 = 2;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static BENCH: Mutex<Option<Bench>> = Mutex::new(None);

thread_local! {
    /// The blocks the thread that runs the game has executed.
    static BLOCKS: Cell<u64> = const { Cell::new(0) };
}

const TOP_SYSCALLS: usize = 8;
const BLOCK_CHECK_EVERY: u64 = 1024;
const DEFAULT_WIDTH: u32 = 640;
const DEFAULT_HEIGHT: u32 = 480;

/// A wait of the script: some time and some frames, both optional.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wait {
    seconds: f64,
    frames: u64,
}

/// One thing the script does.
#[derive(Clone, Debug, PartialEq)]
enum Op {
    Move { x: i32, y: i32 },
    Button { button: u32, down: bool },
    Wheel { delta: i32 },
    Key { code: u32, down: bool },
    Dot { region: [i32; 4], rgb: [u8; 3], tolerance: i16, near: Option<(i32, i32)> },
    Screenshot { name: String },
    Quit,
    Pass,
}

#[derive(Clone, Debug, PartialEq)]
struct Step {
    wait: Wait,
    op: Op,
}

#[derive(Clone, Debug, PartialEq)]
enum Timeout {
    None,
    Seconds(f64),
    Frames(u64),
}

#[derive(Clone, Debug, PartialEq)]
struct Script {
    steps: Vec<Step>,
    timeout: Timeout,
}

#[derive(Default)]
struct LastFrame {
    width: u32,
    height: u32,
    bpp: u32,
    raw: Vec<u8>,
}

struct Bench {
    out_dir: PathBuf,
    script: Script,
    next: usize,
    started: Instant,
    anchor_time: Instant,
    anchor_frame: u64,
    mode: (u32, u32),
    syscalls: HashMap<String, u64>,
    total_calls: u64,
    screenshots: Vec<String>,
    last_frame: LastFrame,
    done: bool,
}

/// Tells if a bench script is driving the game.
#[inline]
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Reads the bench script and installs the hook of the stopping game.
///
/// Called by the generated main before the game starts. Without
/// RECOMP_BENCH_SCRIPT in the environment the bench stays off.
pub fn install() {
    let Ok(path) = std::env::var("RECOMP_BENCH_SCRIPT") else {
        return;
    };
    if path.trim().is_empty() {
        return;
    }
    let out = match std::env::var_os("RECOMP_BENCH_OUT") {
        Some(value) => PathBuf::from(value),
        None => {
            eprintln!("s3-bench: RECOMP_BENCH_OUT is not set");
            std::process::exit(1);
        }
    };
    if let Err(error) = std::fs::create_dir_all(&out) {
        eprintln!("s3-bench: cannot create {}: {error}", out.display());
        std::process::exit(1);
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("s3-bench: cannot read script {path}: {error}");
            std::process::exit(1);
        }
    };
    let script = match parse(&text) {
        Ok(script) => script,
        Err(error) => {
            eprintln!("s3-bench: {path}: {error}");
            std::process::exit(1);
        }
    };
    let now = Instant::now();
    *BENCH.lock().unwrap() = Some(Bench {
        out_dir: out,
        script,
        next: 0,
        started: now,
        anchor_time: now,
        anchor_frame: 0,
        mode: (DEFAULT_WIDTH, DEFAULT_HEIGHT),
        syscalls: HashMap::new(),
        total_calls: 0,
        screenshots: Vec::new(),
        last_frame: LastFrame::default(),
        done: false,
    });
    FRAMES.store(0, Ordering::Relaxed);
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|place| format!("{}:{}", place.file(), place.line()))
            .unwrap_or_default();
        on_panic(info.payload(), &location);
    }));
    ACTIVE.store(true, Ordering::SeqCst);
}

/// Takes the size of the screen and runs the steps due at once.
pub fn attach(cpu: &mut Cpu) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut guard) = BENCH.lock() {
        if let Some(bench) = guard.as_mut() {
            bench.mode = (cpu.ddraw.width, cpu.ddraw.height);
        }
    }
    tick(cpu);
}

/// Checks the timeout on every block of the game.
///
/// The clock is read once every BLOCK_CHECK_EVERY blocks, so a run
/// without a bench script pays a single atomic load per block.
#[inline]
pub fn on_block() {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    // The count is of the thread that runs the game: the timeout is
    // checked every BLOCK_CHECK_EVERY blocks of its own.
    let count = BLOCKS.with(|blocks| {
        let value = blocks.get().wrapping_add(1);
        blocks.set(value);
        value
    });
    if count % BLOCK_CHECK_EVERY != 0 {
        return;
    }
    check_timeout();
}

/// Counts the calls of the system made by the game.
pub fn note_call(dll: &str, name: &str) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut guard) = BENCH.lock() {
        if let Some(bench) = guard.as_mut() {
            bench.total_calls += 1;
            *bench.syscalls.entry(format!("{dll}!{name}")).or_insert(0) += 1;
        }
    }
}

/// Counts a frame the game put on the screen and runs the script.
pub fn frame_presented(cpu: &mut Cpu) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    FRAMES.fetch_add(1, Ordering::Relaxed);
    tick(cpu);
}

/// Keeps the picture of the screen for the screenshots.
///
/// The copy of the whole screen is expensive and the bench does not need
/// it at every frame: the screenshot takes the picture of the screen when
/// it is taken.
pub fn keep_picture(cpu: &mut Cpu) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut guard) = BENCH.lock() {
        if let Some(bench) = guard.as_mut() {
            if !bench.done {
                if let Some((width, height, bpp)) =
                    crate::ddraw::primary_raw_copy(cpu, &mut bench.last_frame.raw)
                {
                    bench.last_frame.width = width;
                    bench.last_frame.height = height;
                    bench.last_frame.bpp = bpp;
                }
            }
        }
    }
}

/// Runs the steps of the script that are due, with the game in hand.
///
/// Called from the calls of the system and from the message pump: points
/// where the game gives control back to the runtime.
pub fn tick(cpu: &mut Cpu) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let now = Instant::now();
    let frames = FRAMES.load(Ordering::Relaxed);
    let Ok(mut guard) = BENCH.lock() else {
        return;
    };
    let Some(bench) = guard.as_mut() else {
        return;
    };
    if bench.done {
        return;
    }
    if let Some(reason) = timeout_reason(bench, now, frames) {
        finish_expected(Some(&*cpu), bench, &reason);
    }
    if advance_steps(cpu, bench, now, frames) {
        finish_expected(Some(&*cpu), bench, "script complete");
    }
}

fn advance_steps(cpu: &mut Cpu, bench: &mut Bench, now: Instant, frames: u64) -> bool {
    loop {
        if bench.next >= bench.script.steps.len() {
            return true;
        }
        let wait = bench.script.steps[bench.next].wait.clone();
        if !wait_ready(&wait, now, frames, bench.anchor_time, bench.anchor_frame) {
            return false;
        }
        let op = bench.script.steps[bench.next].op.clone();
        bench.anchor_time = now;
        bench.anchor_frame = frames;
        bench.next += 1;
        execute_op(cpu, bench, &op);
    }
}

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

fn check_timeout() {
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

fn timeout_reason(bench: &Bench, now: Instant, frames: u64) -> Option<String> {
    match bench.script.timeout {
        Timeout::None => None,
        Timeout::Seconds(seconds) => {
            let elapsed = now.saturating_duration_since(bench.started).as_secs_f64();
            (elapsed >= seconds).then(|| format!("timeout after {}", format_seconds(seconds)))
        }
        Timeout::Frames(limit) => (frames >= limit).then(|| format!("timeout after {limit} frames")),
    }
}

fn format_seconds(seconds: f64) -> String {
    if seconds.fract() == 0.0 {
        format!("{}s", seconds as u64)
    } else {
        format!("{seconds}s")
    }
}

fn wait_ready(wait: &Wait, now: Instant, frames: u64, anchor_time: Instant, anchor_frame: u64) -> bool {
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

fn execute_op(cpu: &mut Cpu, bench: &mut Bench, op: &Op) {
    match op {
        Op::Move { x, y } => {
            cpu.window.move_mouse(*x, *y);
            crate::dinput::notify_events(cpu);
        }
        Op::Button { button, down } => {
            cpu.window.button(*button, *down);
            crate::dinput::notify_events(cpu);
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

/// Writes the picture of the game, or a blank screen if none was drawn.
fn save_capture(cpu: Option<&Cpu>, bench: &mut Bench, path: &PathBuf) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "screen.png".to_string());
    let (width, height, pixels, origin) = match cpu.and_then(crate::ddraw::primary_picture) {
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

fn finish_expected(cpu: Option<&Cpu>, bench: &mut Bench, reason: &str) -> ! {
    let stop = bench.out_dir.join("stop.png");
    let note = save_capture(cpu, bench, &stop);
    bench.screenshots.push(note);
    let address = crate::CURRENT_EIP.load(Ordering::Relaxed);
    write_summary(bench, "completed", reason, address, "(none)");
    bench.done = true;
    std::process::exit(EXIT_OK);
}

fn on_panic(payload: &(dyn std::any::Any + Send), location: &str) -> ! {
    let message = payload
        .downcast_ref::<&str>()
        .map(|text| text.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic with no message".to_string());
    let reason = short_reason(&message);
    let address = crate::CURRENT_EIP.load(Ordering::Relaxed);
    let log = if location.is_empty() {
        message.clone()
    } else {
        format!("{message} (at {location})")
    };
    match BENCH.try_lock() {
        Ok(mut guard) => {
            if let Some(bench) = guard.as_mut() {
                if !bench.done {
                    let stop = bench.out_dir.join("stop.png");
                    let note = save_capture(None, bench, &stop);
                    bench.screenshots.push(note);
                    write_summary(bench, "stopped-by-runtime", &reason, address, &log);
                    bench.done = true;
                }
            }
        }
        Err(_) => write_fallback_summary(&reason, address, &log),
    }
    eprintln!("s3-bench: stopped by runtime: {reason}");
    std::process::exit(EXIT_STOPPED);
}

fn write_fallback_summary(reason: &str, address: u32, log: &str) {
    let out = match std::env::var_os("RECOMP_BENCH_OUT") {
        Some(value) => PathBuf::from(value),
        None => return,
    };
    let mut text = String::new();
    let _ = writeln!(text, "s3 bench summary");
    let _ = writeln!(text, "status: stopped-by-runtime");
    let _ = writeln!(text, "reason: {reason}");
    let _ = writeln!(text, "last_address: 0x{address:08X}");
    let _ = writeln!(text, "frames: {}", FRAMES.load(Ordering::Relaxed));
    let _ = writeln!(text, "screenshots:");
    let _ = writeln!(text, "  stop.png: 640x480 (blank, bench busy during the stop)");
    let _ = writeln!(text, "log: {log}");
    let _ = std::fs::write(out.join("summary.txt"), text);
    let blank = png(DEFAULT_WIDTH, DEFAULT_HEIGHT, &vec![0u8; (DEFAULT_WIDTH * DEFAULT_HEIGHT * 3) as usize]);
    let _ = std::fs::write(out.join("stop.png"), blank);
}

fn short_reason(message: &str) -> String {
    let head = message.split(',').next().unwrap_or(message).trim();
    let mut reason: String = head.chars().take(160).collect();
    if head.chars().count() > 160 {
        reason.push_str("...");
    }
    reason
}

fn write_summary(bench: &Bench, status: &str, reason: &str, address: u32, log: &str) {
    let mut top: Vec<(&String, &u64)> = bench.syscalls.iter().collect();
    top.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
    top.truncate(TOP_SYSCALLS);
    let mut text = String::new();
    let _ = writeln!(text, "s3 bench summary");
    let _ = writeln!(text, "status: {status}");
    let _ = writeln!(text, "reason: {reason}");
    let _ = writeln!(text, "last_address: 0x{address:08X}");
    let _ = writeln!(text, "frames: {}", FRAMES.load(Ordering::Relaxed));
    let _ = writeln!(text, "elapsed: {:.2}s", bench.started.elapsed().as_secs_f64());
    let _ = writeln!(text, "syscalls: {} total", bench.total_calls);
    for (name, count) in top {
        let _ = writeln!(text, "  {count} {name}");
    }
    let _ = writeln!(text, "screenshots:");
    for line in &bench.screenshots {
        let _ = writeln!(text, "  {line}");
    }
    let _ = writeln!(text, "log: {log}");
    if crate::win32::trace_enabled() {
        let _ = writeln!(text, "history: {}", crate::history());
        if let Ok(view) = crate::threads::VIEW.lock() {
            let _ = writeln!(text, "threads:\n{view}");
        }
    }
    if let Err(error) = std::fs::write(bench.out_dir.join("summary.txt"), text) {
        eprintln!("s3-bench: cannot write the summary: {error}");
    }
}

/// A PNG of a picture of the game: three bytes per pixel, row after row.
///
/// The PNG holds the colours uncompressed in the stored blocks of zlib:
/// no dependency is needed in the runtime and every reader takes it.
fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0);
        let start = y * row;
        if start >= rgb.len() {
            raw.extend(std::iter::repeat(0u8).take(row));
        } else {
            let end = (start + row).min(rgb.len());
            raw.extend_from_slice(&rgb[start..end]);
            raw.extend(std::iter::repeat(0u8).take(row - (end - start)));
        }
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0usize;
    loop {
        let take = (raw.len() - offset).min(65535);
        let last = offset + take >= raw.len();
        zlib.push(u8::from(last));
        zlib.extend_from_slice(&(take as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(take as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + take]);
        offset += take;
        if last {
            break;
        }
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn parse(text: &str) -> Result<Script, String> {
    let mut steps: Vec<Step> = Vec::new();
    let mut pending = Wait::default();
    let mut timeout = Timeout::None;
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let fail = |message: &str| format!("line {number}: {message}");
        match words[0] {
            "wait" => {
                let token = words
                    .get(1)
                    .ok_or_else(|| fail("wait needs a time or a number of frames"))?;
                let wait = parse_wait(token).map_err(|error| fail(&error))?;
                pending.seconds += wait.seconds;
                pending.frames += wait.frames;
            }
            "timeout" => {
                let token = words
                    .get(1)
                    .ok_or_else(|| fail("timeout needs a time or a number of frames"))?;
                let wait = parse_wait(token).map_err(|error| fail(&error))?;
                if !matches!(timeout, Timeout::None) {
                    return Err(fail("only one timeout for a script"));
                }
                timeout = if wait.frames > 0 && wait.seconds == 0.0 {
                    Timeout::Frames(wait.frames)
                } else if wait.frames == 0 {
                    Timeout::Seconds(wait.seconds)
                } else {
                    return Err(fail("timeout takes seconds or frames, not both"));
                };
            }
            "move" => {
                let (x, y) = parse_point(&words, 1).map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Move { x, y });
            }
            "click" => {
                let (x, y) = parse_point(&words, 1).map_err(|error| fail(&error))?;
                let button = parse_button(words.get(3).copied()).map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Move { x, y });
                push_next_frame(&mut steps, Op::Button { button, down: true });
                push_next_frame(&mut steps, Op::Button { button, down: false });
            }
            "mouse_down" | "mouse_up" => {
                let down = words[0] == "mouse_down";
                let at = if words.len() == 3 {
                    Some(parse_point(&words, 1).map_err(|error| fail(&error))?)
                } else if words.len() == 1 {
                    None
                } else {
                    return Err(fail("mouse_down and mouse_up take x y or nothing"));
                };
                if let Some((x, y)) = at {
                    push(&mut steps, &mut pending, Op::Move { x, y });
                }
                push(&mut steps, &mut pending, Op::Button { button: 1, down });
            }
            "drag" => {
                if words.len() < 5 {
                    return Err(fail("drag needs x1 y1 x2 y2 [button] [steps]"));
                }
                let x1 = parse_i32(words[1]).map_err(|error| fail(&error))?;
                let y1 = parse_i32(words[2]).map_err(|error| fail(&error))?;
                let x2 = parse_i32(words[3]).map_err(|error| fail(&error))?;
                let y2 = parse_i32(words[4]).map_err(|error| fail(&error))?;
                let (button, count) = parse_drag_tail(&words[5..]).map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Move { x: x1, y: y1 });
                push_next_frame(&mut steps, Op::Button { button, down: true });
                for step in 1..=count {
                    let fraction = step as f64 / count as f64;
                    let x = x1 + ((x2 - x1) as f64 * fraction).round() as i32;
                    let y = y1 + ((y2 - y1) as f64 * fraction).round() as i32;
                    push_next_frame(&mut steps, Op::Move { x, y });
                }
                push_next_frame(&mut steps, Op::Button { button, down: false });
            }
            "wheel" => {
                let delta = parse_i32(
                    words
                        .get(1)
                        .ok_or_else(|| fail("wheel needs the steps of the wheel"))?,
                )
                .map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Wheel { delta });
            }
            "dot" | "dotnear" => {
                let near = words[0] == "dotnear";
                let at = if near { 3 } else { 1 };
                if near && !(10..=11).contains(&words.len()) {
                    return Err(fail("dotnear takes x y x0 y0 x1 y1 r g b [tolerance]"));
                }
                if !near && !(8..=9).contains(&words.len()) {
                    return Err(fail("dot takes x0 y0 x1 y1 r g b [tolerance]"));
                }
                let number = |at: usize| -> Result<i32, String> {
                    parse_i32(words[at]).map_err(|error| fail(&error))
                };
                let near_at = if near {
                    Some((number(1)?, number(2)?))
                } else {
                    None
                };
                let region = [number(at)?, number(at + 1)?, number(at + 2)?, number(at + 3)?];
                let channel = |at: usize| -> Result<u8, String> {
                    u8::try_from(number(at)?).map_err(|_| fail("a colour channel is 0..255"))
                };
                let rgb = [channel(at + 4)?, channel(at + 5)?, channel(at + 6)?];
                let tolerance = if words.len() == at + 8 {
                    i16::try_from(number(at + 7)?).map_err(|_| fail("tolerance is 0..255"))?
                } else {
                    14
                };
                if tolerance < 0 || tolerance > 255 {
                    return Err(fail("tolerance is 0..255"));
                }
                push(
                    &mut steps,
                    &mut pending,
                    Op::Dot { region, rgb, tolerance, near: near_at },
                );
            }
            "key" | "key_down" | "key_up" => {
                let token = words.get(1).ok_or_else(|| fail("key needs a key code or a name"))?;
                let code = parse_key(token).map_err(|error| fail(&error))?;
                if words[0] != "key_up" {
                    push(&mut steps, &mut pending, Op::Key { code, down: true });
                }
                if words[0] != "key_down" {
                    push(&mut steps, &mut pending, Op::Key { code, down: false });
                }
            }
            "screenshot" => {
                let name = words
                    .get(1)
                    .ok_or_else(|| fail("screenshot needs a name"))?;
                if !valid_name(name) {
                    return Err(fail("a screenshot name takes only letters, digits, - and _"));
                }
                push(
                    &mut steps,
                    &mut pending,
                    Op::Screenshot {
                        name: name.to_string(),
                    },
                );
            }
            "quit" => push(&mut steps, &mut pending, Op::Quit),
            other => return Err(fail(&format!("unknown command: {other}"))),
        }
    }
    if pending.seconds > 0.0 || pending.frames > 0 {
        push(&mut steps, &mut pending, Op::Pass);
    }
    Ok(Script { steps, timeout })
}

fn push(steps: &mut Vec<Step>, pending: &mut Wait, op: Op) {
    steps.push(Step {
        wait: std::mem::take(pending),
        op,
    });
}

fn push_next_frame(steps: &mut Vec<Step>, op: Op) {
    steps.push(Step {
        wait: Wait {
            seconds: 0.0,
            frames: 1,
        },
        op,
    });
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
}

fn parse_wait(token: &str) -> Result<Wait, String> {
    let lower = token.to_ascii_lowercase();
    let fail = || format!("{token}: use a number with ms, s or f");
    if let Some(value) = lower.strip_suffix("ms") {
        let seconds = value.parse::<f64>().map_err(|_| fail())? / 1000.0;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(fail());
        }
        return Ok(Wait { seconds, frames: 0 });
    }
    if let Some(value) = lower.strip_suffix('s') {
        let seconds = value.parse::<f64>().map_err(|_| fail())?;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(fail());
        }
        return Ok(Wait { seconds, frames: 0 });
    }
    if let Some(value) = lower.strip_suffix('f') {
        let frames = value.parse::<u64>().map_err(|_| fail())?;
        return Ok(Wait { seconds: 0.0, frames });
    }
    Err(fail())
}

fn parse_i32(token: &str) -> Result<i32, String> {
    token
        .parse::<i32>()
        .map_err(|_| format!("{token}: a whole number is needed"))
}

fn parse_point(words: &[&str], at: usize) -> Result<(i32, i32), String> {
    let x = parse_i32(words.get(at).ok_or("x is missing")?)?;
    let y = parse_i32(words.get(at + 1).ok_or("y is missing")?)?;
    Ok((x, y))
}

fn parse_button_name(token: &str) -> Option<u32> {
    match token.to_ascii_lowercase().as_str() {
        "left" | "l" => Some(1),
        "right" | "r" => Some(2),
        "middle" | "m" => Some(3),
        _ => None,
    }
}

fn parse_button(token: Option<&str>) -> Result<u32, String> {
    let Some(token) = token else {
        return Ok(1);
    };
    if let Some(button) = parse_button_name(token) {
        return Ok(button);
    }
    match token {
        "1" => Ok(1),
        "2" => Ok(2),
        "3" => Ok(3),
        other => Err(format!("{other}: a button is left, right or middle")),
    }
}

fn parse_drag_tail(tail: &[&str]) -> Result<(u32, u32), String> {
    let mut index = 0usize;
    let mut button = 1u32;
    if index < tail.len() {
        if let Some(found) = parse_button_name(tail[index]) {
            button = found;
            index += 1;
        }
    }
    let mut count = 8u32;
    if index < tail.len() {
        count = tail[index]
            .parse::<u32>()
            .map_err(|_| format!("{}: the steps of the drag are a number", tail[index]))?;
        index += 1;
    }
    if index != tail.len() {
        return Err(format!("unexpected: {}", tail[index]));
    }
    if count == 0 || count > 1000 {
        return Err("the steps of a drag are from 1 to 1000".to_string());
    }
    Ok((button, count))
}

fn parse_key(token: &str) -> Result<u32, String> {
    let upper = token.to_ascii_uppercase();
    let named = match upper.as_str() {
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "BACKSPACE" | "BACK" => Some(0x08),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "SHIFT" => Some(0x10),
        "CTRL" | "CONTROL" => Some(0x11),
        "ALT" => Some(0x12),
        _ => None,
    };
    if let Some(code) = named {
        return Ok(code);
    }
    if let Some(rest) = upper.strip_prefix('F') {
        if let Ok(number) = rest.parse::<u32>() {
            if (1..=12).contains(&number) {
                return Ok(0x6F + number);
            }
        }
    }
    let numeric = if let Some(hex) = upper.strip_prefix("0X") {
        u32::from_str_radix(hex, 16).ok()
    } else {
        upper.parse::<u32>().ok()
    };
    if let Some(code) = numeric {
        return Ok(code);
    }
    let mut letters = upper.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        if letter.is_ascii_alphanumeric() {
            return Ok(letter as u32);
        }
    }
    Err(format!("{token}: unknown key"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_moves_and_presses_the_button() {
        let script = parse("click 320 240 right").unwrap();
        assert_eq!(script.steps.len(), 3);
        assert_eq!(script.steps[0].wait, Wait::default());
        assert_eq!(script.steps[0].op, Op::Move { x: 320, y: 240 });
        assert_eq!(
            script.steps[1].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(
            script.steps[1].op,
            Op::Button {
                button: 2,
                down: true
            }
        );
        assert_eq!(
            script.steps[2].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(
            script.steps[2].op,
            Op::Button {
                button: 2,
                down: false
            }
        );
        let waited = parse("wait 200ms\nclick 10 20").unwrap();
        assert_eq!(waited.steps.len(), 3);
        assert_eq!(
            waited.steps[0].wait,
            Wait {
                seconds: 0.2,
                frames: 0
            }
        );
        assert_eq!(
            waited.steps[1].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(
            waited.steps[2].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
    }

    #[test]
    fn waits_and_timeout_take_seconds_or_frames() {
        let script = parse("timeout 5s
wait 250ms
wait 2f
move 1 2
").unwrap();
        assert_eq!(script.timeout, Timeout::Seconds(5.0));
        assert_eq!(
            script.steps[0].wait,
            Wait {
                seconds: 0.25,
                frames: 2
            }
        );
        assert_eq!(script.steps[0].op, Op::Move { x: 1, y: 2 });
        let frames = parse("timeout 10f
key ENTER").unwrap();
        assert_eq!(frames.timeout, Timeout::Frames(10));
        assert_eq!(frames.steps[0].op, Op::Key { code: 0x0D, down: true });
        assert_eq!(frames.steps[1].op, Op::Key { code: 0x0D, down: false });
    }

    #[test]
    fn a_drag_walks_a_frame_at_a_time() {
        let script = parse("drag 0 0 10 20 left 2").unwrap();
        assert_eq!(script.steps[0].wait, Wait::default());
        assert_eq!(
            script.steps[0].op,
            Op::Move { x: 0, y: 0 }
        );
        assert_eq!(
            script.steps[1].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(
            script.steps[1].op,
            Op::Button {
                button: 1,
                down: true
            }
        );
        assert_eq!(
            script.steps[2].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(script.steps[2].op, Op::Move { x: 5, y: 10 });
        assert_eq!(
            script.steps[3].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(script.steps[3].op, Op::Move { x: 10, y: 20 });
        assert_eq!(
            script.steps[4].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(
            script.steps[4].op,
            Op::Button {
                button: 1,
                down: false
            }
        );
    }

    #[test]
    fn the_wheel_takes_its_delta() {
        let script = parse("wheel -120").unwrap();
        assert_eq!(script.steps[0].op, Op::Wheel { delta: -120 });
    }

    #[test]
    fn bad_lines_are_refused_with_the_number() {
        assert!(parse("jump 1 2").unwrap_err().contains("line 1"));
        assert!(parse("screenshot ../x").unwrap_err().contains("line 1"));
        assert!(parse("timeout 1s
timeout 2s").unwrap_err().contains("line 2"));
        assert!(parse("wait soon").is_err());
    }

    #[test]
    fn keys_have_names_and_codes() {
        assert_eq!(parse_key("ENTER").unwrap(), 0x0D);
        assert_eq!(parse_key("f3").unwrap(), 0x72);
        assert_eq!(parse_key("0x41").unwrap(), 0x41);
        assert_eq!(parse_key("a").unwrap(), 0x41);
        assert_eq!(parse_key("64").unwrap(), 64);
        assert!(parse_key("nonesuch").is_err());
    }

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
    fn click_interleaves_move_and_button_across_frames() {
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

        assert!(!advance_steps(&mut cpu, &mut bench, now, 1));
        assert_eq!(drain(&mut cpu), [(0x0201, 1, place)]);

        assert!(advance_steps(&mut cpu, &mut bench, now, 2));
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

    #[test]
    fn dot_and_dotnear_keep_single_step() {
        let dot = parse("dot 10 20 30 40 56 252 136").unwrap();
        assert_eq!(dot.steps.len(), 1);
        assert_eq!(
            dot.steps[0].op,
            Op::Dot {
                region: [10, 20, 30, 40],
                rgb: [56, 252, 136],
                tolerance: 14,
                near: None,
            }
        );

        let near = parse("dotnear 15 25 10 20 30 40 56 252 136 10").unwrap();
        assert_eq!(near.steps.len(), 1);
        assert_eq!(
            near.steps[0].op,
            Op::Dot {
                region: [10, 20, 30, 40],
                rgb: [56, 252, 136],
                tolerance: 10,
                near: Some((15, 25)),
            }
        );
    }

    #[test]
    fn a_png_of_a_pixel_is_well_formed() {
        let data = png(2, 1, &[255, 0, 0, 0, 255, 0]);
        assert_eq!(&data[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&data[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes([data[16], data[17], data[18], data[19]]), 2);
        assert_eq!(u32::from_be_bytes([data[20], data[21], data[22], data[23]]), 1);
        let tail = &data[data.len() - 12..];
        assert_eq!(&tail[4..8], b"IEND");
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
}
