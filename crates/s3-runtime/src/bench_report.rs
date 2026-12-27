//! The report of the bench: the summary it writes and the picture of the
//! last frame.

use super::*;
pub(super) fn on_panic(payload: &(dyn std::any::Any + Send), location: &str) -> ! {
    let message = payload
        .downcast_ref::<&str>()
        .map(|text| text.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic with no message".to_string());
    let reason = short_reason(&message);
    let address = crate::CURRENT_EIP.load(Ordering::Relaxed);
    let log = if location.is_empty() {
        message.clone()
    } else {
        format!("{message} (at {location})")
    };
    match BENCH.try_lock() {
        Ok(mut guard) => {
            if let Some(bench) = guard.as_mut() {
                if !bench.done {
                    let stop = bench.out_dir.join("stop.png");
                    let note = save_capture(None, bench, &stop);
                    bench.screenshots.push(note);
                    write_summary(bench, "stopped-by-runtime", &reason, address, &log);
                    bench.done = true;
                }
            }
        }
        Err(_) => write_fallback_summary(&reason, address, &log),
    }
    eprintln!("s3-bench: stopped by runtime: {reason}");
    std::process::exit(EXIT_STOPPED);
}

pub(super) fn write_fallback_summary(reason: &str, address: u32, log: &str) {
    let out = match std::env::var_os("RECOMP_BENCH_OUT") {
        Some(value) => PathBuf::from(value),
        None => return,
    };
    let mut text = String::new();
    let _ = writeln!(text, "s3 bench summary");
    let _ = writeln!(text, "status: stopped-by-runtime");
    let _ = writeln!(text, "reason: {reason}");
    let _ = writeln!(text, "last_address: 0x{address:08X}");
    let _ = writeln!(text, "frames: {}", FRAMES.load(Ordering::Relaxed));
    let _ = writeln!(text, "screenshots:");
    let _ = writeln!(text, "  stop.png: 640x480 (blank, bench busy during the stop)");
    let _ = writeln!(text, "log: {log}");
    let _ = std::fs::write(out.join("summary.txt"), text);
    let blank = png(DEFAULT_WIDTH, DEFAULT_HEIGHT, &vec![0u8; (DEFAULT_WIDTH * DEFAULT_HEIGHT * 3) as usize]);
    let _ = std::fs::write(out.join("stop.png"), blank);
}

pub(super) fn short_reason(message: &str) -> String {
    let head = message.split(',').next().unwrap_or(message).trim();
    let mut reason: String = head.chars().take(160).collect();
    if head.chars().count() > 160 {
        reason.push_str("...");
    }
    reason
}

pub(super) fn write_summary(bench: &Bench, status: &str, reason: &str, address: u32, log: &str) {
    let mut top: Vec<(&String, &u64)> = bench.syscalls.iter().collect();
    top.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
    top.truncate(TOP_SYSCALLS);
    let mut text = String::new();
    let _ = writeln!(text, "s3 bench summary");
    let _ = writeln!(text, "status: {status}");
    let _ = writeln!(text, "reason: {reason}");
    let _ = writeln!(text, "last_address: 0x{address:08X}");
    let _ = writeln!(text, "frames: {}", FRAMES.load(Ordering::Relaxed));
    let _ = writeln!(text, "elapsed: {:.2}s", bench.started.elapsed().as_secs_f64());
    let _ = writeln!(text, "syscalls: {} total", bench.total_calls);
    for (name, count) in top {
        let _ = writeln!(text, "  {count} {name}");
    }
    let _ = writeln!(text, "screenshots:");
    for line in &bench.screenshots {
        let _ = writeln!(text, "  {line}");
    }
    let _ = writeln!(text, "log: {log}");
    if crate::win32::trace_enabled() {
        let _ = writeln!(text, "history: {}", crate::history());
        if let Ok(view) = crate::threads::VIEW.lock() {
            let _ = writeln!(text, "threads:\n{view}");
        }
    }
    if let Err(error) = std::fs::write(bench.out_dir.join("summary.txt"), text) {
        eprintln!("s3-bench: cannot write the summary: {error}");
    }
}

/// A PNG of a picture of the game: three bytes per pixel, row after row.
///
/// The PNG holds the colours uncompressed in the stored blocks of zlib:
/// no dependency is needed in the runtime and every reader takes it.
pub(super) fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0);
        let start = y * row;
        if start >= rgb.len() {
            raw.extend(std::iter::repeat(0u8).take(row));
        } else {
            let end = (start + row).min(rgb.len());
            raw.extend_from_slice(&rgb[start..end]);
            raw.extend(std::iter::repeat(0u8).take(row - (end - start)));
        }
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0usize;
    loop {
        let take = (raw.len() - offset).min(65535);
        let last = offset + take >= raw.len();
        zlib.push(u8::from(last));
        zlib.extend_from_slice(&(take as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(take as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + take]);
        offset += take;
        if last {
            break;
        }
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

pub(super) fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

pub(super) fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

pub(super) fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_png_of_a_pixel_is_well_formed() {
        let data = png(2, 1, &[255, 0, 0, 0, 255, 0]);
        assert_eq!(&data[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&data[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes([data[16], data[17], data[18], data[19]]), 2);
        assert_eq!(u32::from_be_bytes([data[20], data[21], data[22], data[23]]), 1);
        let tail = &data[data.len() - 12..];
        assert_eq!(&tail[4..8], b"IEND");
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

}
