//! The mixer of the guest: the voices of the game and the samples they
//! give, mixed into the stereo stream of the host.

use super::*;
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
        let sample_id = self.samples.len();
        self.samples.push(samples);
        let voice_id = self.voices.len();
        self.voices.push(Voice {
            sample_id,
            primary: false,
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
