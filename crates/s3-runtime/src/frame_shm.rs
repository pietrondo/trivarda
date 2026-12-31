//! Shared-memory frame transport between the guest process and the launcher.
//!
//! Uses a single-writer, single-reader seqlock over a page-aligned mapping so
//! live frames move in memory without touching disk. Zero external crates are
//! required because the guest crate builds offline with only `std`.

use std::ptr;
use std::sync::atomic::{fence, AtomicU64, Ordering};

/// Environment variable carrying the shared-memory mapping name.
pub const ENV_VAR: &str = "RECOMP_FRAME_SHM";
/// Raw RGB565 little-endian pixel rows (2 bytes per pixel).
pub const MODE_RGB565: u32 = 2;
/// Packed RGB24 pixel bytes (3 bytes per pixel).
pub const MODE_RGB24: u32 = 3;

const HEADER_SIZE: usize = 64;
const MAX_PAYLOAD: usize = 1920 * 1080 * 4;
const CAPACITY: usize = HEADER_SIZE + MAX_PAYLOAD;

const OFF_WIDTH: usize = 8;
const OFF_HEIGHT: usize = 12;
const OFF_MODE: usize = 16;
const OFF_BYTE_LEN: usize = 20;

/// A mapped shared-memory frame slot shared between guest and launcher.
pub struct FrameShm {
    base: *mut u8,
    #[allow(dead_code)]
    platform: imp::Handle,
}

// SAFETY: The mapping pointer stays valid for the lifetime of `FrameShm` and
// synchronization across reader/writer uses atomic seqlock operations.
unsafe impl Send for FrameShm {}

impl FrameShm {
    /// Creates a new shared-memory frame mapping owned by the caller.
    pub fn create(name: &str) -> Option<Self> {
        if !valid_name(name) {
            return None;
        }
        let (base, platform) = imp::create(name, CAPACITY)?;
        // SAFETY: `base` points to `CAPACITY` writable bytes owned by this mapping.
        unsafe {
            ptr::write_bytes(base, 0, HEADER_SIZE);
        }
        Some(Self { base, platform })
    }

    /// Opens an existing shared-memory frame mapping created by the launcher.
    pub fn open(name: &str) -> Option<Self> {
        if !valid_name(name) {
            return None;
        }
        let (base, platform) = imp::open(name, CAPACITY)?;
        Some(Self { base, platform })
    }

    /// Returns the current seqlock counter (0 if empty, even when published).
    pub fn seq(&self) -> u64 {
        self.seq_atomic().load(Ordering::Acquire)
    }

    /// Writes RGB565 scanlines into the shared slot and publishes a new frame.
    pub fn write_rgb565_rows(
        &mut self,
        width: u32,
        height: u32,
        pitch: usize,
        source: &[u8],
    ) -> bool {
        let row_bytes = match (width as usize).checked_mul(2) {
            Some(value) if value > 0 => value,
            _ => return false,
        };
        let total = match row_bytes.checked_mul(height as usize) {
            Some(value) if value > 0 && value <= MAX_PAYLOAD => value,
            _ => return false,
        };
        // The source must hold every row of the picture, with the pitch
        // the caller gives it.
        let Some(needed) = pitch.checked_mul(height as usize) else {
            return false;
        };
        if pitch < row_bytes || source.len() < needed {
            return false;
        }

        let odd = self.begin_write();
        // SAFETY: `self.base` is valid for `CAPACITY` bytes, `total <= MAX_PAYLOAD`,
        // and the seqlock marks this write in progress with an odd sequence number.
        unsafe {
            self.write_header(width, height, MODE_RGB565, total as u32);
            let dst = self.base.add(HEADER_SIZE);
            if pitch == row_bytes {
                ptr::copy_nonoverlapping(source.as_ptr(), dst, total);
            } else {
                for row in 0..height as usize {
                    let src_row = source.as_ptr().add(row * pitch);
                    let dst_row = dst.add(row * row_bytes);
                    ptr::copy_nonoverlapping(src_row, dst_row, row_bytes);
                }
            }
        }
        self.end_write(odd);
        true
    }

    /// Writes packed RGB24 pixels into the shared slot and publishes a new frame.
    pub fn write_rgb24(&mut self, width: u32, height: u32, pixels: &[u8]) -> bool {
        let count = match (width as usize).checked_mul(height as usize) {
            Some(value) if value > 0 => value,
            _ => return false,
        };
        let total = match count.checked_mul(3) {
            Some(value) if value <= MAX_PAYLOAD && pixels.len() >= value => value,
            _ => return false,
        };

        let odd = self.begin_write();
        // SAFETY: `self.base` is valid for `CAPACITY` bytes, `total <= MAX_PAYLOAD`,
        // and the seqlock marks this write in progress with an odd sequence number.
        unsafe {
            self.write_header(width, height, MODE_RGB24, total as u32);
            ptr::copy_nonoverlapping(pixels.as_ptr(), self.base.add(HEADER_SIZE), total);
        }
        self.end_write(odd);
        true
    }

    /// Copies the latest frame into `out` if its sequence differs from `last_seq`.
    ///
    /// Returns `Some((seq, width, height, mode))` when a fresh consistent frame
    /// was copied.
    pub fn read_copy(
        &self,
        last_seq: u64,
        out: &mut Vec<u8>,
    ) -> Option<(u64, u32, u32, u32)> {
        for _ in 0..3 {
            let s1 = self.seq_atomic().load(Ordering::Acquire);
            if s1 == 0 || s1 == last_seq {
                return None;
            }
            if s1 & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }

            // SAFETY: Header offsets are within the 64-byte header region.
            let (width, height, mode, byte_len) = unsafe {
                (
                    read_u32_volatile(self.base, OFF_WIDTH),
                    read_u32_volatile(self.base, OFF_HEIGHT),
                    read_u32_volatile(self.base, OFF_MODE),
                    read_u32_volatile(self.base, OFF_BYTE_LEN) as usize,
                )
            };

            let bpp_bytes = match mode {
                MODE_RGB565 => 2usize,
                MODE_RGB24 => 3usize,
                _ => {
                    fence(Ordering::Acquire);
                    if self.seq_atomic().load(Ordering::Relaxed) != s1 {
                        continue;
                    }
                    return None;
                }
            };
            let expected = (width as usize)
                .checked_mul(height as usize)
                .and_then(|count| count.checked_mul(bpp_bytes));
            let Some(expected) = expected.filter(|&len| {
                len > 0 && len <= byte_len && byte_len <= MAX_PAYLOAD
            }) else {
                fence(Ordering::Acquire);
                if self.seq_atomic().load(Ordering::Relaxed) != s1 {
                    continue;
                }
                return None;
            };

            out.resize(expected, 0);
            // SAFETY: `expected <= MAX_PAYLOAD` so `HEADER_SIZE + expected <= CAPACITY`.
            // Consistency with any concurrent writer is verified via `s2 == s1` below.
            unsafe {
                ptr::copy_nonoverlapping(
                    self.base.add(HEADER_SIZE),
                    out.as_mut_ptr(),
                    expected,
                );
            }
            fence(Ordering::Acquire);
            let s2 = self.seq_atomic().load(Ordering::Relaxed);
            if s1 == s2 {
                return Some((s1, width, height, mode));
            }
        }
        None
    }

    fn seq_atomic(&self) -> &AtomicU64 {
        // SAFETY: OS file mappings are page-aligned, so offset 0 satisfies
        // `AtomicU64` alignment, and the mapping is at least `CAPACITY` bytes.
        unsafe { &*(self.base as *const AtomicU64) }
    }

    fn begin_write(&mut self) -> u64 {
        let current = self.seq_atomic().load(Ordering::Relaxed);
        let odd = (current & !1).wrapping_add(1);
        self.seq_atomic().store(odd, Ordering::Relaxed);
        fence(Ordering::Release);
        odd
    }

    fn end_write(&mut self, odd: u64) {
        let even = odd.wrapping_add(1);
        let next = if even == 0 { 2 } else { even };
        self.seq_atomic().store(next, Ordering::Release);
    }

    /// SAFETY: the offsets are inside the header of the mapping, which is
    /// at least `HEADER_SIZE` bytes long.
    unsafe fn write_header(&mut self, width: u32, height: u32, mode: u32, byte_len: u32) {
        write_u32_volatile(self.base, OFF_WIDTH, width);
        write_u32_volatile(self.base, OFF_HEIGHT, height);
        write_u32_volatile(self.base, OFF_MODE, mode);
        write_u32_volatile(self.base, OFF_BYTE_LEN, byte_len);
    }
}

impl Drop for FrameShm {
    fn drop(&mut self) {
        imp::close(self.base, CAPACITY, &mut self.platform);
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// SAFETY: the offset is inside the header of the mapping, which is at
/// least `HEADER_SIZE` bytes long and page aligned, so the word that is
/// read is aligned.
unsafe fn read_u32_volatile(base: *const u8, offset: usize) -> u32 {
    ptr::read_volatile(base.add(offset) as *const u32).to_le()
}

/// SAFETY: the offset is inside the header of the mapping, which is at
/// least `HEADER_SIZE` bytes long and page aligned, so the word that is
/// written is aligned.
unsafe fn write_u32_volatile(base: *mut u8, offset: usize, value: u32) {
    ptr::write_volatile(base.add(offset) as *mut u32, value.to_le());
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr;

    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;
    const PAGE_READWRITE: u32 = 0x04;
    const FILE_MAP_READ_WRITE: u32 = 0x0006;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileMappingW(
            file: *mut c_void,
            attributes: *mut c_void,
            protect: u32,
            max_size_high: u32,
            max_size_low: u32,
            name: *const u16,
        ) -> *mut c_void;
        fn OpenFileMappingW(
            desired_access: u32,
            inherit_handle: i32,
            name: *const u16,
        ) -> *mut c_void;
        fn MapViewOfFile(
            mapping: *mut c_void,
            desired_access: u32,
            offset_high: u32,
            offset_low: u32,
            bytes_to_map: usize,
        ) -> *mut c_void;
        fn UnmapViewOfFile(base: *const c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    pub struct Handle {
        mapping: *mut c_void,
    }

    fn wide_name(name: &str) -> Vec<u16> {
        format!("Local\\{name}\0").encode_utf16().collect()
    }

    pub fn create(name: &str, size: usize) -> Option<(*mut u8, Handle)> {
        let wide = wide_name(name);
        let size_u64 = size as u64;
        // SAFETY: Valid UTF-16 null-terminated name and pagefile-backed mapping.
        unsafe {
            let mapping = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null_mut(),
                PAGE_READWRITE,
                (size_u64 >> 32) as u32,
                size_u64 as u32,
                wide.as_ptr(),
            );
            if mapping.is_null() {
                return None;
            }
            let view = MapViewOfFile(mapping, FILE_MAP_READ_WRITE, 0, 0, size);
            if view.is_null() {
                CloseHandle(mapping);
                return None;
            }
            Some((view as *mut u8, Handle { mapping }))
        }
    }

    pub fn open(name: &str, size: usize) -> Option<(*mut u8, Handle)> {
        let wide = wide_name(name);
        // SAFETY: Valid UTF-16 null-terminated name; handle is checked for null.
        unsafe {
            let mapping = OpenFileMappingW(FILE_MAP_READ_WRITE, 0, wide.as_ptr());
            if mapping.is_null() {
                return None;
            }
            let view = MapViewOfFile(mapping, FILE_MAP_READ_WRITE, 0, 0, size);
            if view.is_null() {
                CloseHandle(mapping);
                return None;
            }
            Some((view as *mut u8, Handle { mapping }))
        }
    }

    pub fn close(base: *mut u8, _size: usize, handle: &mut Handle) {
        // SAFETY: View and mapping handle were created by this `Handle`.
        unsafe {
            if !base.is_null() {
                UnmapViewOfFile(base as *const c_void);
            }
            if !handle.mapping.is_null() {
                CloseHandle(handle.mapping);
                handle.mapping = ptr::null_mut();
            }
        }
    }
}

#[cfg(unix)]
mod imp {
    use std::ffi::c_void;
    use std::fs::{File, OpenOptions};
    use std::os::unix::io::AsRawFd;
    use std::path::{Path, PathBuf};
    use std::ptr;

    const PROT_READ: i32 = 1;
    const PROT_WRITE: i32 = 2;
    const MAP_SHARED: i32 = 1;
    const MAP_FAILED: *mut c_void = !0usize as *mut c_void;

    extern "C" {
        fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            fd: i32,
            offset: i64,
        ) -> *mut c_void;
        fn munmap(addr: *mut c_void, len: usize) -> i32;
    }

    pub struct Handle {
        _file: File,
        unlink_path: Option<PathBuf>,
    }

    fn shm_path(name: &str) -> PathBuf {
        let shm_dir = Path::new("/dev/shm");
        if shm_dir.is_dir() {
            shm_dir.join(name)
        } else {
            std::env::temp_dir().join(name)
        }
    }

    pub fn create(name: &str, size: usize) -> Option<(*mut u8, Handle)> {
        let path = shm_path(name);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .ok()?;
        if file.set_len(size as u64).is_err() {
            let _ = std::fs::remove_file(&path);
            return None;
        }
        // SAFETY: `file` is open read/write and sized to `size` bytes.
        let view = unsafe {
            mmap(
                ptr::null_mut(),
                size,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if view == MAP_FAILED || view.is_null() {
            let _ = std::fs::remove_file(&path);
            return None;
        }
        Some((
            view as *mut u8,
            Handle {
                _file: file,
                unlink_path: Some(path),
            },
        ))
    }

    pub fn open(name: &str, size: usize) -> Option<(*mut u8, Handle)> {
        let path = shm_path(name);
        let file = OpenOptions::new().read(true).write(true).open(&path).ok()?;
        if file.metadata().ok()?.len() < size as u64 {
            return None;
        }
        // SAFETY: `file` is open read/write and verified to hold at least `size` bytes.
        let view = unsafe {
            mmap(
                ptr::null_mut(),
                size,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if view == MAP_FAILED || view.is_null() {
            return None;
        }
        Some((
            view as *mut u8,
            Handle {
                _file: file,
                unlink_path: None,
            },
        ))
    }

    pub fn close(base: *mut u8, size: usize, handle: &mut Handle) {
        // SAFETY: `base` was returned by `mmap` with length `size`.
        unsafe {
            if !base.is_null() {
                munmap(base as *mut c_void, size);
            }
        }
        if let Some(path) = handle.unlink_path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static TEST_ID: AtomicU64 = AtomicU64::new(1);

    fn unique_name(tag: &str) -> String {
        let id = TEST_ID.fetch_add(1, Ordering::Relaxed);
        format!("trivarda-test-{tag}-{}-{id}", std::process::id())
    }

    #[test]
    fn round_trip_rgb565_tight_and_padded_pitch() {
        let name = unique_name("rgb565");
        let reader = FrameShm::create(&name).expect("create shm");
        let mut writer = FrameShm::open(&name).expect("open shm");

        assert_eq!(reader.seq(), 0);
        let mut buf = Vec::new();
        assert!(reader.read_copy(0, &mut buf).is_none());

        // Tight pitch: 2x2 RGB565.
        let tight = [0x00u8, 0xF8, 0xE0, 0x07, 0x1F, 0x00, 0xFF, 0xFF];
        assert!(writer.write_rgb565_rows(2, 2, 4, &tight));
        let (seq1, w, h, mode) = reader.read_copy(0, &mut buf).expect("read tight");
        assert!(seq1 > 0 && seq1 % 2 == 0);
        assert_eq!((w, h, mode), (2, 2, MODE_RGB565));
        assert_eq!(buf, tight);
        assert!(reader.read_copy(seq1, &mut buf).is_none());

        // Padded pitch: 2x2 RGB565 with 2 padding bytes per row.
        let padded = [
            0x1F, 0x00, 0xFF, 0xFF, 0xAA, 0xBB, 0x00, 0xF8, 0xE0, 0x07, 0xCC, 0xDD,
        ];
        assert!(writer.write_rgb565_rows(2, 2, 6, &padded));
        let (seq2, w2, h2, mode2) = reader.read_copy(seq1, &mut buf).expect("read padded");
        assert!(seq2 > seq1 && seq2 % 2 == 0);
        assert_eq!((w2, h2, mode2), (2, 2, MODE_RGB565));
        assert_eq!(buf, [0x1F, 0x00, 0xFF, 0xFF, 0x00, 0xF8, 0xE0, 0x07]);
    }

    #[test]
    fn round_trip_rgb24() {
        let name = unique_name("rgb24");
        let reader = FrameShm::create(&name).expect("create shm");
        let mut writer = FrameShm::open(&name).expect("open shm");
        let pixels = [255u8, 0, 0, 0, 255, 0, 0, 0, 255, 10, 20, 30];
        assert!(writer.write_rgb24(2, 2, &pixels));
        let mut buf = Vec::new();
        let (seq, w, h, mode) = reader.read_copy(0, &mut buf).expect("read rgb24");
        assert!(seq > 0 && seq % 2 == 0);
        assert_eq!((w, h, mode), (2, 2, MODE_RGB24));
        assert_eq!(buf, pixels);
    }

    #[test]
    fn rejects_oversized_or_empty_frames() {
        let name = unique_name("reject");
        let _reader = FrameShm::create(&name).expect("create shm");
        let mut writer = FrameShm::open(&name).expect("open shm");
        assert!(!writer.write_rgb565_rows(0, 2, 0, &[]));
        assert!(!writer.write_rgb565_rows(2, 0, 4, &[]));
        assert!(!writer.write_rgb565_rows(2, 2, 2, &[0; 8]));
        assert!(!writer.write_rgb565_rows(4096, 4096, 8192, &[]));
        assert!(!writer.write_rgb24(0, 1, &[]));
        assert!(!writer.write_rgb24(2, 2, &[0; 6]));
        assert!(!writer.write_rgb24(4096, 4096, &[]));
        assert!(FrameShm::create("../bad").is_none());
        assert!(FrameShm::open("").is_none());
    }
}
