//! The output of the host: the samples of the mixer go to the sound
//! card of the machine, or nowhere at all.

use super::*;
#[cfg(windows)]
pub(super) fn run_winmm_output(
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
pub(super) fn run_linux_output(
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

