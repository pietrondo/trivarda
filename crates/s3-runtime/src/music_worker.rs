//! The worker of the music: it plays the track of the game and keeps
//! the cursors of the player in step with it.

use super::*;
/// Starts the thread that plays the tracks.
pub(super) fn start_worker(cpu: &mut Cpu) {
    if cpu.music.worker.is_some() {
        return;
    }
    let Some(mixer) = cpu.music.mixer.clone() else {
        return;
    };
    let tracks = cpu.music.tracks.clone();
    let queue = Arc::clone(&cpu.music.queue);
    let range = Arc::clone(&cpu.music.range);
    let voice = Arc::clone(&cpu.music.voice);
    let current = Arc::clone(&cpu.music.current);
    let stop = Arc::clone(&cpu.music.stop);
    let finished = Arc::clone(&cpu.music.finished);
    let cancelled = Arc::clone(&cpu.music.cancelled);
    let paused = Arc::clone(&cpu.music.paused_flag);
    cpu.music.worker = std::thread::Builder::new()
        .name("s3-music".to_string())
        .spawn(move || {
            worker(
                tracks,
                queue,
                range,
                voice,
                current,
                mixer,
                stop,
                finished,
                cancelled,
                paused,
            )
        })
        .ok();
}

/// The thread that plays the tracks, one after the other.
pub(super) fn worker(
    tracks: Vec<Option<PathBuf>>,
    queue: Arc<Mutex<VecDeque<u32>>>,
    range: Arc<Mutex<(u32, u32)>>,
    voice: Arc<Mutex<Option<usize>>>,
    current: Arc<AtomicU32>,
    mixer: Arc<Mutex<MixerState>>,
    stop: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Acquire) {
        let next = queue.lock().ok().and_then(|mut queue| queue.pop_front());
        let Some(number) = next else {
            // The game asked for other tracks: they wait their turn.
            let asked = range.lock().ok().map(|mut range| {
                let (from, to) = *range;
                *range = (0, 0);
                (from, to)
            });
            if let Some((from, to)) = asked {
                if from > 0 {
                    if let Ok(mut queue) = queue.lock() {
                        for number in from..=to {
                            queue.push_back(number);
                        }
                    }
                    continue;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let Some(Some(path)) = tracks.get(number as usize - 1) else {
            continue;
        };
        current.store(number, Ordering::Release);
        let Some((format, samples)) = read_samples(path) else {
            continue;
        };
        let id = {
            let Ok(mut state) = mixer.lock() else {
                break;
            };
            let bytes = samples.len();
            let id = state.add_pcm(samples, format);
            state.play(id, false);
            if crate::win32::trace_wanted("music", "mci") {
                eprintln!("music start track={number} voice={id} bytes={bytes}");
            }
            id
        };
        if let Ok(mut slot) = voice.lock() {
            *slot = Some(id);
        }
        while !stop.load(Ordering::Acquire) {
            let playing = mixer
                .lock()
                .map(|state| state.voice_playing(id))
                .unwrap_or(false);
            if playing {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            // The voice is still: the music waits, or the track is over.
            if paused.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            break;
        }
        if let Ok(mut state) = mixer.lock() {
            state.stop(id);
        }
        if let Ok(mut slot) = voice.lock() {
            *slot = None;
        }
        let empty = queue.lock().map(|queue| queue.is_empty()).unwrap_or(true);
        if empty && !cancelled.load(Ordering::Acquire) {
            finished.store(true, Ordering::Release);
        }
    }
}

/// Reads the samples of a track: the file that the launcher wrote.
pub(super) fn read_samples(path: &std::path::Path) -> Option<(WaveFormat, Vec<u8>)> {
    let data = std::fs::read(path).ok()?;
    if data.len() < PCM_HEADER || &data[..4] != PCM_MAGIC {
        return None;
    }
    let channels = u16::from_le_bytes([data[4], data[5]]);
    let sample_rate = u32::from_le_bytes([data[6], data[7], data[8], data[9]]);
    let bits = u16::from_le_bytes([data[10], data[11]]);
    let format = WaveFormat {
        channels,
        sample_rate,
        bits_per_sample: bits,
        block_align: channels * (bits / 8),
    };
    Some((format, data[PCM_HEADER..].to_vec()))
}

/// Tells the window of the game that the music is over.
pub fn poll(cpu: &mut Cpu) {
    if !cpu.music.finished.swap(false, Ordering::Acquire) {
        return;
    }
    if !cpu.music.notify || cpu.music.notify_window == 0 {
        return;
    }
    if crate::win32::trace_wanted("music", "mci") {
        eprintln!("music notify MM_MCINOTIFY hwnd=0x{:X}", cpu.music.notify_window);
    }
    cpu.window.push(crate::window::Message {
        hwnd: cpu.music.notify_window,
        message: MM_MCINOTIFY,
        wparam: 1,
        lparam: 0,
    });
}


