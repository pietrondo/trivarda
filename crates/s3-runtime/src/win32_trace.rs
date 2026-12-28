//! The trace of the runtime, that says what the game does.

use super::*;


/// Whether `RECOMP_TRACE` was set in the process environment.
#[inline]
pub(crate) fn trace_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("RECOMP_TRACE").is_some())
}

/// Cached `RECOMP_TRACE_ONLY` words (lowercased), or `None` to trace everything.
pub(super) fn trace_only() -> Option<&'static [String]> {
    static ONLY: std::sync::OnceLock<Option<Vec<String>>> = std::sync::OnceLock::new();
    ONLY.get_or_init(|| {
        std::env::var("RECOMP_TRACE_ONLY").ok().map(|only| {
            only.split(',')
                .filter(|word| !word.is_empty())
                .map(|word| word.to_ascii_lowercase())
                .collect()
        })
    })
    .as_deref()
}

/// Says if a call of Windows goes in the trace of the imports.
///
/// RECOMP_TRACE turns the trace on. RECOMP_TRACE_ONLY keeps the calls
/// whose name holds one of its words, separated by commas: the trace of
/// a whole run is long enough to change the run.
pub(crate) fn trace_wanted(dll: &str, name: &str) -> bool {
    if !trace_enabled() {
        return false;
    }
    let Some(words) = trace_only() else {
        return true;
    };
    let full = format!("{dll}!{name}").to_ascii_lowercase();
    words.iter().any(|word| full.contains(word.as_str()))
}

/// Says which file the game asks for.
pub(super) fn trace_file(what: &str, name: &str) {
    if trace_enabled() {
        eprintln!("file {what} {name}");
    }
}

/// Says which key or value the game asks for.
pub(super) fn trace_registry(what: &str, name: &str) {
    if trace_enabled() {
        eprintln!("registry {what} {name}");
    }
}

/// The name of a key or of a value, as the game writes it.
pub(super) fn registry_name(cpu: &Cpu, pointer: u32) -> String {
    if pointer == 0 {
        return String::new();
    }
    cpu.mem.read_cstr(pointer, 260)
}

/// The folder the guest runs in.
///
/// The game reasons with the signs of Windows, so the folder of the
/// guest is written with them.
pub(super) fn current_directory(_cpu: &mut Cpu) -> String {
    let path = std::env::current_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "C:\\".to_string());
    if cfg!(unix) {
        path.replace('/', "\\")
    } else {
        path
    }
}

/// The time of the game, in milliseconds.
///
/// The game counts the minutes of its clock from the time the multimedia
/// timer gives it: the clock of the game goes faster when the player asks
/// for a faster game, because the minutes of the game come sooner.
pub(crate) fn game_time() -> u32 {
    game_time_at(tick_count(), crate::game_speed())
}

/// The time of the game, when the time of the machine is `now` and the
/// player asks for a game `speed` times faster.
pub(crate) fn game_time_at(now: u32, speed: u32) -> u32 {
    now.wrapping_mul(speed)
}

pub(crate) fn tick_count() -> u32 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    (millis & 0xffff_ffff) as u32
}


pub(super) fn write_system_time(cpu: &mut Cpu, pointer: u32) {
    if pointer == 0 {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as u64;
    let days = secs / 86_400;
    let (year, month, day) = civil_from_days(days as i64);
    let second_of_day = (secs % 86_400) as u32;
    cpu.mem.write_u16(pointer, year as u16);
    cpu.mem.write_u16(pointer + 2, month as u16);
    cpu.mem.write_u16(pointer + 4, day as u16);
    cpu.mem.write_u16(pointer + 6, (second_of_day / 3600) as u16);
    cpu.mem.write_u16(pointer + 8, ((second_of_day % 3600) / 60) as u16);
    cpu.mem.write_u16(pointer + 10, (second_of_day % 60) as u16);
    cpu.mem.write_u16(pointer + 12, 0);
    cpu.mem.write_u16(pointer + 14, 0);
}

/// Days since the Unix epoch to a civil date.
pub(super) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_are_right() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
    }

    #[test]
    fn the_time_of_the_game_goes_as_fast_as_the_player_asks() {
        // One time is the time of the game of 1999.
        assert_eq!(game_time_at(1_000, 1), 1_000);
        assert_eq!(game_time_at(1_000, 5), 5_000);
        // The minutes of the game come sooner: the difference of two
        // times grows with the speed.
        assert_eq!(game_time_at(2_000, 5) - game_time_at(1_000, 5), 5_000);
    }

}
