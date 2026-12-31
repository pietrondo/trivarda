//! The music of the game: the CD audio of MCI, with the tracks of the folder
//! MUSIC.
//!
//! The game asks MCI to play the CD of the game ("play cdaudio from 3 to 5
//! notify") and hears the end of the music in the window it opens for that.
//! The copy of the GOG has no CD: the music is the files of the folder MUSIC,
//! in the format Ogg Vorbis. The launcher decodes them when it prepares the
//! game and writes the samples in the data folder; the runtime reads them
//! and mixes them with the effects of the game.

use crate::audio::{MixerState, WaveFormat};
use crate::Cpu;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// The message that tells the game that the music is over.
const MM_MCINOTIFY: u32 = 0x03B9;
/// The MCI result of a command that worked.
const MCI_NO_ERROR: u32 = 0;
/// The MCI error of a device that is not open.
const MCIERR_DEVICE_NOT_OPEN: u32 = 2;
/// The MCI error of a parameter that makes no sense.
const MCIERR_INVALID_PARAMETER: u32 = 10;
/// The MCI error of a command the device does not know.
const MCIERR_UNSUPPORTED_COMMAND: u32 = 13;

/// The name of the folder of the music.
const MUSIC_FOLDER: &str = "MUSIC";
/// The header of the file of samples that the launcher writes.
const PCM_MAGIC: &[u8; 4] = b"S3PC";
/// The size of that header.
const PCM_HEADER: usize = 12;

/// The music of the game.
pub struct Music {
    /// The tracks of the CD, by their number: the first is the track 1.
    tracks: Vec<Option<PathBuf>>,
    /// The device is open.
    open: bool,
    /// The music plays.
    playing: bool,
    /// The music waits.
    paused: bool,
    /// The window that hears the end of the music.
    notify_window: u32,
    /// The game wants to hear the end of the music.
    notify: bool,
    /// The tracks that wait to be played.
    queue: Arc<Mutex<VecDeque<u32>>>,
    /// The tracks that the last command of the game asked to play.
    range: Arc<Mutex<(u32, u32)>>,
    /// The voice of the mixer that plays the music.
    voice: Arc<Mutex<Option<usize>>>,
    /// The track that plays now.
    current: Arc<AtomicU32>,
    /// The thread that plays the tracks stops when this is set.
    stop: Arc<AtomicBool>,
    /// The music is over and the window has to hear it.
    finished: Arc<AtomicBool>,
    /// The game stopped the music: the window hears nothing.
    cancelled: Arc<AtomicBool>,
    /// The music waits.
    paused_flag: Arc<AtomicBool>,
    /// The thread that plays the tracks.
    worker: Option<JoinHandle<()>>,
    /// The mixer of the game.
    mixer: Option<Arc<Mutex<MixerState>>>,
}

impl Music {
    pub fn new() -> Music {
        Music {
            tracks: Vec::new(),
            open: false,
            playing: false,
            paused: false,
            notify_window: 0,
            notify: false,
            queue: Arc::new(Mutex::new(VecDeque::new())),
            range: Arc::new(Mutex::new((0, 0))),
            voice: Arc::new(Mutex::new(None)),
            current: Arc::new(AtomicU32::new(0)),
            stop: Arc::new(AtomicBool::new(false)),
            finished: Arc::new(AtomicBool::new(false)),
            cancelled: Arc::new(AtomicBool::new(false)),
            paused_flag: Arc::new(AtomicBool::new(false)),
            worker: None,
            mixer: None,
        }
    }

    /// The tracks of the music: the files of samples that the launcher wrote
    /// in the data folder.
    fn find_tracks() -> Vec<Option<PathBuf>> {
        let Some(folder) = crate::data_dir() else {
            return Vec::new();
        };
        tracks_in(&folder.join(MUSIC_FOLDER))
    }
}

/// The tracks of the music that are in a folder.
///
/// The tracks are numbered by the name of their file, the number that the
/// game uses for the CD: the last track of the CD is the highest number of
/// the files, and the tracks that are missing are the ones the copy of the
/// game does not have.
fn tracks_in(folder: &std::path::Path) -> Vec<Option<PathBuf>> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(u32, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(number) = name
            .strip_prefix("Track")
            .and_then(|rest| rest.strip_suffix(".pcm"))
            .and_then(|digits| digits.parse::<u32>().ok())
        else {
            continue;
        };
        found.push((number, path));
    }
    found.sort_by_key(|(number, _)| *number);
    let count = found.last().map(|(number, _)| *number).unwrap_or(0);
    let mut tracks: Vec<Option<PathBuf>> = vec![None; count as usize];
    for (number, path) in found {
        tracks[(number - 1) as usize] = Some(path);
    }
    tracks
}

impl Drop for Music {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Says if a command of MCI is about the CD of the game.
///
/// The game opens the CD with the name `cdaudio`; the copy of the GOG
/// answers to that name and to `cdx` as well.
pub fn is_cd_audio(command: &str) -> bool {
    command
        .to_lowercase()
        .split_whitespace()
        .any(|word| word == "cdaudio" || word == "cdx" || word == "cddaudio")
}

/// Runs an MCI command of the game.
pub fn send_string(cpu: &mut Cpu, command: &str, reply: u32, reply_len: u32) -> u32 {
    if crate::win32::trace_enabled() {
        eprintln!("mci {command}");
    }
    let words: Vec<String> = command
        .split_whitespace()
        .map(|word| word.to_lowercase())
        .collect();
    let verb = words.first().cloned().unwrap_or_default();
    match verb.as_str() {
        "open" => open(cpu),
        "close" => close(cpu),
        "play" => play(cpu, &words),
        "stop" => stop(cpu),
        "pause" => pause(cpu),
        "resume" => resume(cpu),
        "seek" => seek(cpu, &words),
        "status" => status(cpu, &words, reply, reply_len),
        "set" => set(cpu, &words),
        "window" => window_handle(cpu, &words),
        _ => MCIERR_UNSUPPORTED_COMMAND,
    }
}

/// Opens the device of the CD.
fn open(cpu: &mut Cpu) -> u32 {
    cpu.music.tracks = Music::find_tracks();
    cpu.music.open = true;
    cpu.music.playing = false;
    cpu.music.paused = false;
    cpu.music.mixer = Some(cpu.dsound.engine.state.clone());
    // The engine of the sound starts with the device of the CD: the
    // mixer must go on even when the machine has no player of the sound,
    // or the track never ends and the game waits for it.
    cpu.dsound.engine.ensure_started();
    MCI_NO_ERROR
}

/// Closes the device of the CD.
fn close(cpu: &mut Cpu) -> u32 {
    stop(cpu);
    cpu.music.open = false;
    cpu.music.tracks.clear();
    MCI_NO_ERROR
}

/// Plays the tracks of the CD, from the first to the last.
fn play(cpu: &mut Cpu, words: &[String]) -> u32 {
    if !cpu.music.open {
        return MCIERR_DEVICE_NOT_OPEN;
    }
    let count = cpu.music.tracks.len() as u32;
    let from = number_after(words, "from").unwrap_or(1).max(1);
    let to = number_after(words, "to").unwrap_or(count).min(count);
    if from > count || to < from {
        return MCIERR_INVALID_PARAMETER;
    }
    cpu.music.notify = words.iter().any(|word| word == "notify");
    cpu.music.finished.store(false, Ordering::Release);
    cpu.music.cancelled.store(false, Ordering::Release);
    {
        let Ok(mut queue) = cpu.music.queue.lock() else {
            return MCIERR_INVALID_PARAMETER;
        };
        queue.clear();
    }
    if let Ok(mut range) = cpu.music.range.lock() {
        *range = (from, to);
    }
    cpu.music.playing = true;
    cpu.music.paused = false;
    start_worker(cpu);
    MCI_NO_ERROR
}

/// Stops the music.
fn stop(cpu: &mut Cpu) -> u32 {
    cpu.music.cancelled.store(true, Ordering::Release);
    if let Ok(mut queue) = cpu.music.queue.lock() {
        queue.clear();
    }
    let voice = cpu.music.voice.lock().ok().and_then(|slot| *slot);
    if let (Some(mixer), Some(voice)) = (cpu.music.mixer.clone(), voice) {
        if let Ok(mut state) = mixer.lock() {
            state.stop(voice);
        }
    }
    if let Ok(mut slot) = cpu.music.voice.lock() {
        *slot = None;
    }
    cpu.music.playing = false;
    cpu.music.paused = false;
    MCI_NO_ERROR
}

/// Waits, keeping the place of the music.
fn pause(cpu: &mut Cpu) -> u32 {
    if !cpu.music.playing {
        return MCIERR_DEVICE_NOT_OPEN;
    }
    cpu.music.paused = true;
    cpu.music.paused_flag.store(true, Ordering::Release);
    // The music waits where it is.
    if let Some(voice) = voice_of(cpu) {
        if let Some(mixer) = cpu.music.mixer.clone() {
            if let Ok(mut state) = mixer.lock() {
                state.stop(voice);
            }
        }
    }
    MCI_NO_ERROR
}

/// Goes on with the music.
fn resume(cpu: &mut Cpu) -> u32 {
    if !cpu.music.playing {
        return MCIERR_DEVICE_NOT_OPEN;
    }
    cpu.music.paused = false;
    cpu.music.paused_flag.store(false, Ordering::Release);
    // The music goes on from the place it stopped at.
    if let Some(voice) = voice_of(cpu) {
        if let Some(mixer) = cpu.music.mixer.clone() {
            if let Ok(mut state) = mixer.lock() {
                let (bytes, _) = state.cursors(voice);
                state.set_position(voice, bytes);
                state.play(voice, false);
            }
        }
    }
    MCI_NO_ERROR
}

/// The voice of the mixer that plays the music.
fn voice_of(cpu: &Cpu) -> Option<usize> {
    cpu.music.voice.lock().ok().and_then(|slot| *slot)
}

/// Goes to a place of the music, in milliseconds.
fn seek(cpu: &mut Cpu, words: &[String]) -> u32 {
    let Some(millis) = number_after(words, "to") else {
        return MCIERR_INVALID_PARAMETER;
    };
    let Some(mixer) = cpu.music.mixer.clone() else {
        return MCIERR_DEVICE_NOT_OPEN;
    };
    let voice = cpu.music.voice.lock().ok().and_then(|slot| *slot);
    let Some(voice) = voice else {
        return MCIERR_INVALID_PARAMETER;
    };
    let Ok(mut state) = mixer.lock() else {
        return MCIERR_INVALID_PARAMETER;
    };
    let rate = state.voice_rate(voice).max(1);
    let bytes = (millis as u64 * rate as u64 * 4 / 1000) as u32;
    state.set_position(voice, bytes);
    MCI_NO_ERROR
}

/// Says what the device of the CD is doing.
fn status(cpu: &mut Cpu, words: &[String], reply: u32, reply_len: u32) -> u32 {
    if !cpu.music.open {
        return MCIERR_DEVICE_NOT_OPEN;
    }
    let text = if words.iter().any(|word| word == "number") {
        cpu.music.tracks.len().to_string()
    } else if words.iter().any(|word| word == "current") {
        current_track(cpu).to_string()
    } else if words.iter().any(|word| word == "position") {
        position(cpu).to_string()
    } else if words.iter().any(|word| word == "length") {
        length(cpu).to_string()
    } else if words.iter().any(|word| word == "time") {
        "milliseconds".to_string()
    } else {
        match (cpu.music.playing, cpu.music.paused) {
            (true, true) => "paused".to_string(),
            (true, false) => "playing".to_string(),
            _ => "stopped".to_string(),
        }
    };
    write_reply(cpu, &text, reply, reply_len);
    MCI_NO_ERROR
}

/// Sets the window handle that receives `MM_MCINOTIFY` when playback ends.
pub fn set_notify_window(cpu: &mut Cpu, hwnd: u32) {
    if hwnd != 0 {
        cpu.music.notify_window = hwnd;
    }
}

/// Returns the `dwReturn` value for a Win32 `MCI_STATUS_ITEM` query on CD audio.
pub fn status_item(cpu: &Cpu, item: u32) -> u32 {
    if !cpu.music.open {
        return 0;
    }
    match item {
        1 => length(cpu),                         // MCI_STATUS_LENGTH
        2 => position(cpu),                       // MCI_STATUS_POSITION
        3 => cpu.music.tracks.len() as u32,       // MCI_STATUS_NUMBER_OF_TRACKS
        4 => match (cpu.music.playing, cpu.music.paused) {
            (true, true) => 529,                  // MCI_MODE_PAUSE
            (true, false) => 526,                 // MCI_MODE_PLAY
            _ => 525,                             // MCI_MODE_STOP
        },
        7 => 1,                                   // MCI_STATUS_READY
        8 => current_track(cpu),                  // MCI_STATUS_CURRENT_TRACK
        _ => 0,
    }
}

/// Sets what the device of the CD does.
fn set(cpu: &mut Cpu, _words: &[String]) -> u32 {
    if !cpu.music.open {
        return MCIERR_DEVICE_NOT_OPEN;
    }
    MCI_NO_ERROR
}

/// The window that hears the end of the music.
fn window_handle(cpu: &mut Cpu, words: &[String]) -> u32 {
    let Some(handle) = number_after(words, "handle") else {
        return MCIERR_INVALID_PARAMETER;
    };
    cpu.music.notify_window = handle;
    MCI_NO_ERROR
}

/// The number that follows a word of the command.
fn number_after(words: &[String], word: &str) -> Option<u32> {
    let at = words.iter().position(|found| found == word)?;
    words.get(at + 1)?.parse::<u32>().ok()
}

/// The track that plays now.
fn current_track(cpu: &Cpu) -> u32 {
    cpu.music.current.load(Ordering::Acquire)
}

/// The place of the music, in milliseconds.
fn position(cpu: &Cpu) -> u32 {
    let Some(mixer) = cpu.music.mixer.as_ref() else {
        return 0;
    };
    let voice = cpu.music.voice.lock().ok().and_then(|slot| *slot);
    let Some(voice) = voice else {
        return 0;
    };
    let Ok(state) = mixer.lock() else {
        return 0;
    };
    let (bytes, _) = state.cursors(voice);
    let rate = state.voice_rate(voice).max(1);
    (bytes as u64 * 1000 / (rate as u64 * 4)) as u32
}

/// The length of the track that plays, in milliseconds.
fn length(cpu: &Cpu) -> u32 {
    let Some(mixer) = cpu.music.mixer.as_ref() else {
        return 0;
    };
    let voice = cpu.music.voice.lock().ok().and_then(|slot| *slot);
    let Some(voice) = voice else {
        return 0;
    };
    let Ok(state) = mixer.lock() else {
        return 0;
    };
    let bytes = state.voice_bytes(voice);
    let rate = state.voice_rate(voice).max(1);
    (bytes as u64 * 1000 / (rate as u64 * 4)) as u32
}

/// Writes the answer of the game in the buffer it gave.
fn write_reply(cpu: &mut Cpu, text: &str, pointer: u32, length: u32) {
    if pointer == 0 || length == 0 {
        return;
    }
    let bytes = text.as_bytes();
    let take = bytes.len().min(length.saturating_sub(1) as usize);
    cpu.mem.write_bytes(pointer, &bytes[..take]);
    cpu.mem.write_u8(pointer + take as u32, 0);
}


#[path = "music_worker.rs"]
mod music_worker;

use self::music_worker::*;
pub use self::music_worker::poll;

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with the tracks of a CD: the first track is missing, the way
    /// the copy of the GOG has it.
    fn folder_with_tracks(name: &str) -> std::path::PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("s3-music-{name}-{}-{nonce}", std::process::id()));
        let folder = root.join(MUSIC_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        for number in [2u32, 3] {
            let mut file = vec![0u8; PCM_HEADER];
            file[..4].copy_from_slice(PCM_MAGIC);
            file[4..6].copy_from_slice(&2u16.to_le_bytes());
            file[6..10].copy_from_slice(&44_100u32.to_le_bytes());
            file[10..12].copy_from_slice(&16u16.to_le_bytes());
            std::fs::write(folder.join(format!("Track{number:02}.pcm")), &file).unwrap();
        }
        root
    }

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
    }

    #[test]
    fn a_track_ends_when_the_machine_has_no_sound() {
        // The machine has no player of the sound: the mixer goes on with
        // the clock of the wall, so the track ends and the game is not
        // left waiting for the end of it.
        let format = WaveFormat {
            channels: 1,
            sample_rate: 44_100,
            bits_per_sample: 16,
            block_align: 2,
        };
        let mut mixer = MixerState::new();
        // A track of a tenth of a second.
        let id = mixer.add_pcm(vec![0u8; 44_100 / 10 * 2], format);
        mixer.play(id, false);
        assert!(mixer.voice_playing(id));

        let state = Arc::new(Mutex::new(mixer));
        let active = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let handle = std::thread::spawn({
            let state = Arc::clone(&state);
            let stop = Arc::clone(&stop);
            move || crate::audio::advance_without_device(&state, &active, &stop)
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while state.lock().unwrap().voice_playing(id)
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        stop.store(true, Ordering::Release);
        let _ = handle.join();
        assert!(!state.lock().unwrap().voice_playing(id));
    }

    #[test]
    fn the_commands_of_the_cd_are_answered() {
        let root = folder_with_tracks("commands");
        let mut cpu = cpu();
        assert_eq!(send_string(&mut cpu, "open cdaudio", 0, 0), MCI_NO_ERROR);
        // The thread that plays the tracks must not run: it takes the range
        // of the command as soon as it starts and empties it, so the test
        // would read an empty range on one platform and a full one on
        // another.
        cpu.music.mixer = None;
        // The device finds the tracks of the copy of the game: the test
        // gives them to it.
        cpu.music.tracks = tracks_in(&root.join(MUSIC_FOLDER));
        assert_eq!(
            send_string(&mut cpu, "play cdaudio from 2 to 3 notify", 0, 0),
            MCI_NO_ERROR
        );
        let asked = *cpu.music.range.lock().unwrap();
        assert_eq!(asked, (2, 3));
        assert!(cpu.music.notify);
        assert_eq!(send_string(&mut cpu, "stop cdaudio", 0, 0), MCI_NO_ERROR);
        assert!(cpu.music.queue.lock().unwrap().is_empty());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_command_of_another_device_is_not_the_cd() {
        assert!(is_cd_audio("play cdaudio from 3 to 5 notify"));
        assert!(is_cd_audio("OPEN CDAUDIO"));
        assert!(!is_cd_audio("play siedler3briefing window notify"));
    }

    #[test]
    fn the_tracks_of_the_music_are_the_files_of_the_data_folder() {
        let root = folder_with_tracks("tracks");
        let tracks = tracks_in(&root.join(MUSIC_FOLDER));
        // The last track of the CD is the highest number: the track 1 is
        // missing, the way the copy of the GOG has it.
        assert_eq!(tracks.len(), 3);
        assert!(tracks[0].is_none());
        assert!(tracks[1].is_some());
        assert!(tracks[2].is_some());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_status_of_the_cd_tells_the_number_of_the_tracks() {
        let root = folder_with_tracks("status");
        let mut cpu = cpu();
        cpu.music.tracks = tracks_in(&root.join(MUSIC_FOLDER));
        cpu.music.open = true;
        let buffer = cpu.mem.alloc(64);
        assert_eq!(
            send_string(&mut cpu, "status cdaudio number of tracks", buffer, 64),
            MCI_NO_ERROR
        );
        assert_eq!(cpu.mem.read_cstr(buffer, 64), "3");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_samples_of_a_track_are_read_from_the_file_of_the_launcher() {
        let root = folder_with_tracks("samples");
        let path = root.join(MUSIC_FOLDER).join("Track02.pcm");
        let (format, samples) = read_samples(&path).expect("the samples of the track");
        assert_eq!(format.channels, 2);
        assert_eq!(format.sample_rate, 44_100);
        assert_eq!(format.bits_per_sample, 16);
        assert!(samples.is_empty());
        std::fs::remove_dir_all(&root).ok();
    }
}
