//! The playing of the sound: the lock of a buffer, the play and the stop.

use super::*;
/// Gives the game pointers to write PCM samples, handling circular wraps.
pub(super) fn lock(cpu: &mut Cpu) -> u32 {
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
pub(super) fn unlock(cpu: &mut Cpu) -> u32 {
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
pub(super) fn play(cpu: &mut Cpu) -> u32 {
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

pub(super) fn set_current_position(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if let Some(buffer) = buffer_of(cpu, args[0]) {
        if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
            mixer.set_position(buffer.voice_id, args[1]);
        }
    }
    finish(cpu, S_OK, continuation)
}

pub(super) fn set_format(cpu: &mut Cpu) -> u32 {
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

pub(super) fn set_volume(cpu: &mut Cpu) -> u32 {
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

pub(super) fn set_pan(cpu: &mut Cpu) -> u32 {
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

pub(super) fn set_frequency(cpu: &mut Cpu) -> u32 {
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

pub(super) fn stop(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    if let Some(buffer) = buffer_of(cpu, args[0]) {
        if let Ok(mut mixer) = cpu.dsound.engine.state.lock() {
            mixer.stop(buffer.voice_id);
        }
    }
    finish(cpu, S_OK, continuation)
}

pub(super) fn buffer_index(cpu: &Cpu, object: u32) -> Option<usize> {
    if object == 0 || !cpu.mem.is_readable(object + 4, 4) {
        return None;
    }
    Some(cpu.mem.read_u32(object + 4) as usize)
}

/// The buffer a guest address stands for.
pub(super) fn buffer_of(cpu: &Cpu, object: u32) -> Option<SoundBuffer> {
    let index = buffer_index(cpu, object)?;
    cpu.dsound.buffers.get(index).cloned()
}

