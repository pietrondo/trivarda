//! DirectSound: objects, buffers, PCM mixing, and host audio output.
//!
//! The game asks for DirectSound at run time via `LoadLibraryA` and
//! `GetProcAddress`, then calls its COM vtables. Buffers live in guest memory
//! so `Lock`/`Unlock` match DirectSound semantics (including circular wraps);
//! unlocked PCM bytes are copied into `crate::audio::AudioEngine`, which mixes
//! active secondary voices and drives host output via `winmm` on Windows.

use crate::audio::{AudioEngine, WaveFormat, DSBPLAY_LOOPING};
use crate::ddraw::{build_vtable, finish, pop_frame, query_interface, simple_method};
use crate::dsound_table::{DIRECTSOUND_METHODS, SOUNDBUFFER_METHODS};
use crate::{Cpu, Reg};

/// The result of a call that worked.
const S_OK: u32 = 0;
/// The result of a call the runtime does not know.
const S_NOT_IMPLEMENTED: u32 = 0x8000_0001;

const DSBLOCK_FROMWRITECURSOR: u32 = 0x1;
const DSBLOCK_ENTIREBUFFER: u32 = 0x2;
const DSBCAPS_PRIMARYBUFFER: u32 = 0x1;

/// The format of the samples the game asks for: PCM, two channels,
/// 22050 Hz, sixteen bits.
const PCM_STEREO_22050: [u8; 18] = [
    1, 0, // wFormatTag: PCM
    2, 0, // nChannels
    0x22, 0x56, 0, 0, // nSamplesPerSec: 22050
    0x88, 0x58, 0x01, 0, // nAvgBytesPerSec: 88200
    4, 0, // nBlockAlign
    16, 0, // wBitsPerSample
    0, 0, // cbSize
];

/// The state of DirectSound inside the guest.
pub struct Dsound {
    /// The buffers the game has made, by their number.
    pub buffers: Vec<SoundBuffer>,
    /// Software PCM mixer and optional Windows `waveOut` output thread.
    pub engine: AudioEngine,
}

/// A buffer of sound: guest RAM memory paired with a mixer voice.
#[derive(Clone)]
pub struct SoundBuffer {
    /// Where the samples are in guest memory.
    pub address: u32,
    /// How many bytes of samples there are.
    pub length: u32,
    /// The format of the samples.
    pub format: [u8; 18],
    pub primary: bool,
    pub voice_id: usize,
    pub volume: i32,
    pub pan: i32,
    pub frequency: u32,
    pub caps_flags: u32,
    synced: bool,
}

impl Dsound {
    pub fn new() -> Dsound {
        Dsound {
            buffers: Vec::new(),
            engine: AudioEngine::new(),
        }
    }

    pub fn set_master_volume(&mut self, percent: u8) {
        self.engine.set_master_volume(percent);
    }
}

/// Creates the object of DirectSound.
///
/// The game asks for it with the address it found in dsound.dll.
pub fn direct_sound_create(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if crate::win32::trace_wanted("dsound", "DirectSoundCreate") {
        eprintln!(
            "dsound DirectSoundCreate guid=0x{:08X} out=0x{:08X} outer=0x{:08X}",
            args[0], args[1], args[2]
        );
    }
    let object = new_object(cpu);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], object);
    }
    finish(cpu, S_OK, continuation)
}

/// Makes the object of DirectSound, with its table of methods.
fn new_object(cpu: &mut Cpu) -> u32 {
    let vtable = build_vtable(cpu, "ds", DIRECTSOUND_METHODS);
    let object = cpu.mem.alloc(4);
    cpu.mem.write_u32(object, vtable);
    object
}

/// Makes an object that stands for one buffer of sound.
fn new_buffer_object(cpu: &mut Cpu, number: u32) -> u32 {
    let vtable = build_vtable(cpu, "sb", SOUNDBUFFER_METHODS);
    let object = cpu.mem.alloc(8);
    cpu.mem.write_u32(object, vtable);
    cpu.mem.write_u32(object + 4, number);
    object
}

fn trace_method(kind: &str, methods: &[(&str, u32)], slot: u32, cpu: &Cpu) {
    let Some((name, count)) = methods.get(slot as usize) else {
        return;
    };
    if !crate::win32::trace_wanted("dsound", name) {
        return;
    }
    let stack = cpu.r(Reg::Esp);
    let mut line = format!("dsound {kind}::{name}");
    for index in 0..(*count).min(5) {
        let addr = stack + 4 * (index + 1);
        if cpu.mem.is_readable(addr, 4) {
            line.push_str(&format!(" 0x{:X}", cpu.mem.read_u32(addr)));
        }
    }
    eprintln!("{line}");
}

/// The methods of the object of DirectSound.
pub fn ds_method(cpu: &mut Cpu, slot: u32) -> u32 {
    trace_method("IDirectSound", DIRECTSOUND_METHODS, slot, cpu);
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        3 => create_sound_buffer(cpu),
        4 => get_caps(cpu),
        5 => duplicate_sound_buffer(cpu),
        8 => get_speaker_config(cpu),
        _ => simple_method(cpu, DIRECTSOUND_METHODS, slot),
    }
}

/// The methods of a buffer of sound.
pub fn buffer_method(cpu: &mut Cpu, slot: u32) -> u32 {
    trace_method("IDirectSoundBuffer", SOUNDBUFFER_METHODS, slot, cpu);
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        3 => buffer_caps(cpu),
        4 => get_current_position(cpu),
        5 => get_format(cpu),
        6 => get_volume(cpu),
        7 => get_pan(cpu),
        8 => get_frequency(cpu),
        9 => get_status(cpu),
        11 => lock(cpu),
        12 => play(cpu),
        13 => set_current_position(cpu),
        14 => set_format(cpu),
        15 => set_volume(cpu),
        16 => set_pan(cpu),
        17 => set_frequency(cpu),
        18 => stop(cpu),
        19 => unlock(cpu),
        _ => simple_method(cpu, SOUNDBUFFER_METHODS, slot),
    }
}

/// How many objects point at a buffer of sound.
fn references(cpu: &mut Cpu, count: u32) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, count, continuation)
}

/// Makes a buffer of sound: the memory the game writes its samples in.
fn create_sound_buffer(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let desc = args[1];
    let caps_flags = cpu.mem.read_u32(desc + 4);
    let bytes = cpu.mem.read_u32(desc + 8);
    let format = cpu.mem.read_u32(desc + 16);
    let primary = (caps_flags & DSBCAPS_PRIMARYBUFFER) != 0 || bytes == 0;
    let length = if bytes == 0 { 0x1_0000 } else { bytes };
    let mut samples = PCM_STEREO_22050;
    if format != 0 && cpu.mem.is_readable(format, 18) {
        let asked = cpu.mem.read_bytes(format, 18);
        if asked.len() == 18 {
            samples.copy_from_slice(&asked);
        }
    }
    let decoded = WaveFormat::from_bytes(&samples);
    let voice_id = cpu
        .dsound
        .engine
        .state
        .lock()
        .map(|mut mixer| mixer.add_buffer(length as usize, decoded, primary))
        .unwrap_or(0);
    let address = cpu.mem.alloc(length);
    let number = cpu.dsound.buffers.len() as u32;
    cpu.dsound.buffers.push(SoundBuffer {
        address,
        length,
        format: samples,
        primary,
        voice_id,
        volume: 0,
        pan: 0,
        frequency: decoded.sample_rate,
        caps_flags,
        synced: false,
    });
    if crate::win32::trace_wanted("dsound", "CreateSoundBuffer") {
        eprintln!(
            "  buffer#{number} primary={primary} bytes={length} caps=0x{caps_flags:X} rate={} ch={} bits={}",
            decoded.sample_rate, decoded.channels, decoded.bits_per_sample
        );
    }
    let object = new_buffer_object(cpu, number);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], object);
    }
    finish(cpu, S_OK, continuation)
}

/// What DirectSound can do.
fn get_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        let caps = args[1];
        cpu.mem.write_u32(caps, 96);
        cpu.mem.write_u32(caps + 4, 0x0000_0F1F);
        cpu.mem.write_u32(caps + 8, 8000);
        cpu.mem.write_u32(caps + 12, 48000);
        cpu.mem.write_u32(caps + 16, 1);
        cpu.mem.write_u32(caps + 80, 10);
    }
    finish(cpu, S_OK, continuation)
}

/// Makes a new buffer object sharing sample memory with independent playback state.
fn duplicate_sound_buffer(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let Some(orig) = buffer_of(cpu, args[1]) else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };
    let Some(voice_id) = cpu
        .dsound
        .engine
        .state
        .lock()
        .ok()
        .and_then(|mut mixer| mixer.duplicate_voice(orig.voice_id))
    else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };
    let number = cpu.dsound.buffers.len() as u32;
    cpu.dsound.buffers.push(SoundBuffer {
        address: orig.address,
        length: orig.length,
        format: orig.format,
        primary: false,
        voice_id,
        volume: orig.volume,
        pan: orig.pan,
        frequency: orig.frequency,
        caps_flags: orig.caps_flags,
        synced: orig.synced,
    });
    let object = new_buffer_object(cpu, number);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], object);
    }
    finish(cpu, S_OK, continuation)
}

/// The speakers the game has: two.
fn get_speaker_config(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 4);
    }
    finish(cpu, S_OK, continuation)
}

/// What a buffer of sound can do.
fn buffer_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let (caps_flags, length) = buffer_of(cpu, args[0])
        .map(|buffer| (buffer.caps_flags, buffer.length))
        .unwrap_or((0, 0));
    if args[1] != 0 {
        let caps = args[1];
        cpu.mem.write_u32(caps, 20);
        cpu.mem.write_u32(caps + 4, caps_flags);
        cpu.mem.write_u32(caps + 8, length);
        cpu.mem.write_u32(caps + 12, 10);
        cpu.mem.write_u32(caps + 16, 0);
    }
    finish(cpu, S_OK, continuation)
}

/// Where the sound playback and write cursors are.
fn get_current_position(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    cpu.dsound.engine.poll_if_silent();
    let (play_pos, write_pos) = buffer_of(cpu, args[0])
        .and_then(|buffer| {
            cpu.dsound
                .engine
                .state
                .lock()
                .ok()
                .map(|mixer| mixer.cursors(buffer.voice_id))
        })
        .unwrap_or((0, 0));
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], play_pos);
    }
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], write_pos);
    }
    finish(cpu, S_OK, continuation)
}

/// The format of the samples of the buffer.
fn get_format(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let format = buffer_of(cpu, args[0])
        .map(|buffer| buffer.format)
        .unwrap_or(PCM_STEREO_22050);
    if args[1] != 0 && args[2] >= 18 {
        cpu.mem.write_bytes(args[1], &format);
    }
    if args[3] != 0 {
        cpu.mem.write_u32(args[3], 18);
    }
    finish(cpu, S_OK, continuation)
}

/// The volume of the buffer, in hundredths of a decibel.
fn get_volume(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let volume = buffer_of(cpu, args[0]).map(|buffer| buffer.volume).unwrap_or(0);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], volume as u32);
    }
    finish(cpu, S_OK, continuation)
}

/// The pan of the buffer.
fn get_pan(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let pan = buffer_of(cpu, args[0]).map(|buffer| buffer.pan).unwrap_or(0);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], pan as u32);
    }
    finish(cpu, S_OK, continuation)
}

/// The frequency of the samples of the buffer.
fn get_frequency(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let frequency = buffer_of(cpu, args[0])
        .map(|buffer| buffer.frequency)
        .unwrap_or(22_050);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], frequency);
    }
    finish(cpu, S_OK, continuation)
}

/// The state of the buffer.
fn get_status(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    cpu.dsound.engine.poll_if_silent();
    let status = buffer_of(cpu, args[0])
        .and_then(|buffer| {
            cpu.dsound
                .engine
                .state
                .lock()
                .ok()
                .map(|mixer| mixer.status(buffer.voice_id))
        })
        .unwrap_or(0);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], status);
    }
    finish(cpu, S_OK, continuation)
}

/// Gives the game pointers to write PCM samples, handling circular wraps.
fn lock(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 8);
    let Some(number) = buffer_index(cpu, args[0]) else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };
    let Some(mut buffer) = cpu.dsound.buffers.get(number).cloned() else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };

    let flags = args[7];
    let mut offset = if flags & DSBLOCK_FROMWRITECURSOR != 0 {
        cpu.dsound.engine.poll_if_silent();
        cpu.dsound
            .engine
            .state
            .lock()
            .ok()
            .map(|mixer| mixer.cursors(buffer.voice_id).1)
            .unwrap_or(0)
    } else {
        args[1]
    };
    let mut bytes = if flags & DSBLOCK_ENTIREBUFFER != 0 {
        buffer.length
    } else {
        args[2]
    };

    if offset == 0 && bytes > buffer.length {
        let address = cpu.mem.alloc(bytes);
        buffer.address = address;
        buffer.length = bytes;
        if let Some(entry) = cpu.dsound.buffers.get_mut(number) {
            entry.address = address;
            entry.length = bytes;
        }
        if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
            mixer.resize_sample(buffer.voice_id, bytes as usize);
        }
    } else if buffer.length > 0 {
        offset %= buffer.length;
        bytes = bytes.min(buffer.length);
    } else {
        offset = 0;
        bytes = 0;
    }

    let tail = buffer.length.saturating_sub(offset);
    let len1 = bytes.min(tail);
    let len2 = bytes.saturating_sub(len1);
    let ptr1 = buffer.address + offset;
    let ptr2 = if len2 > 0 { buffer.address } else { 0 };

    if args[3] != 0 {
        cpu.mem.write_u32(args[3], ptr1);
    }
    if args[4] != 0 {
        cpu.mem.write_u32(args[4], len1);
    }
    if args[5] != 0 {
        cpu.mem.write_u32(args[5], ptr2);
    }
    if args[6] != 0 {
        cpu.mem.write_u32(args[6], len2);
    }
    finish(cpu, S_OK, continuation)
}

/// Copies unlocked guest PCM spans into the mixer sample store.
fn unlock(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let Some(number) = buffer_index(cpu, args[0]) else {
        return finish(cpu, S_OK, continuation);
    };
    let Some(buffer) = cpu.dsound.buffers.get(number).cloned() else {
        return finish(cpu, S_OK, continuation);
    };
    let spans = [(args[1], args[2]), (args[3], args[4])];
    let end = buffer.address.saturating_add(buffer.length);
    for (ptr, len) in spans {
        if ptr == 0 || len == 0 || ptr < buffer.address || ptr >= end {
            continue;
        }
        let offset = (ptr - buffer.address) as usize;
        let max_len = (end - ptr) as usize;
        let take = (len as usize).min(max_len);
        if !cpu.mem.is_readable(ptr, take) {
            continue;
        }
        let data = cpu.mem.bytes(ptr, take);
        if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
            mixer.write_sample_slice(buffer.voice_id, offset, data);
        }
    }
    if let Some(entry) = cpu.dsound.buffers.get_mut(number) {
        entry.synced = true;
    }
    finish(cpu, S_OK, continuation)
}

/// Starts playback on a buffer's mixer voice.
fn play(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    if let Some(number) = buffer_index(cpu, args[0]) {
        if let Some(buffer) = cpu.dsound.buffers.get(number).cloned() {
            if !buffer.synced && cpu.mem.is_readable(buffer.address, buffer.length as usize) {
                let data = cpu.mem.bytes(buffer.address, buffer.length as usize);
                if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
                    mixer.write_sample_slice(buffer.voice_id, 0, data);
                }
                if let Some(entry) = cpu.dsound.buffers.get_mut(number) {
                    entry.synced = true;
                }
            }
            let looping = args[3] & DSBPLAY_LOOPING != 0;
            cpu.dsound.engine.ensure_started();
            if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
                mixer.play(buffer.voice_id, looping);
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

fn set_current_position(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if let Some(buffer) = buffer_of(cpu, args[0]) {
        if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
            mixer.set_position(buffer.voice_id, args[1]);
        }
    }
    finish(cpu, S_OK, continuation)
}

fn set_format(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 && cpu.mem.is_readable(args[1], 18) {
        let raw = cpu.mem.read_bytes(args[1], 18);
        if raw.len() == 18 {
            let mut format = [0u8; 18];
            format.copy_from_slice(&raw);
            let decoded = WaveFormat::from_bytes(&format);
            if let Some(number) = buffer_index(cpu, args[0]) {
                if let Some(entry) = cpu.dsound.buffers.get_mut(number) {
                    entry.format = format;
                    entry.frequency = decoded.sample_rate;
                    let voice_id = entry.voice_id;
                    if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
                        mixer.set_format(voice_id, decoded);
                    }
                }
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

fn set_volume(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let volume = (args[1] as i32).clamp(-10_000, 0);
    if let Some(number) = buffer_index(cpu, args[0]) {
        if let Some(entry) = cpu.dsound.buffers.get_mut(number) {
            entry.volume = volume;
            let voice_id = entry.voice_id;
            if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
                mixer.set_volume(voice_id, volume);
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

fn set_pan(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let pan = (args[1] as i32).clamp(-10_000, 10_000);
    if let Some(number) = buffer_index(cpu, args[0]) {
        if let Some(entry) = cpu.dsound.buffers.get_mut(number) {
            entry.pan = pan;
            let voice_id = entry.voice_id;
            if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
                mixer.set_pan(voice_id, pan);
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

fn set_frequency(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if let Some(number) = buffer_index(cpu, args[0]) {
        if let Some(entry) = cpu.dsound.buffers.get_mut(number) {
            let decoded = WaveFormat::from_bytes(&entry.format);
            let frequency = if args[1] == 0 {
                decoded.sample_rate
            } else {
                args[1].clamp(100, 100_000)
            };
            entry.frequency = frequency;
            let voice_id = entry.voice_id;
            if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
                mixer.set_frequency(voice_id, frequency);
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

fn stop(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    if let Some(buffer) = buffer_of(cpu, args[0]) {
        if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
            mixer.stop(buffer.voice_id);
        }
    }
    finish(cpu, S_OK, continuation)
}

fn buffer_index(cpu: &Cpu, object: u32) -> Option<usize> {
    if object == 0 || !cpu.mem.is_readable(object + 4, 4) {
        return None;
    }
    Some(cpu.mem.read_u32(object + 4) as usize)
}

/// The buffer a guest address stands for.
fn buffer_of(cpu: &Cpu, object: u32) -> Option<SoundBuffer> {
    let index = buffer_index(cpu, object)?;
    cpu.dsound.buffers.get(index).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{DSBSTATUS_PLAYING, OUTPUT_RATE};

    fn call_method(cpu: &mut Cpu, handler: fn(&mut Cpu, u32) -> u32, slot: u32, args: &[u32]) -> u32 {
        cpu.sr(Reg::Esp, 0x0050_0000);
        for &arg in args.iter().rev() {
            cpu.push_u32(arg);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(handler(cpu, slot), 0x0040_0001);
        cpu.r(Reg::Eax)
    }

    fn make_secondary(cpu: &mut Cpu, ds_obj: u32, bytes: u32, rate: u32, channels: u16, bits: u16) -> u32 {
        let fmt = cpu.mem.alloc(18);
        let align = channels * (bits / 8);
        cpu.mem.write_u16(fmt, 1);
        cpu.mem.write_u16(fmt + 2, channels);
        cpu.mem.write_u32(fmt + 4, rate);
        cpu.mem.write_u32(fmt + 8, rate * align as u32);
        cpu.mem.write_u16(fmt + 12, align);
        cpu.mem.write_u16(fmt + 14, bits);
        cpu.mem.write_u16(fmt + 16, 0);

        let desc = cpu.mem.alloc(20);
        cpu.mem.write_u32(desc, 20);
        cpu.mem.write_u32(desc + 4, 0xE0); // ctrl flags
        cpu.mem.write_u32(desc + 8, bytes);
        cpu.mem.write_u32(desc + 16, fmt);
        let out = cpu.mem.alloc(4);
        assert_eq!(call_method(cpu, ds_method, 3, &[ds_obj, desc, out, 0]), S_OK);
        cpu.mem.read_u32(out)
    }

    #[test]
    fn lock_unlock_play_mix_and_stop_round_trip() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let ds_obj = new_object(&mut cpu);
        // The buffer is long enough that the play cursor cannot wrap: with
        // no audio device the cursor advances with the wall clock (the poll
        // of the status and of the position), so a buffer of eight frames
        // wraps on every poll and the read of the position answers zero.
        const BYTES: u32 = 65_536;
        let sb = make_secondary(&mut cpu, ds_obj, BYTES, OUTPUT_RATE, 1, 16);

        assert_eq!(call_method(&mut cpu, buffer_method, 15, &[sb, (-300i32) as u32]), S_OK);
        assert_eq!(call_method(&mut cpu, buffer_method, 16, &[sb, (-10_000i32) as u32]), S_OK);
        assert_eq!(call_method(&mut cpu, buffer_method, 17, &[sb, OUTPUT_RATE]), S_OK);

        let p1 = cpu.mem.alloc(4);
        let l1 = cpu.mem.alloc(4);
        let p2 = cpu.mem.alloc(4);
        let l2 = cpu.mem.alloc(4);
        assert_eq!(
            call_method(&mut cpu, buffer_method, 11, &[sb, 0, BYTES, p1, l1, p2, l2, 0]),
            S_OK
        );
        let ptr1 = cpu.mem.read_u32(p1);
        let len1 = cpu.mem.read_u32(l1);
        assert_eq!(len1, BYTES);
        assert_eq!(cpu.mem.read_u32(l2), 0);

        for i in 0..BYTES / 2 {
            cpu.mem.write_u16(ptr1 + i * 2, 12_000);
        }
        assert_eq!(call_method(&mut cpu, buffer_method, 19, &[sb, ptr1, len1, 0, 0]), S_OK);
        assert_eq!(call_method(&mut cpu, buffer_method, 12, &[sb, 0, 0, DSBPLAY_LOOPING]), S_OK);

        let status_out = cpu.mem.alloc(4);
        assert_eq!(call_method(&mut cpu, buffer_method, 9, &[sb, status_out]), S_OK);
        assert_eq!(cpu.mem.read_u32(status_out) & DSBSTATUS_PLAYING, DSBSTATUS_PLAYING);

        let mut mixed = [0i16; 8];
        cpu.dsound.engine.state.lock().unwrap().mix_into(&mut mixed);
        assert!(mixed[0] > 5_000, "expected audible left sample, got {}", mixed[0]);
        assert_eq!(mixed[1], 0, "hard left pan should keep right channel silent");

        let play_pos = cpu.mem.alloc(4);
        let write_pos = cpu.mem.alloc(4);
        assert_eq!(call_method(&mut cpu, buffer_method, 4, &[sb, play_pos, write_pos]), S_OK);
        assert!(cpu.mem.read_u32(play_pos) > 0);
        assert!(cpu.mem.read_u32(play_pos) < len1);

        assert_eq!(call_method(&mut cpu, buffer_method, 18, &[sb]), S_OK);
        assert_eq!(call_method(&mut cpu, buffer_method, 9, &[sb, status_out]), S_OK);
        assert_eq!(cpu.mem.read_u32(status_out), 0);
    }

    #[test]
    fn circular_lock_wraps_into_second_pointer() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let ds_obj = new_object(&mut cpu);
        let sb = make_secondary(&mut cpu, ds_obj, 8, OUTPUT_RATE, 1, 16);

        let p1 = cpu.mem.alloc(4);
        let l1 = cpu.mem.alloc(4);
        let p2 = cpu.mem.alloc(4);
        let l2 = cpu.mem.alloc(4);
        assert_eq!(
            call_method(&mut cpu, buffer_method, 11, &[sb, 6, 4, p1, l1, p2, l2, 0]),
            S_OK
        );
        let ptr1 = cpu.mem.read_u32(p1);
        let len1 = cpu.mem.read_u32(l1);
        let ptr2 = cpu.mem.read_u32(p2);
        let len2 = cpu.mem.read_u32(l2);
        assert_eq!((len1, len2), (2, 2));

        cpu.mem.write_u16(ptr1, 0x1122);
        cpu.mem.write_u16(ptr2, 0x3344);
        assert_eq!(
            call_method(&mut cpu, buffer_method, 19, &[sb, ptr1, len1, ptr2, len2]),
            S_OK
        );
        let voice_id = cpu.dsound.buffers[0].voice_id;
        let stored = cpu
            .dsound
            .engine
            .state
            .lock()
            .unwrap()
            .sample_bytes(voice_id)
            .unwrap();
        assert_eq!(&stored[6..8], &[0x22, 0x11]);
        assert_eq!(&stored[0..2], &[0x44, 0x33]);
    }

    #[test]
    fn duplicate_buffer_has_independent_play_state_and_shared_samples() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let ds_obj = new_object(&mut cpu);
        let first = make_secondary(&mut cpu, ds_obj, 8, OUTPUT_RATE, 1, 16);
        let dup_out = cpu.mem.alloc(4);
        assert_eq!(call_method(&mut cpu, ds_method, 5, &[ds_obj, first, dup_out]), S_OK);
        let second = cpu.mem.read_u32(dup_out);

        assert_eq!(call_method(&mut cpu, buffer_method, 12, &[first, 0, 0, DSBPLAY_LOOPING]), S_OK);
        let status_out = cpu.mem.alloc(4);
        assert_eq!(call_method(&mut cpu, buffer_method, 9, &[first, status_out]), S_OK);
        assert_eq!(cpu.mem.read_u32(status_out) & DSBSTATUS_PLAYING, DSBSTATUS_PLAYING);
        assert_eq!(call_method(&mut cpu, buffer_method, 9, &[second, status_out]), S_OK);
        assert_eq!(cpu.mem.read_u32(status_out), 0);

        let b0 = &cpu.dsound.buffers[0];
        let b1 = &cpu.dsound.buffers[1];
        assert_eq!(b0.address, b1.address);
        assert_ne!(b0.voice_id, b1.voice_id);
    }
}
