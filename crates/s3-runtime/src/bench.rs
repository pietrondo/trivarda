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
    /// The button of the launcher, that the guest draws with the font of
    /// the game: the rectangle is in the pixels of the game.
    LauncherButton { rect: [i32; 4], hovered: bool, text: String },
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


#[path = "bench_report.rs"]
mod bench_report;
#[path = "bench_run.rs"]
mod bench_run;
#[path = "bench_script.rs"]
mod bench_script;

use self::bench_report::*;
pub use self::bench_run::finish_normal;
use self::bench_run::*;
use self::bench_script::*;
