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

#[derive(Clone, Debug)]
struct Voice {
    sample_id: usize,
    primary: bool,
    format: WaveFormat,
    frequency: u32,
    volume_mb: i32,
    pan_mb: i32,
    playing: bool,
    looping: bool,
    /// 32.32 fixed-point frame position inside the sample store.
    position_fp: u64,
}

fn initial_master_volume() -> u8 {
    std::env::var("RECOMP_AUDIO_VOLUME")
        .ok()
        .and_then(|value| value.trim().parse::<i32>().ok())
        .map(|value| value.clamp(0, 100) as u8)
        .unwrap_or(100)
}

/// Shared mixer state holding sample stores and active playback voices.
pub struct MixerState {
    samples: Vec<Vec<u8>>,
    voices: Vec<Voice>,
    last_silent_tick: Instant,
    pub master_volume: u8,
    pub mixed_frames: u64,
}

impl MixerState {
    pub fn new() -> Self {
        Self {
            samples: Vec::new(),
            voices: Vec::new(),
            last_silent_tick: Instant::now(),
            master_volume: initial_master_volume(),
            mixed_frames: 0,
        }
    }

    pub fn set_master_volume(&mut self, percent: u8) {
        self.master_volume = percent.min(100);
    }

    /// Creates a new sample store and voice, returning the voice ID.
    pub fn add_buffer(&mut self, length: usize, format: WaveFormat, primary: bool) -> usize {
        let sample_id = self.samples.len();
        self.samples.push(vec![0u8; length]);
        let voice_id = self.voices.len();
        self.voices.push(Voice {
            sample_id,
            primary,
            format,
            frequency: format.sample_rate,
            volume_mb: 0,
            pan_mb: 0,
            playing: false,
            looping: false,
            position_fp: 0,
        });
        voice_id
    }

    /// Creates a new voice sharing the underlying sample bytes of `original`.
    pub fn duplicate_voice(&mut self, original: usize) -> Option<usize> {
        let source = self.voices.get(original)?.clone();
        let voice_id = self.voices.len();
        self.voices.push(Voice {
            sample_id: source.sample_id,
            primary: false,
            format: source.format,
            frequency: source.frequency,
            volume_mb: source.volume_mb,
            pan_mb: source.pan_mb,
            playing: false,
            looping: false,
            position_fp: 0,
        });
        Some(voice_id)
    }

    /// Adds the samples of a track, ready to be played.
    pub fn add_pcm(&mut self, samples: Vec<u8>, format: WaveFormat) -> usize {
        let voice_id = self.add_buffer(samples.len(), format, false);
        if let Some(sample_id) = self.voices.get(voice_id).map(|voice| voice.sample_id) {
            if let Some(store) = self.samples.get_mut(sample_id) {
                *store = samples;
            }
        }
        voice_id
    }

    /// Says if a voice is still playing.
    pub fn voice_playing(&self, voice_id: usize) -> bool {
        self.voices.get(voice_id).map(|voice| voice.playing).unwrap_or(false)
    }

    /// The rate of the samples of a voice.
    pub fn voice_rate(&self, voice_id: usize) -> u32 {
        self.voices
            .get(voice_id)
            .map(|voice| voice.format.sample_rate)
            .unwrap_or(0)
    }

    /// How many bytes of samples a voice has.
    pub fn voice_bytes(&self, voice_id: usize) -> u32 {
        let Some(voice) = self.voices.get(voice_id) else {
            return 0;
        };
        self.samples
            .get(voice.sample_id)
            .map(|data| data.len() as u32)
            .unwrap_or(0)
    }

    pub fn resize_sample(&mut self, voice_id: usize, length: usize) {
        if let Some(sample_id) = self.voices.get(voice_id).map(|voice| voice.sample_id) {
            if let Some(store) = self.samples.get_mut(sample_id) {
                store.resize(length, 0);
            }
        }
    }

    pub fn write_sample_slice(&mut self, voice_id: usize, offset: usize, data: &[u8]) {
        let Some(sample_id) = self.voices.get(voice_id).map(|voice| voice.sample_id) else {
            return;
        };
        let Some(store) = self.samples.get_mut(sample_id) else {
            return;
        };
        if offset >= store.len() || data.is_empty() {
            return;
        }
        let take = data.len().min(store.len() - offset);
        store[offset..offset + take].copy_from_slice(&data[..take]);
    }

    pub fn set_format(&mut self, voice_id: usize, format: WaveFormat) {
        if let Some(voice) = self.voices.get_mut(voice_id) {
            voice.format = format;
            voice.frequency = format.sample_rate;
        }
    }

    pub fn set_volume(&mut self, voice_id: usize, volume_mb: i32) {
        if let Some(voice) = self.voices.get_mut(voice_id) {
            voice.volume_mb = volume_mb.clamp(MIN_VOLUME_MB, 0);
        }
    }

    pub fn set_pan(&mut self, voice_id: usize, pan_mb: i32) {
        if let Some(voice) = self.voices.get_mut(voice_id) {
            voice.pan_mb = pan_mb.clamp(MIN_PAN_MB, MAX_PAN_MB);
        }
    }

    pub fn set_frequency(&mut self, voice_id: usize, frequency: u32) {
        if let Some(voice) = self.voices.get_mut(voice_id) {
            voice.frequency = if frequency == 0 {
                voice.format.sample_rate
            } else {
                frequency.clamp(100, 100_000)
            };
        }
    }

    pub fn set_position(&mut self, voice_id: usize, byte_offset: u32) {
        let Some(voice) = self.voices.get_mut(voice_id) else {
            return;
        };
        let frame_bytes = voice.format.frame_bytes();
        let sample_len = self
            .samples
            .get(voice.sample_id)
            .map(|data| data.len())
            .unwrap_or(0);
        let total_frames = sample_len / frame_bytes;
        if total_frames == 0 {
            voice.position_fp = 0;
            return;
        }
        let frame = (byte_offset as usize / frame_bytes) % total_frames;
        voice.position_fp = (frame as u64) << 32;
    }

    pub fn play(&mut self, voice_id: usize, looping: bool) {
        if let Some(voice) = self.voices.get_mut(voice_id) {
            voice.playing = true;
            voice.looping = looping;
        }
    }

    pub fn stop(&mut self, voice_id: usize) {
        if let Some(voice) = self.voices.get_mut(voice_id) {
            voice.playing = false;
            voice.looping = false;
        }
    }

    pub fn status(&self, voice_id: usize) -> u32 {
        let Some(voice) = self.voices.get(voice_id) else {
            return 0;
        };
        if !voice.playing {
            return 0;
        }
        if voice.looping {
            DSBSTATUS_PLAYING | DSBSTATUS_LOOPING
        } else {
            DSBSTATUS_PLAYING
        }
    }

    pub fn cursors(&self, voice_id: usize) -> (u32, u32) {
        let Some(voice) = self.voices.get(voice_id) else {
            return (0, 0);
        };
        let sample_len = self
            .samples
            .get(voice.sample_id)
            .map(|data| data.len())
            .unwrap_or(0);
        let frame_bytes = voice.format.frame_bytes();
        if sample_len < frame_bytes {
            return (0, 0);
        }
        let usable_bytes = (sample_len / frame_bytes) * frame_bytes;
        let frame = (voice.position_fp >> 32) as usize;
        let play_bytes = (frame * frame_bytes) % usable_bytes;
        let write_bytes = if voice.playing {
            let lead = (WRITE_CURSOR_LEAD_BYTES as usize).min(usable_bytes / 2);
            let aligned_lead = (lead / frame_bytes) * frame_bytes;
            (play_bytes + aligned_lead) % usable_bytes
        } else {
            play_bytes
        };
        (play_bytes as u32, write_bytes as u32)
    }

    /// Returns a copy of a slice of a voice's sample store (for tests/diagnostics).
    #[cfg(test)]
    pub fn sample_bytes(&self, voice_id: usize) -> Option<Vec<u8>> {
        let sample_id = self.voices.get(voice_id)?.sample_id;
        self.samples.get(sample_id).cloned()
    }

    /// Mixes all active non-primary playing voices into interleaved stereo `i16`
    /// samples at `OUTPUT_RATE`.
    pub fn mix_into(&mut self, out: &mut [i16]) {
        out.fill(0);
        let frames = out.len() / OUTPUT_CHANNELS as usize;
        if frames == 0 {
            return;
        }
        let mut accum = vec![0i32; frames * 2];

        for voice in &mut self.voices {
            if !voice.playing || voice.primary {
                continue;
            }
            let Some(data) = self.samples.get(voice.sample_id) else {
                voice.playing = false;
                continue;
            };
            let frame_bytes = voice.format.frame_bytes();
            let total_frames = data.len() / frame_bytes;
            if total_frames == 0 {
                voice.playing = false;
                continue;
            }

            let (left_gain, right_gain) = gains(voice.volume_mb, voice.pan_mb);
            let master = self.master_volume as f32 / 100.0;
            let left_gain = left_gain * master;
            let right_gain = right_gain * master;
            let step_fp = ((voice.frequency as u64) << 32) / OUTPUT_RATE as u64;
            let limit_fp = (total_frames as u64) << 32;

            for frame_idx in 0..frames {
                if voice.position_fp >= limit_fp {
                    if voice.looping {
                        voice.position_fp %= limit_fp;
                    } else {
                        voice.position_fp = 0;
                        voice.playing = false;
                        break;
                    }
                }
                if self.master_volume > 0 {
                    let index = (voice.position_fp >> 32) as usize;
                    let frac = ((voice.position_fp & 0xFFFF_FFFF) as f32) / 4_294_967_296.0;
                    let next_index = if index + 1 < total_frames {
                        index + 1
                    } else if voice.looping {
                        0
                    } else {
                        index
                    };

                    let (l0, r0) = read_frame(data, voice.format, index);
                    let (l1, r1) = read_frame(data, voice.format, next_index);
                    let left = l0 + (l1 - l0) * frac;
                    let right = r0 + (r1 - r0) * frac;

                    let at = frame_idx * 2;
                    accum[at] += (left * left_gain) as i32;
                    accum[at + 1] += (right * right_gain) as i32;
                }

                voice.position_fp = voice.position_fp.saturating_add(step_fp);
                if voice.position_fp >= limit_fp {
                    if voice.looping {
                        voice.position_fp %= limit_fp;
                    } else {
                        voice.position_fp = 0;
                        voice.playing = false;
                        break;
                    }
                }
            }
        }

        for (dst, &sample) in out.iter_mut().zip(accum.iter()) {
            *dst = sample.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        }
        self.mixed_frames = self.mixed_frames.saturating_add(frames as u64);
    }

    /// Forgets the time of the last poll, so the mixer starts again from
    /// now.
    pub fn reset_clock(&mut self) {
        self.last_silent_tick = Instant::now();
    }

    /// Advances playing voices based on elapsed wall-clock time when no host
    /// audio output thread is draining the mixer.
    pub fn poll_silent(&mut self) {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_silent_tick);
        self.last_silent_tick = now;
        let secs = elapsed.as_secs_f64();
        if secs <= 0.0 {
            return;
        }
        for voice in &mut self.voices {
            if !voice.playing {
                continue;
            }
            let Some(data) = self.samples.get(voice.sample_id) else {
                voice.playing = false;
                continue;
            };
            let frame_bytes = voice.format.frame_bytes();
            let total_frames = data.len() / frame_bytes;
            if total_frames == 0 {
                voice.playing = false;
                continue;
            }
            let advance = (secs * voice.frequency as f64 * 4_294_967_296.0) as u64;
            let limit_fp = (total_frames as u64) << 32;
            let next = voice.position_fp.saturating_add(advance);
            if next >= limit_fp {
                if voice.looping {
                    voice.position_fp = next % limit_fp;
                } else {
                    voice.position_fp = 0;
                    voice.playing = false;
                }
            } else {
                voice.position_fp = next;
            }
        }
    }
}

fn gains(volume_mb: i32, pan_mb: i32) -> (f32, f32) {
    let volume = if volume_mb <= MIN_VOLUME_MB {
        0.0
    } else {
        10f32.powf(volume_mb as f32 / 2_000.0)
    };
    let left_pan = if pan_mb >= MAX_PAN_MB {
        0.0
    } else if pan_mb > 0 {
        10f32.powf(-(pan_mb as f32) / 2_000.0)
    } else {
        1.0
    };
    let right_pan = if pan_mb <= MIN_PAN_MB {
        0.0
    } else if pan_mb < 0 {
        10f32.powf(pan_mb as f32 / 2_000.0)
    } else {
        1.0
    };
    (volume * left_pan, volume * right_pan)
}

fn read_frame(data: &[u8], format: WaveFormat, frame_index: usize) -> (f32, f32) {
    let base = frame_index * format.frame_bytes();
    let sample_bytes = format.bytes_per_sample();
    let read_one = |offset: usize| -> f32 {
        match format.bits_per_sample {
            8 => (data[offset] as i32 - 128) as f32 * 256.0,
            _ => i16::from_le_bytes([data[offset], data[offset + 1]]) as f32,
        }
    };
    let left = read_one(base);
    let right = if format.channels == 2 {
        read_one(base + sample_bytes)
    } else {
        left
    };
    (left, right)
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
                .spawn(move || run_winmm_output(state, active, stop))
                .ok();
        }
        #[cfg(target_os = "linux")]
        {
            let state = Arc::clone(&self.state);
            let active = Arc::clone(&self.output_active);
            let stop = Arc::clone(&self.stop_flag);
            self.worker = std::thread::Builder::new()
                .name("s3-audio".to_string())
                .spawn(move || run_linux_output(state, active, stop))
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

#[cfg(windows)]
fn run_winmm_output(
    state: Arc<Mutex<MixerState>>,
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) {
    use std::ffi::c_void;
    use std::ptr;
    use std::time::Duration;

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WAVE_FORMAT_PCM: u16 = 1;
    const CALLBACK_NULL: u32 = 0;
    const WHDR_DONE: u32 = 0x0000_0001;
    const BUFFER_COUNT: usize = 4;
    const BUFFER_FRAMES: usize = 1024;
    const BUFFER_SAMPLES: usize = BUFFER_FRAMES * OUTPUT_CHANNELS as usize;
    const BUFFER_BYTES: u32 = (BUFFER_SAMPLES * std::mem::size_of::<i16>()) as u32;

    #[repr(C)]
    struct WaveFormatEx {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        lp_data: *mut u8,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        dw_loops: u32,
        lp_next: *mut WaveHdr,
        reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            phwo: *mut *mut c_void,
            device_id: u32,
            pwfx: *const WaveFormatEx,
            callback: usize,
            instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn waveOutPrepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutWrite(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutUnprepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutReset(hwo: *mut c_void) -> u32;
        fn waveOutClose(hwo: *mut c_void) -> u32;
    }

    let block_align = OUTPUT_CHANNELS * 2;
    let format = WaveFormatEx {
        format_tag: WAVE_FORMAT_PCM,
        channels: OUTPUT_CHANNELS,
        samples_per_sec: OUTPUT_RATE,
        avg_bytes_per_sec: OUTPUT_RATE * block_align as u32,
        block_align,
        bits_per_sample: 16,
        cb_size: 0,
    };
    let mut handle: *mut c_void = ptr::null_mut();
    // SAFETY: Valid `WaveFormatEx` and output handle pointer.
    let rc = unsafe {
        waveOutOpen(
            &mut handle,
            WAVE_MAPPER,
            &format,
            0,
            0,
            CALLBACK_NULL,
        )
    };
    if rc != 0 || handle.is_null() {
        return;
    }

    let header_size = std::mem::size_of::<WaveHdr>() as u32;
    let mut buffers: Vec<Box<[i16; BUFFER_SAMPLES]>> = (0..BUFFER_COUNT)
        .map(|_| Box::new([0i16; BUFFER_SAMPLES]))
        .collect();
    let mut headers: Vec<Box<WaveHdr>> = buffers
        .iter_mut()
        .map(|buf| {
            Box::new(WaveHdr {
                lp_data: buf.as_mut_ptr() as *mut u8,
                dw_buffer_length: BUFFER_BYTES,
                dw_bytes_recorded: 0,
                dw_user: 0,
                dw_flags: 0,
                dw_loops: 0,
                lp_next: ptr::null_mut(),
                reserved: 0,
            })
        })
        .collect();

    let mut prepared = Vec::new();
    for (idx, hdr) in headers.iter_mut().enumerate() {
        // SAFETY: `hdr` and its backing `buffers[idx]` stay pinned in `Box` allocations.
        if unsafe { waveOutPrepareHeader(handle, hdr.as_mut(), header_size) } == 0 {
            prepared.push(idx);
        }
    }
    if prepared.is_empty() {
        // SAFETY: Valid open waveOut handle.
        unsafe {
            waveOutClose(handle);
        }
        return;
    }

    active.store(true, Ordering::Release);
    // Prime every prepared buffer so playback starts immediately.
    for &idx in &prepared {
        if let Ok(mut mixer) = state.lock() {
            mixer.mix_into(&mut buffers[idx][..]);
        }
        // SAFETY: Buffer is prepared and owned for the lifetime of this worker.
        unsafe {
            waveOutWrite(handle, headers[idx].as_mut(), header_size);
        }
    }

    while !stop.load(Ordering::Acquire) {
        for &idx in &prepared {
            // SAFETY: Header belongs to this worker thread; winmm sets `WHDR_DONE`.
            let flags = unsafe { ptr::read_volatile(&headers[idx].dw_flags) };
            if flags & WHDR_DONE != 0 {
                if let Ok(mut mixer) = state.lock() {
                    mixer.mix_into(&mut buffers[idx][..]);
                }
                // SAFETY: Completed buffer is resubmitted to `waveOut`.
                unsafe {
                    waveOutWrite(handle, headers[idx].as_mut(), header_size);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }

    active.store(false, Ordering::Release);
    // SAFETY: Stop playback, unprepare headers, and close the device before freeing boxes.
    unsafe {
        waveOutReset(handle);
        for &idx in &prepared {
            waveOutUnprepareHeader(handle, headers[idx].as_mut(), header_size);
        }
        waveOutClose(handle);
    }
}

#[cfg(target_os = "linux")]
fn run_linux_output(
    state: Arc<Mutex<MixerState>>,
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    const BUFFER_FRAMES: usize = 1024;

    /// The players of the sound of the machine: they read the samples from
    /// their input.
    fn players() -> Vec<(&'static str, Vec<String>)> {
        let rate = OUTPUT_RATE.to_string();
        let channels = OUTPUT_CHANNELS.to_string();
        vec![
            (
                "paplay",
                vec![
                    "--raw".to_string(),
                    "--rate".into(),
                    rate.clone(),
                    "--channels".into(),
                    channels.clone(),
                    "--format".into(),
                    "s16le".to_string(),
                ],
            ),
            (
                "aplay",
                vec![
                    "-f".to_string(),
                    "S16_LE".to_string(),
                    "-r".into(),
                    rate,
                    "-c".into(),
                    channels,
                    "-".to_string(),
                ],
            ),
        ]
    }

    let mut samples = vec![0i16; BUFFER_FRAMES * OUTPUT_CHANNELS as usize];
    let mut bytes: Vec<u8> = Vec::with_capacity(samples.len() * 2);
    let mut child = None;
    let mut input = None;
    for (name, args) in players() {
        let Ok(mut spawned) = Command::new(name).args(&args).stdin(Stdio::piped()).spawn() else {
            continue;
        };
        let Some(mut stdin) = spawned.stdin.take() else {
            continue;
        };
        // A player that dies at once is of no use: the samples it would read
        // have nowhere to go. The first block of samples is the test.
        bytes.clear();
        for sample in &samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        if stdin.write_all(&bytes).is_err() {
            let _ = spawned.kill();
            continue;
        }
        std::thread::sleep(Duration::from_millis(50));
        if spawned.try_wait().ok().flatten().is_some() {
            // The player is gone: the next one has a try.
            let _ = spawned.kill();
            continue;
        }
        child = Some(spawned);
        input = Some(stdin);
        break;
    }
    let (Some(mut child), Some(mut input)) = (child, input) else {
        // The machine has no player of the sound: the mixer goes on with
        // the clock of the wall, so the sounds end and the game is not
        // left waiting for the end of a track.
        advance_without_device(&state, &active, &stop);
        return;
    };

    active.store(true, Ordering::Release);
    let started = Instant::now();
    let mut written: u64 = 0;
    while !stop.load(Ordering::Acquire) {
        {
            let Ok(mut mixer) = state.lock() else {
                break;
            };
            mixer.mix_into(&mut samples);
        }
        bytes.clear();
        for sample in &samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        if input.write_all(&bytes).is_err() {
            break;
        }
        written += samples.len() as u64 / OUTPUT_CHANNELS as u64;
        // The samples go out at the rate of the machine.
        let due = started + Duration::from_secs_f64(written as f64 / OUTPUT_RATE as f64);
        let now = Instant::now();
        if due > now {
            std::thread::sleep(due - now);
        }
    }
    active.store(false, Ordering::Release);
    let _ = child.kill();
    let _ = child.wait();
    // The player is gone: the mixer goes on with the clock of the wall.
    advance_without_device(&state, &active, &stop);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_16bit_mono_and_stereo_with_volume_and_pan() {
        let mut mixer = MixerState::new();
        let mono_fmt = WaveFormat {
            channels: 1,
            sample_rate: OUTPUT_RATE,
            bits_per_sample: 16,
            block_align: 2,
        };
        let voice = mixer.add_buffer(8, mono_fmt, false);
        let mut raw = Vec::new();
        for sample in [10_000i16, 10_000, 10_000, 10_000] {
            raw.extend_from_slice(&sample.to_le_bytes());
        }
        mixer.write_sample_slice(voice, 0, &raw);
        mixer.play(voice, true);

        let mut out = [0i16; 4];
        mixer.mix_into(&mut out);
        assert_eq!(out, [10_000, 10_000, 10_000, 10_000]);

        // -600 mB is ~0.501x amplitude.
        mixer.set_volume(voice, -600);
        mixer.mix_into(&mut out);
        assert!((out[0] - 5011).abs() <= 2, "got {}", out[0]);
        assert!((out[1] - 5011).abs() <= 2, "got {}", out[1]);

        // Hard left pan silences right channel.
        mixer.set_volume(voice, 0);
        mixer.set_pan(voice, -10_000);
        mixer.mix_into(&mut out);
        assert_eq!(out[0], 10_000);
        assert_eq!(out[1], 0);

        // Hard right pan silences left channel.
        mixer.set_pan(voice, 10_000);
        mixer.mix_into(&mut out);
        assert_eq!(out[0], 0);
        assert_eq!(out[1], 10_000);
    }

    #[test]
    fn mixes_8bit_unsigned_pcm_centered_at_128() {
        let mut mixer = MixerState::new();
        let fmt = WaveFormat {
            channels: 1,
            sample_rate: OUTPUT_RATE,
            bits_per_sample: 8,
            block_align: 1,
        };
        let voice = mixer.add_buffer(3, fmt, false);
        mixer.write_sample_slice(voice, 0, &[128, 255, 0]);
        mixer.play(voice, false);
        let mut out = [0i16; 6];
        mixer.mix_into(&mut out);
        assert_eq!(out[0], 0);
        assert!(out[2] > 30_000, "expected strong positive peak, got {}", out[2]);
        assert!(out[4] < -30_000, "expected strong negative peak, got {}", out[4]);
    }

    #[test]
    fn advances_cursor_loops_or_stops_at_end() {
        let mut mixer = MixerState::new();
        let fmt = WaveFormat {
            channels: 1,
            sample_rate: OUTPUT_RATE,
            bits_per_sample: 16,
            block_align: 2,
        };
        let oneshot = mixer.add_buffer(4, fmt, false);
        mixer.write_sample_slice(oneshot, 0, &[0x00, 0x10, 0x00, 0x20]);
        mixer.play(oneshot, false);
        assert_eq!(mixer.status(oneshot), DSBSTATUS_PLAYING);

        let mut out = [0i16; 8];
        mixer.mix_into(&mut out);
        assert_eq!(mixer.status(oneshot), 0);
        assert_eq!(mixer.cursors(oneshot).0, 0);

        let looped = mixer.add_buffer(4, fmt, false);
        mixer.write_sample_slice(looped, 0, &[0x00, 0x10, 0x00, 0x20]);
        mixer.play(looped, true);
        assert_eq!(mixer.status(looped), DSBSTATUS_PLAYING | DSBSTATUS_LOOPING);
        mixer.mix_into(&mut out);
        assert_eq!(mixer.status(looped), DSBSTATUS_PLAYING | DSBSTATUS_LOOPING);
    }

    #[test]
    fn duplicate_voice_shares_samples_with_independent_playback() {
        let mut mixer = MixerState::new();
        let fmt = WaveFormat {
            channels: 1,
            sample_rate: OUTPUT_RATE,
            bits_per_sample: 16,
            block_align: 2,
        };
        let first = mixer.add_buffer(4, fmt, false);
        let mut raw = Vec::new();
        raw.extend_from_slice(&4000i16.to_le_bytes());
        raw.extend_from_slice(&4000i16.to_le_bytes());
        mixer.write_sample_slice(first, 0, &raw);
        let second = mixer.duplicate_voice(first).expect("duplicate");
        mixer.set_pan(first, -10_000);
        mixer.set_pan(second, 10_000);
        mixer.play(first, true);
        assert_eq!(mixer.status(first), DSBSTATUS_PLAYING | DSBSTATUS_LOOPING);
        assert_eq!(mixer.status(second), 0);

        mixer.play(second, true);
        let mut out = [0i16; 4];
        mixer.mix_into(&mut out);
        assert_eq!(out, [4000, 4000, 4000, 4000]);
    }

    #[test]
    fn master_volume_scales_and_mutes_without_stalling_cursor() {
        let mut mixer = MixerState::new();
        let fmt = WaveFormat {
            channels: 1,
            sample_rate: OUTPUT_RATE,
            bits_per_sample: 16,
            block_align: 2,
        };
        let voice = mixer.add_buffer(8, fmt, false);
        let mut raw = Vec::new();
        for _ in 0..4 {
            raw.extend_from_slice(&1000i16.to_le_bytes());
        }
        mixer.write_sample_slice(voice, 0, &raw);
        mixer.play(voice, true);

        mixer.set_master_volume(50);
        let mut out = [0i16; 4];
        mixer.mix_into(&mut out);
        assert_eq!(out, [500, 500, 500, 500]);

        let before = mixer.cursors(voice).0;
        mixer.set_master_volume(0);
        mixer.mix_into(&mut out);
        assert_eq!(out, [0, 0, 0, 0]);
        assert_ne!(mixer.cursors(voice).0, before);
    }
}
