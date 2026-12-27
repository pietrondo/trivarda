//! The buffers of sound the game makes, and what it asks of them.

use super::*;
/// Makes a buffer of sound: the memory the game writes its samples in.
pub(super) fn create_sound_buffer(cpu: &mut Cpu) -> u32 {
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
pub(super) fn get_caps(cpu: &mut Cpu) -> u32 {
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
pub(super) fn duplicate_sound_buffer(cpu: &mut Cpu) -> u32 {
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
pub(super) fn get_speaker_config(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 4);
    }
    finish(cpu, S_OK, continuation)
}

/// What a buffer of sound can do.
pub(super) fn buffer_caps(cpu: &mut Cpu) -> u32 {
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
pub(super) fn get_current_position(cpu: &mut Cpu) -> u32 {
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
pub(super) fn get_format(cpu: &mut Cpu) -> u32 {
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
pub(super) fn get_volume(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let volume = buffer_of(cpu, args[0]).map(|buffer| buffer.volume).unwrap_or(0);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], volume as u32);
    }
    finish(cpu, S_OK, continuation)
}

/// The pan of the buffer.
pub(super) fn get_pan(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let pan = buffer_of(cpu, args[0]).map(|buffer| buffer.pan).unwrap_or(0);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], pan as u32);
    }
    finish(cpu, S_OK, continuation)
}

/// The frequency of the samples of the buffer.
pub(super) fn get_frequency(cpu: &mut Cpu) -> u32 {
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
pub(super) fn get_status(cpu: &mut Cpu) -> u32 {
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

