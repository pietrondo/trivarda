//! DirectSound: the sounds of the game, with no sound card.
//!
//! The game of 1998 asks for DirectSound at run time, with LoadLibraryA
//! and GetProcAddress, and then talks to it with the tables of COM.
//! Here the objects of DirectSound are built in the memory of the guest
//! and their tables point to the functions of this file: every call
//! works and no sound is heard.

use crate::ddraw::{build_vtable, finish, pop_frame, query_interface, simple_method};
use crate::dsound_table::{DIRECTSOUND_METHODS, SOUNDBUFFER_METHODS};
use crate::Cpu;

/// The result of a call that worked.
const S_OK: u32 = 0;
/// The result of a call the runtime does not know.
const S_NOT_IMPLEMENTED: u32 = 0x8000_0001;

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
}

/// A buffer of sound: the memory the game writes its samples in.
#[derive(Clone)]
pub struct SoundBuffer {
    /// Where the samples are.
    pub address: u32,
    /// How many bytes of samples there are.
    pub length: u32,
    /// The format of the samples.
    pub format: [u8; 18],
}

impl Dsound {
    pub fn new() -> Dsound {
        Dsound {
            buffers: Vec::new(),
        }
    }
}

/// Creates the object of DirectSound.
///
/// The game asks for it with the address it found in dsound.dll.
pub fn direct_sound_create(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let object = new_object(cpu);
    // The address of the object goes where the game asked for it.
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

/// The methods of the object of DirectSound.
pub fn ds_method(cpu: &mut Cpu, slot: u32) -> u32 {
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
    let bytes = cpu.mem.read_u32(desc + 8);
    let format = cpu.mem.read_u32(desc + 16);
    // A buffer without bytes is the one of the device: the game locks
    // it and writes the silence.
    let length = if bytes == 0 { 0x1_0000 } else { bytes };
    let mut samples = PCM_STEREO_22050;
    if format != 0 {
        let asked = cpu.mem.read_bytes(format, 18);
        if asked.len() == 18 {
            samples.copy_from_slice(&asked);
        }
    }
    let address = cpu.mem.alloc(length);
    let number = cpu.dsound.buffers.len() as u32;
    cpu.dsound.buffers.push(SoundBuffer {
        address,
        length,
        format: samples,
    });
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
        // Primary and secondary buffers, mono and stereo, eight and
        // sixteen bits, at any rate.
        cpu.mem.write_u32(caps + 4, 0x0000_0F1F);
        cpu.mem.write_u32(caps + 8, 8000);
        cpu.mem.write_u32(caps + 12, 48000);
        cpu.mem.write_u32(caps + 16, 1);
        cpu.mem.write_u32(caps + 80, 10);
    }
    finish(cpu, S_OK, continuation)
}

/// Makes another object for the same buffer of sound.
fn duplicate_sound_buffer(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[1] == 0 {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    }
    let number = cpu.mem.read_u32(args[1] + 4);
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
    let length = buffer_of(cpu, args[0]).map(|buffer| buffer.length).unwrap_or(0);
    if args[1] != 0 {
        let caps = args[1];
        cpu.mem.write_u32(caps, 20);
        cpu.mem.write_u32(caps + 4, 0);
        cpu.mem.write_u32(caps + 8, length);
        cpu.mem.write_u32(caps + 12, 10);
        cpu.mem.write_u32(caps + 16, 0);
    }
    finish(cpu, S_OK, continuation)
}

/// Where the sound of the buffer is: the game only looks at it.
fn get_current_position(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    for pointer in [args[1], args[2]] {
        if pointer != 0 {
            cpu.mem.write_u32(pointer, 0);
        }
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
        for (index, byte) in format.iter().enumerate() {
            cpu.mem.write_u8(args[1] + index as u32, *byte);
        }
    }
    if args[3] != 0 {
        cpu.mem.write_u32(args[3], 18);
    }
    finish(cpu, S_OK, continuation)
}

/// The volume of the buffer, in hundredths of a decibel: no change.
fn get_volume(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0);
    }
    finish(cpu, S_OK, continuation)
}

/// The pan of the buffer: the middle.
fn get_pan(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0);
    }
    finish(cpu, S_OK, continuation)
}

/// The frequency of the samples of the buffer.
fn get_frequency(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 22050);
    }
    finish(cpu, S_OK, continuation)
}

/// The state of the buffer.
///
/// No sound is heard, so a sound is finished as soon as it starts.
fn get_status(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0);
    }
    finish(cpu, S_OK, continuation)
}

/// Gives the game a place to write the samples of a sound.
fn lock(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 8);
    let buffer = match buffer_of(cpu, args[0]) {
        Some(buffer) => buffer,
        None => return finish(cpu, S_NOT_IMPLEMENTED, continuation),
    };
    let bytes = args[2];
    // The game writes as many bytes as it asked for: the buffer gets
    // the room it needs.
    let address = if bytes > buffer.length {
        let address = cpu.mem.alloc(bytes);
        let number = cpu.mem.read_u32(args[0] + 4) as usize;
        if let Some(buffer) = cpu.dsound.buffers.get_mut(number) {
            buffer.address = address;
            buffer.length = bytes;
        }
        address
    } else {
        buffer.address
    };
    if args[3] != 0 {
        cpu.mem.write_u32(args[3], address);
    }
    if args[4] != 0 {
        cpu.mem.write_u32(args[4], bytes);
    }
    // The samples do not go round the end of the buffer: the second
    // part of them is empty.
    if args[5] != 0 {
        cpu.mem.write_u32(args[5], 0);
    }
    if args[6] != 0 {
        cpu.mem.write_u32(args[6], 0);
    }
    finish(cpu, S_OK, continuation)
}

/// Starts a sound: nothing is heard.
fn play(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 4);
    finish(cpu, S_OK, continuation)
}

/// The buffer a guest address stands for.
fn buffer_of(cpu: &Cpu, object: u32) -> Option<SoundBuffer> {
    if object == 0 {
        return None;
    }
    let number = cpu.mem.read_u32(object + 4);
    cpu.dsound.buffers.get(number as usize).cloned()
}
