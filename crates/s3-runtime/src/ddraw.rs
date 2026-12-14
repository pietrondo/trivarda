//! DirectDraw: the objects, the surfaces and the pixels of the game.
//!
//! The game of 1998 asks for DirectDraw 6 at run time, with
//! LoadLibrary and GetProcAddress, and then talks to it with the tables
//! of COM. Here the objects of DirectDraw are built in the memory of the
//! guest, their tables point to the functions of this file, and the
//! picture the game draws is written to a file the launcher shows.

use crate::ddraw_table::{DIRECTDRAW_METHODS, SURFACE_METHODS};
use crate::{Cpu, Reg};

/// The result of a call that worked.
const S_OK: u32 = 0;
/// The result of a call that did nothing.
const S_NOT_IMPLEMENTED: u32 = 0x8000_0001;

/// The state of DirectDraw inside the guest.
pub struct Ddraw {
    /// The mode of the screen: width, height and bits per pixel.
    pub width: u32,
    pub height: u32,
    pub bpp: u32,
    /// The surfaces, by their number.
    pub surfaces: Vec<Surface>,
    /// Where the picture is written, so the launcher can show it.
    pub frame_path: Option<std::path::PathBuf>,
}

/// A surface of the game: a rectangle of pixels in the memory of the
/// guest.
#[derive(Clone)]
pub struct Surface {
    /// Where the pixels are.
    pub address: u32,
    pub width: u32,
    pub height: u32,
    pub bpp: u32,
    /// The distance between two lines of pixels.
    pub pitch: u32,
    /// True for the surface of the screen.
    pub primary: bool,
}

impl Ddraw {
    pub fn new() -> Ddraw {
        let frame_path = crate::data_dir().map(|folder| folder.join("frame.raw"));
        Ddraw {
            width: 640,
            height: 480,
            bpp: 16,
            surfaces: Vec::new(),
            frame_path,
        }
    }

    /// The surface of the screen, if it is there.
    fn primary(&self) -> Option<&Surface> {
        self.surfaces.iter().find(|surface| surface.primary)
    }
}

/// Creates the object of DirectDraw.
///
/// The game asks for it with the address it found in ddraw.dll.
pub fn direct_draw_create(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let object = new_object(cpu);
    // The address of the object goes where the game asked for it.
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], object);
    }
    finish(cpu, S_OK, continuation)
}

/// Makes the object of DirectDraw, with its table of methods.
pub fn new_object(cpu: &mut Cpu) -> u32 {
    let vtable = build_vtable(cpu, "dd", DIRECTDRAW_METHODS);
    let object = cpu.mem.alloc(4);
    cpu.mem.write_u32(object, vtable);
    object
}

/// Tells the game the modes of the screen.
pub fn direct_draw_enumerate(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let modes = modes();
    for mode in &modes {
        let desc = cpu.mem.alloc(52);
        write_desc(cpu, desc, mode.0, mode.1, mode.2, mode.3);
        if !call_back(cpu, args[0], args[1], &[desc]) {
            break;
        }
    }
    finish(cpu, S_OK, continuation)
}

/// The methods of the object of DirectDraw.
pub fn dd_method(cpu: &mut Cpu, slot: u32) -> u32 {
    let (_, _) = (0u32, 0u32);
    match slot {
        0 => query_interface(cpu),
        6 => create_surface(cpu),
        8 => enum_display_modes(cpu),
        11 => get_caps(cpu),
        12 => get_display_mode(cpu),
        19 => restore_display_mode(cpu),
        20 => set_cooperative_level(cpu),
        21 => set_display_mode(cpu),
        _ => simple_method(cpu, DIRECTDRAW_METHODS, slot),
    }
}

/// The methods of a surface.
pub fn surface_method(cpu: &mut Cpu, slot: u32) -> u32 {
    match slot {
        6 => lock(cpu),
        7 => unlock(cpu),
        8 => flip(cpu),
        9 => blt(cpu),
        14 => get_dc(cpu),
        17 => get_surface_desc(cpu),
        _ => simple_method(cpu, SURFACE_METHODS, slot),
    }
}

/// A method that only has to answer that it did nothing.
pub(crate) fn simple_method(cpu: &mut Cpu, methods: &[(&str, u32)], slot: u32) -> u32 {
    let count = methods.get(slot as usize).map(|(_, args)| *args).unwrap_or(1);
    let (_, continuation) = pop_frame(cpu, count);
    finish(cpu, S_OK, continuation)
}

/// The game asks if the object is another one: it always is.
pub(crate) fn query_interface(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], args[0]);
    }
    finish(cpu, S_OK, continuation)
}

/// Creates a surface: the screen itself or a place to draw in.
fn create_surface(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let desc = args[1];
    let flags = cpu.mem.read_u32(desc + 4);
    let height = cpu.mem.read_u32(desc + 8);
    let width = cpu.mem.read_u32(desc + 12);
    let caps = cpu.mem.read_u32(desc + 40);
    // The caps of the primary surface say that it is the screen.
    let primary = caps & 0x1 != 0;
    let (width, height) = if width == 0 || height == 0 {
        (cpu.ddraw.width, cpu.ddraw.height)
    } else {
        (width, height)
    };
    // The depth of the surface: the game asks for it in the
    // structure of the surface.
    let asked = cpu.mem.read_u32(desc + 20);
    let bpp = if asked == 0 { cpu.ddraw.bpp } else { asked };
    let pitch = width * (bpp / 8);
    let address = cpu.mem.alloc(pitch * height);
    let vtable = build_vtable(cpu, "surface", SURFACE_METHODS);
    let object = cpu.mem.alloc(8);
    cpu.mem.write_u32(object, vtable);
    let number = cpu.ddraw.surfaces.len() as u32;
    cpu.mem.write_u32(object + 4, number);
    cpu.ddraw.surfaces.push(Surface {
        address,
        width,
        height,
        bpp,
        pitch,
        primary,
    });
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], object);
    }
    let _ = flags;
    finish(cpu, S_OK, continuation)
}

/// Tells the game the modes of the screen.
fn enum_display_modes(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    for mode in &modes() {
        let desc = cpu.mem.alloc(52);
        write_desc(cpu, desc, mode.0, mode.1, mode.2, mode.3);
        if !call_back(cpu, args[3], args[2], &[desc]) {
            break;
        }
    }
    finish(cpu, S_OK, continuation)
}

/// The modes of the screen: the ones the game of 1998 knows.
fn modes() -> Vec<(u32, u32, u32, u32)> {
    let mut modes = Vec::new();
    for height in [480u32, 600, 768] {
        let width = match height {
            480 => 640,
            600 => 800,
            _ => 1024,
        };
        for bpp in [8u32, 16, 32] {
            modes.push((width, height, bpp, 0));
        }
    }
    modes
}

/// Writes what the game wants to know about the screen.
fn write_desc(cpu: &mut Cpu, desc: u32, width: u32, height: u32, bpp: u32, pitch: u32) {
    cpu.mem.write_u32(desc, 52);
    cpu.mem.write_u32(desc + 4, 0x2 | 0x4 | 0x8 | 0x20);
    cpu.mem.write_u32(desc + 8, height);
    cpu.mem.write_u32(desc + 12, width);
    cpu.mem.write_u32(desc + 16, pitch);
    cpu.mem.write_u32(desc + 20, bpp);
    cpu.mem.write_u32(desc + 40, 0x1);
}

/// The capabilities of the screen.
fn get_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    for pointer in [args[1], args[2]] {
        if pointer == 0 {
            continue;
        }
        cpu.mem.write_u32(pointer, 124);
        cpu.mem.write_u32(pointer + 4, 0x0000_0081);
        cpu.mem.write_u32(pointer + 8, 0x0000_2000);
        cpu.mem.write_u32(pointer + 76, 16 * 1024 * 1024);
        cpu.mem.write_u32(pointer + 80, 12);
    }
    finish(cpu, S_OK, continuation)
}

/// The mode the screen is in.
fn get_display_mode(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        write_desc(
            cpu,
            args[1],
            cpu.ddraw.width,
            cpu.ddraw.height,
            cpu.ddraw.bpp,
            cpu.ddraw.width * (cpu.ddraw.bpp / 8),
        );
    }
    finish(cpu, S_OK, continuation)
}

/// The mode the game asks for.
fn set_display_mode(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 6);
    cpu.ddraw.width = args[1];
    cpu.ddraw.height = args[2];
    cpu.ddraw.bpp = args[3];
    // The surface of the screen is made again, with the new mode.
    cpu.ddraw.surfaces.retain(|surface| !surface.primary);
    finish(cpu, S_OK, continuation)
}

/// The window of the game.
fn set_cooperative_level(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 3);
    finish(cpu, S_OK, continuation)
}

/// The screen goes back to the mode of the desktop.
fn restore_display_mode(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, S_OK, continuation)
}

/// Gives the game the place to draw.
///
/// The method fills the structure of the surface and gives the place of
/// the pixels where the game asked for it.
fn lock(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let object = args[0];
    let number = cpu.mem.read_u32(object + 4);
    let surface = match cpu.ddraw.surfaces.get(number as usize) {
        Some(surface) => surface.clone(),
        None => return finish(cpu, S_NOT_IMPLEMENTED, continuation),
    };
    let desc = args[1];
    if desc != 0 {
        cpu.mem.write_u32(desc, 52);
        cpu.mem.write_u32(desc + 4, 0x8 | 0x10);
        cpu.mem.write_u32(desc + 8, surface.height);
        cpu.mem.write_u32(desc + 12, surface.width);
        cpu.mem.write_u32(desc + 16, surface.pitch);
        cpu.mem.write_u32(desc + 20, surface.bpp);
        cpu.mem.write_u32(desc + 24, 1);
        cpu.mem.write_u32(desc + 40, 0x0000_0001 | 0x0000_0400 | 0x0000_0800);
    }
    // The place of the pixels.
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], surface.address);
    }
    finish(cpu, S_OK, continuation)
}

/// The game is done with the place to draw.
fn unlock(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 4);
    finish(cpu, S_OK, continuation)
}

/// Puts the picture of one surface on the screen.
fn flip(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let source = surface_of(cpu, args[0]);
    let target = surface_of(cpu, args[1]);
    if let (Some(source), Some(target)) = (source, target) {
        let (source, target) = (source.clone(), target.clone());
        copy_surface(cpu, &source, &target, None, None);
        if target.primary {
            dump_frame(cpu);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// Copies a part of a surface on another one.
///
/// The method takes the surface of the destination, the rectangle of the
/// source, the surface of the source and its rectangle.
fn blt(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 8);
    let source = surface_of(cpu, args[3]);
    let target = surface_of(cpu, args[1]);
    if let (Some(source), Some(target)) = (source, target) {
        let (source, target) = (source.clone(), target.clone());
        let source_rect = read_rect(cpu, args[4]);
        let target_rect = read_rect(cpu, args[2]);
        copy_surface(cpu, &source, &target, source_rect, target_rect);
        if target.primary {
            dump_frame(cpu);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// The device of the surface: the game does not draw with it.
fn get_dc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0x0001_0001);
    }
    finish(cpu, S_OK, continuation)
}

/// What the surface is.
fn get_surface_desc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let surface = match surface_of(cpu, args[0]) {
        Some(surface) => surface.clone(),
        None => return finish(cpu, S_NOT_IMPLEMENTED, continuation),
    };
    if args[1] != 0 {
        write_desc(
            cpu,
            args[1],
            surface.width,
            surface.height,
            surface.bpp,
            surface.pitch,
        );
        cpu.mem.write_u32(args[1] + 28, surface.address);
    }
    finish(cpu, S_OK, continuation)
}

/// The surface a guest address stands for.
fn surface_of(cpu: &Cpu, object: u32) -> Option<Surface> {
    if object == 0 {
        return None;
    }
    let number = cpu.mem.read_u32(object + 4);
    cpu.ddraw.surfaces.get(number as usize).cloned()
}

/// A rectangle of the game: left, top, right, bottom.
fn read_rect(cpu: &Cpu, pointer: u32) -> Option<(u32, u32, u32, u32)> {
    if pointer == 0 {
        return None;
    }
    Some((
        cpu.mem.read_u32(pointer) as i32 as u32,
        cpu.mem.read_u32(pointer + 4) as i32 as u32,
        cpu.mem.read_u32(pointer + 8) as i32 as u32,
        cpu.mem.read_u32(pointer + 12) as i32 as u32,
    ))
}

/// Copies the pixels of a surface on another one.
fn copy_surface(
    cpu: &mut Cpu,
    source: &Surface,
    target: &Surface,
    source_rect: Option<(u32, u32, u32, u32)>,
    target_rect: Option<(u32, u32, u32, u32)>,
) {
    let bytes = source.bpp / 8;
    let (source_left, source_top, source_right, source_bottom) =
        source_rect.unwrap_or((0, 0, source.width, source.height));
    let (target_left, target_top, target_right, target_bottom) =
        target_rect.unwrap_or((0, 0, target.width, target.height));
    let width = source_right.saturating_sub(source_left).min(target_right.saturating_sub(target_left));
    let height = source_bottom
        .saturating_sub(source_top)
        .min(target_bottom.saturating_sub(target_top));
    for row in 0..height {
        for column in 0..width {
            let from = source.address
                + (source_top + row) * source.pitch
                + (source_left + column) * bytes;
            let to = target.address
                + (target_top + row) * target.pitch
                + (target_left + column) * bytes;
            for byte in 0..bytes {
                let value = cpu.mem.read_u8(from + byte);
                cpu.mem.write_u8(to + byte, value);
            }
        }
    }
}

/// The pixels of the screen: three bytes of colour for every pixel.
pub fn primary_picture(cpu: &Cpu) -> Option<(u32, u32, Vec<u8>)> {
    let surface = cpu.ddraw.primary()?.clone();
    if surface.width == 0 || surface.height == 0 {
        return None;
    }
    let bytes = surface.bpp / 8;
    if bytes == 0 {
        return None;
    }
    let needed = surface.pitch as u64 * surface.height as u64;
    if needed > usize::MAX as u64 || !cpu.mem.is_readable(surface.address, needed as usize) {
        return None;
    }
    let mut picture = Vec::with_capacity((surface.width * surface.height * 3) as usize);
    for row in 0..surface.height {
        for column in 0..surface.width {
            let address = surface.address + row * surface.pitch + column * bytes;
            let colour = match bytes {
                2 => cpu.mem.read_u16(address) as u32,
                4 => cpu.mem.read_u32(address),
                _ => cpu.mem.read_u8(address) as u32,
            };
            let (red, green, blue) = match bytes {
                2 => (
                    ((colour >> 11) & 0x1F) << 3,
                    ((colour >> 5) & 0x3F) << 2,
                    (colour & 0x1F) << 3,
                ),
                4 => (
                    (colour >> 16) & 0xFF,
                    (colour >> 8) & 0xFF,
                    colour & 0xFF,
                ),
                _ => (colour, colour, colour),
            };
            picture.push(red as u8);
            picture.push(green as u8);
            picture.push(blue as u8);
        }
    }
    Some((surface.width, surface.height, picture))
}

/// Writes the picture of the screen to the file the launcher shows.
fn dump_frame(cpu: &mut Cpu) {
    let path = cpu.ddraw.frame_path.clone();
    if path.is_none() && !crate::bench::active() {
        return;
    }
    let (width, height, picture) = match primary_picture(cpu) {
        Some(picture) => picture,
        None => return,
    };
    crate::bench::frame_presented(cpu, width, height, &picture);
    if crate::bench::active() {
        return;
    }
    let Some(path) = path else {
        return;
    };
    let mut file = Vec::with_capacity(picture.len() + 8);
    file.extend_from_slice(&width.to_le_bytes());
    file.extend_from_slice(&height.to_le_bytes());
    file.extend_from_slice(&picture);
    let _ = std::fs::write(path, file);
}

/// Builds the table of an object: it points to the functions of the
/// guest that stand for the methods.
pub(crate) fn build_vtable(cpu: &mut Cpu, kind: &str, methods: &[(&str, u32)]) -> u32 {
    let vtable = cpu.mem.alloc((methods.len() * 4) as u32);
    for (slot, _) in methods.iter().enumerate() {
        let name = format!("{kind}:{slot}");
        let address = match crate::symbol(&name) {
            Some(address) => address,
            None => continue,
        };
        cpu.mem.write_u32(vtable + 4 * slot as u32, address);
    }
    vtable
}

/// Takes the frame of the call off the stack: the arguments and the
/// address the game continues at.
pub(crate) fn pop_frame(cpu: &mut Cpu, count: u32) -> (Vec<u32>, u32) {
    let mut args = vec![0u32; count as usize];
    let stack = cpu.r(Reg::Esp);
    for (index, arg) in args.iter_mut().enumerate() {
        *arg = cpu.mem.read_u32(stack + 4 * (index as u32 + 1));
    }
    let continuation = cpu.pop_u32();
    for _ in 0..count {
        cpu.pop_u32();
    }
    (args, continuation)
}

/// Leaves the result of the call in EAX and gives the address back.
pub(crate) fn finish(cpu: &mut Cpu, result: u32, continuation: u32) -> u32 {
    cpu.sr(Reg::Eax, result);
    continuation
}

/// Calls a function of the game, like the ones that list the modes.
fn call_back(cpu: &mut Cpu, function: u32, context: u32, args: &[u32]) -> bool {
    if function == 0 {
        return true;
    }
    // The address the game comes back to: the runtime knows it.
    const BACK: u32 = 0x7FFF_FF00;
    for arg in args.iter().rev() {
        cpu.push_u32(*arg);
    }
    cpu.push_u32(context);
    cpu.push_u32(BACK);
    let back = crate::run_guest(cpu, function);
    back == BACK
}
