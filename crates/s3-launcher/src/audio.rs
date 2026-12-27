//! The music of the copy of the game.
//!
//! The tracks of the folder MUSIC are in the format Ogg Vorbis, and the
//! runtime of the game reads samples of PCM. The launcher decodes them when
//! it prepares the game and writes them in the data folder, where the
//! runtime finds them: the copy of the player stays untouched.

use lewton::inside_ogg::OggStreamReader;
use std::path::{Path, PathBuf};

/// The name of the folder of the music.
const MUSIC_FOLDER: &str = "MUSIC";
/// The header of the file of samples: the name, the channels, the rate and
/// the bits of every sample.
const PCM_MAGIC: &[u8; 4] = b"S3PC";
/// The size of that header.
const PCM_HEADER: usize = 12;
/// How many tracks are decoded at the same time.
const WORKERS: usize = 8;

/// Decodes the tracks of the copy of the game into the data folder.
///
/// The number of a track is the number in the name of its file, the number
/// that the game uses for the CD. A track that is already decoded is not
/// decoded again.
pub fn decode_tracks(game_root: &Path, data_dir: &Path) -> Result<usize, String> {
    let source = game_root.join(MUSIC_FOLDER);
    let Ok(entries) = std::fs::read_dir(&source) else {
        return Ok(0);
    };
    let mut tracks: Vec<(u32, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("ogg") {
            continue;
        }
        let Some(number) = track_number(&path) else {
            continue;
        };
        tracks.push((number, path));
    }
    if tracks.is_empty() {
        return Ok(0);
    }
    tracks.sort_by_key(|(number, _)| *number);
    let target = data_dir.join(MUSIC_FOLDER);
    std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;

    let mut done = 0;
    let mut pending: Vec<(u32, PathBuf)> = Vec::new();
    for (number, path) in tracks {
        if target.join(track_name(number)).is_file() {
            done += 1;
        } else {
            pending.push((number, path));
        }
    }

    // The decoding of a track takes its time: the tracks go in parallel.
    let workers = pending
        .len()
        .min(WORKERS)
        .min(std::thread::available_parallelism().map_or(1, |count| count.get()));
    if workers > 1 {
        let chunk = pending.len().div_ceil(workers);
        std::thread::scope(|scope| -> Result<(), String> {
            let mut handles: Vec<std::thread::ScopedJoinHandle<'_, Result<(), String>>> =
                Vec::new();
            for part in pending.chunks(chunk) {
                let target = target.clone();
                handles.push(scope.spawn(move || {
                    for (number, path) in part {
                        write_track(path, &target, *number)?;
                    }
                    Ok(())
                }));
            }
            for handle in handles {
                handle
                    .join()
                    .map_err(|_| "the thread that decodes the music died".to_string())??;
            }
            Ok(())
        })?;
    } else {
        for (number, path) in &pending {
            write_track(path, &target, *number)?;
        }
    }
    Ok(done + pending.len())
}

/// The name of the file of samples of a track.
fn track_name(number: u32) -> String {
    format!("Track{number:02}.pcm")
}

/// The number of the track in the name of the file.
fn track_number(path: &Path) -> Option<u32> {
    let name = path.file_stem()?.to_str()?;
    name.strip_prefix("Track")?.parse::<u32>().ok()
}

/// Decodes a track and writes its samples.
fn write_track(path: &Path, target: &Path, number: u32) -> Result<(), String> {
    let (channels, rate, samples) = decode(path)?;
    let mut file = Vec::with_capacity(PCM_HEADER + samples.len());
    file.extend_from_slice(PCM_MAGIC);
    file.extend_from_slice(&channels.to_le_bytes());
    file.extend_from_slice(&rate.to_le_bytes());
    file.extend_from_slice(&16u16.to_le_bytes());
    file.extend_from_slice(&samples);
    // The track is written beside the others and moved in place: a
    // decode that is cut short must not look like a track that is ready.
    let name = track_name(number);
    let temporary = target.join(format!("{name}.part"));
    std::fs::write(&temporary, &file).map_err(|error| error.to_string())?;
    std::fs::rename(&temporary, target.join(&name)).map_err(|error| error.to_string())
}

/// Decodes a track: the samples, the channels and the rate.
fn decode(path: &Path) -> Result<(u16, u32, Vec<u8>), String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut reader =
        OggStreamReader::new(std::io::BufReader::new(file)).map_err(|error| error.to_string())?;
    let channels = reader.ident_hdr.audio_channels;
    let rate = reader.ident_hdr.audio_sample_rate;
    let mut samples: Vec<u8> = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().map_err(|error| error.to_string())? {
        for sample in packet {
            samples.extend_from_slice(&sample.to_le_bytes());
        }
    }
    Ok((channels as u16, rate, samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The copy of the game is not in the repository: the test needs it in
    /// the folder that TRIVARDA_TEST_GAME names.
    #[test]
    fn decodes_the_tracks_of_the_copy() {
        let Some(root) = std::env::var_os("TRIVARDA_TEST_GAME") else {
            println!("no copy of the game to test");
            return;
        };
        let root = PathBuf::from(root);
        let data = std::env::temp_dir().join(format!("s3-music-test-{}", std::process::id()));
        let start = std::time::Instant::now();
        let count = decode_tracks(&root, &data).expect("the tracks decode");
        println!("{count} tracks in {:?}", start.elapsed());
        for entry in std::fs::read_dir(data.join("MUSIC")).expect("the folder of the music") {
            let path = entry.expect("a track").path();
            let length = std::fs::metadata(&path).expect("the track").len();
            let head = std::fs::read(&path).expect("the track");
            println!(
                "{} {} bytes {:?} channels {} rate {} bits {}",
                path.file_name().unwrap().to_string_lossy(),
                length,
                &head[..4],
                u16::from_le_bytes([head[4], head[5]]),
                u32::from_le_bytes([head[6], head[7], head[8], head[9]]),
                u16::from_le_bytes([head[10], head[11]]),
            );
        }
        std::fs::remove_dir_all(&data).ok();
    }
}
