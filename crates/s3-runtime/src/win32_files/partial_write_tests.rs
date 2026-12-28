use super::{finish_write, write_counted, write_file};
use crate::Cpu;

struct PartialFailWriter {
    remaining: usize,
}

impl std::io::Write for PartialFailWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.remaining == 0 {
            return Err(std::io::ErrorKind::Other.into());
        }
        let count = self.remaining.min(bytes.len());
        self.remaining -= count;
        Ok(count)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn write_file_reports_partial_count_when_the_write_fails() {
    let mut writer = PartialFailWriter { remaining: 3 };
    let (written, result) = write_counted(&mut writer, b"abcdefgh");
    let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
    let count_pointer = cpu.mem.alloc(4);
    assert_eq!(finish_write(&mut cpu, count_pointer, Some((written, result))), 0);
    assert_eq!(cpu.last_error, 29);
    assert_eq!(cpu.mem.read_u32(count_pointer), 3);
}

#[test]
fn invalid_write_handle_reports_zero_without_reading_guest_buffer() {
    let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
    let count_pointer = cpu.mem.alloc(4);
    let result = write_file(&mut cpu, &[u32::MAX, u32::MAX, 4, count_pointer]);
    assert_eq!(result, 0);
    assert_eq!(cpu.last_error, 6);
    assert_eq!(cpu.mem.read_u32(count_pointer), 0);
}
