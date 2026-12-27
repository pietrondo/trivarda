//! Software PCM mixer and host audio output for DirectSound.
//!
//! Zero external dependencies: mixes 8-bit unsigned and 16-bit signed mono or
//! stereo PCM voices in pure Rust with linear-interpolated resampling, volume
//! and pan attenuation in DirectSound millibels, and outputs stereo 44.1 kHz
//! 16-bit PCM via `winmm` `waveOut` on Windows. In headless bench runs (or
//! when `RECOMP_NO_AUDIO` is set / no audio device is present), voices advance
//! cleanly on wall-clock time so playback cursors and status remain accurate.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

/// Host mixer output sample rate in Hz.
pub const OUTPUT_RATE: u32 = 44_100;
/// Host mixer output channel count (stereo).
pub const OUTPUT_CHANNELS: u16 = 2;

/// DirectSound buffer status bit: buffer is currently playing.
pub const DSBSTATUS_PLAYING: u32 = 0x1;
/// DirectSound buffer status bit: buffer is looping.
pub const DSBSTATUS_LOOPING: u32 = 0x4;
/// DirectSound Play flag: loop when reaching the end of the buffer.
pub const DSBPLAY_LOOPING: u32 = 0x1;

const MIN_VOLUME_MB: i32 = -10_000;
const MIN_PAN_MB: i32 = -10_000;
const MAX_PAN_MB: i32 = 10_000;
const WRITE_CURSOR_LEAD_BYTES: u32 = 2_048;


/// Decoded PCM `WAVEFORMATEX` parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveFormat {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub block_align: u16,
}

impl Default for WaveFormat {
    fn default() -> Self {
        Self {
            channels: 2,
            sample_rate: 22_050,
            bits_per_sample: 16,
            block_align: 4,
        }
    }
}

impl WaveFormat {
    /// Parses an 18-byte `WAVEFORMATEX` structure, clamping unsupported values
    /// to safe PCM defaults.
    pub fn from_bytes(raw: &[u8; 18]) -> Self {
        let channels = u16::from_le_bytes([raw[2], raw[3]]);
        let sample_rate = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
        let block_align = u16::from_le_bytes([raw[12], raw[13]]);
        let bits_per_sample = u16::from_le_bytes([raw[14], raw[15]]);

        let channels = if channels == 1 || channels == 2 {
            channels
        } else {
            2
        };
        let bits_per_sample = if bits_per_sample == 8 || bits_per_sample == 16 {
            bits_per_sample
        } else {
            16
        };
        let sample_rate = if (100..=192_000).contains(&sample_rate) {
            sample_rate
        } else {
            22_050
        };
        let computed_align = channels * (bits_per_sample / 8);
        let block_align = if block_align == computed_align {
            block_align
        } else {
            computed_align
        };

        Self {
            channels,
            sample_rate,
            bits_per_sample,
            block_align,
        }
    }

    pub fn bytes_per_sample(self) -> usize {
        (self.bits_per_sample / 8).max(1) as usize
    }

    pub fn frame_bytes(self) -> usize {
        self.block_align.max(1) as usize
    }
}


/// Manages the shared software mixer and optional host audio output thread.
pub struct AudioEngine {
    pub state: Arc<Mutex<MixerState>>,
    started: bool,
    output_active: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(MixerState::new())),
            started: false,
            output_active: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    pub fn output_active(&self) -> bool {
        self.output_active.load(Ordering::Acquire)
    }

    pub fn set_master_volume(&mut self, percent: u8) {
        if let Ok(mut state) = self.state.lock() {
            state.set_master_volume(percent);
        }
    }

    /// Lazily opens host audio output on first playback unless running headless.
    pub fn ensure_started(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        if cfg!(test) || crate::bench::active() || std::env::var_os("RECOMP_NO_AUDIO").is_some() {
            return;
        }
        #[cfg(windows)]
        {
            let state = Arc::clone(&self.state);
            let active = Arc::clone(&self.output_active);
            let stop = Arc::clone(&self.stop_flag);
            self.worker = std::thread::Builder::new()
                .name("s3-audio".to_string())
                .spawn(move || audio_output::run_winmm_output(state, active, stop))
                .ok();
        }
        #[cfg(target_os = "linux")]
        {
            let state = Arc::clone(&self.state);
            let active = Arc::clone(&self.output_active);
            let stop = Arc::clone(&self.stop_flag);
            self.worker = std::thread::Builder::new()
                .name("s3-audio".to_string())
                .spawn(move || audio_output::run_linux_output(state, active, stop))
                .ok();
        }
    }

    /// Advances cursors by wall-clock time when no hardware thread is running.
    pub fn poll_if_silent(&self) {
        if self.output_active() {
            return;
        }
        if let Ok(mut state) = self.state.lock() {
            state.poll_silent();
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}


/// Advances the mixer with the clock of the wall, until the engine stops.
///
/// The machines that have no player of the sound still have to let the
/// sounds end: the game waits for the end of a track.
pub fn advance_without_device(
    state: &Arc<Mutex<MixerState>>,
    active: &AtomicBool,
    stop: &AtomicBool,
) {
    active.store(true, Ordering::Release);
    if let Ok(mut mixer) = state.lock() {
        mixer.reset_clock();
    }
    while !stop.load(Ordering::Acquire) {
        if let Ok(mut mixer) = state.lock() {
            mixer.poll_silent();
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    active.store(false, Ordering::Release);
}

#[path = "audio_mixer.rs"]
mod audio_mixer;
#[path = "audio_output.rs"]
mod audio_output;

pub use audio_mixer::MixerState;
