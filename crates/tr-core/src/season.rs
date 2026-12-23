//! The seasonal date gates — `Main.checkXMas` / `Main.checkHalloween` /
//! `Main.isHalloweenDateNow` (`Main.cs:13387-13441`) and
//! `Main.CheckForMoonEventsStartingTemporarySeasons` (`Main.cs:11204-11240`).
//!
//! W4-f39 (the user-flagged season/date gap): the port had NO calendar — the
//! `Main.halloween` / `Main.xMas` statics were stood in by the endless micro
//! seeds alone, so the Oct/Dec windows never opened. This module ports the
//! date decisions as PURE functions over a caller-pinned `(month, day)` (the
//! `FixtureClock` precedent, `tools/WldFixtureHarness/Shims/FixtureClock.cs`:
//! the wall clock is injected, never read inside the decision), so a witness
//! can pin any date. Every function here is draw-free — the C# checks read
//! `DateTime.Now` and compare integers, they consume no `Main.rand`.
//!
//! The force flags: `forceXMasForever` / `forceHalloweenForever` are the
//! `endlessChristmas` / `endlessHalloween` micro seeds (`WorldGen.cs:554-561`
//! → `Main.cs:13404`/`:13437`), which the port already carries as
//! `MicroSeedFlags::ENDLESS_CHRISTMAS` / `ENDLESS_HALLOWEEN`. The `*ForToday`
//! pair is the moon-event temporary season (wave >= 15) and it IS persisted in
//! the `.wld` (`WorldFile.SaveWorldFlags` writes both, WorldFile.cs:1403-1404,
//! and reads them back at 2360-2361 → `save.rs:1752-1753` (write) /
//! `save.rs:2559-2560` (read), `flags.rs:233-234` (write) / `flags.rs:785-786`
//! (read)); only the running moon event's wave/points are runtime
//! state (ANALYSIS "The moon-event wave machinery").

/// `Main.isHalloweenDateNow` (`Main.cs:13410-13424`): the Halloween window is
/// Oct 10-31 plus Nov 1. The C# shape:
/// `if (day < 10 || month != 10) { if (day <= 1) return month == 11; return
/// false; } return true;` — i.e. `(month == 10 && day >= 10) || (month == 11
/// && day <= 1)`. Both edges inclusive (Oct 10 and Nov 1 are in).
pub fn is_halloween_date(month: u32, day: u32) -> bool {
    if day < 10 || month != 10 {
        if day <= 1 {
            return month == 11;
        }
        return false;
    }
    true
}

/// `Main.checkXMas`'s date term (`Main.cs:13389-13399`): `day >= 15 && month
/// == 12` — Dec 15-31, the day edge inclusive.
pub fn is_xmas_date(month: u32, day: u32) -> bool {
    day >= 15 && month == 12
}

/// `Main.checkXMas` (`Main.cs:13387-13408`): the date window OR either force
/// flag. `force_today` is the frost-moon temporary season, `force_forever`
/// the endlessChristmas micro seed. Draw-free.
pub fn check_xmas(month: u32, day: u32, force_today: bool, force_forever: bool) -> bool {
    is_xmas_date(month, day) || force_today || force_forever
}

/// `Main.checkHalloween` (`Main.cs:13426-13441`): the date window OR either
/// force flag. Draw-free.
pub fn check_halloween(month: u32, day: u32, force_today: bool, force_forever: bool) -> bool {
    is_halloween_date(month, day) || force_today || force_forever
}

/// `Main.CheckForMoonEventsStartingTemporarySeasons` (`Main.cs:11204-11240`,
/// the `netMode != 1` arm): re-derive the `*ForToday` pair from the running
/// moon event's wave. The C# clears both first, then raises one per event at
/// `waveNumber >= 15`, then the `*Forever` seed suppresses its own today-flag
/// (the forever flag already keeps the season on, so the broadcast would be
/// redundant). Returns `(force_halloween_for_today, force_xmas_for_today)`.
/// The caller snapshots the moon state BEFORE `stopMoonEvent` clears it (the
/// C# runs this check ahead of `stopMoonEvent`, `Main.cs:67230` vs `:67233`).
/// The whole C# body sits behind `if (netMode != 1)` (`Main.cs:11206`): a CLIENT
/// must not run this (it keeps the server-synced `*ForToday` pair), so the
/// caller gates the call; the function itself is mode-free.
/// Draw-free; the change-broadcast is the caller's (UI).
pub fn moon_event_temporary_seasons(
    pumpkin_moon: bool,
    snow_moon: bool,
    wave_number: i32,
    force_halloween_forever: bool,
    force_xmas_forever: bool,
) -> (bool, bool) {
    let mut halloween = false;
    let mut xmas = false;
    if pumpkin_moon && wave_number >= 15 {
        halloween = true;
    }
    if snow_moon && wave_number >= 15 {
        xmas = true;
    }
    if force_halloween_forever {
        halloween = false;
    }
    if force_xmas_forever {
        xmas = false;
    }
    (halloween, xmas)
}

/// Days since 1970-01-01 -> `(year, month, day)` (Howard Hinnant's
/// `civil_from_days`, the same conversion `ui/world_select.rs` uses for the
/// created-date row). Kept here so the runtime date read is self-contained.
pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + (m <= 2) as i64, m as u32, d as u32)
}

/// The runtime wall-clock date — the C# `DateTime.Now` reads (`Main.cs:13389`,
/// `:13412`), which are LOCAL time. On Windows this asks the OS for the local
/// calendar date (`GetLocalTime`); on unix it asks POSIX `localtime_r`
/// (`Main.cs:13389-13391` is a local `DateTime.Now` on every platform), so the
/// day the gates compare is the same local day the C# compares. Only a target
/// with neither seam (or an OS that leaves the fields zeroed) falls back to the
/// UTC stand-in (ANALYSIS "World metadata stand-ins"). This is the ONLY wall-clock read;
/// every decision above takes the pinned `(month, day)` so tests never touch
/// it. Returns `(month, day)`; an unreadable clock falls back to the Unix
/// epoch (1970-01-01, no season).
pub fn now_month_day() -> (u32, u32) {
    let (_, month, day) = now_year_month_day();
    (month, day)
}

/// The runtime wall-clock **date** with its year — the same LOCAL `DateTime.Now`
/// seam as [`now_month_day`], for the callers that need the full civil date
/// (the hardcore tombstone engraves `"MMMM d, yyy"`, `Player.DropTombstone`
/// `Player.cs:39128-39132`). Windows asks `GetLocalTime`, unix `localtime_r`;
/// every other target falls back to UTC per [`now_month_day`].
/// Returns `(year, month, day)`.
pub fn now_year_month_day() -> (i64, u32, u32) {
    #[cfg(any(windows, unix))]
    {
        if let Some(year_month_day) = local_year_month_day() {
            return year_month_day;
        }
    }
    utc_year_month_day()
}

/// The UTC calendar date from `SystemTime` (Hinnant `civil_from_days`): the
/// portable fallback for [`now_year_month_day`] and the conversion the tests pin.
fn utc_year_month_day() -> (i64, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_from_days(secs / 86_400)
}

/// The LOCAL calendar date via Win32 `GetLocalTime` — the `DateTime.Now` the C#
/// season and tombstone reads use (`Main.cs:13389`, `:13412`; `Player.cs:39128`).
/// `None` only if the OS left the month zeroed, which the call's contract rules
/// out (it has no failure path); the caller then falls back to UTC.
#[cfg(windows)]
fn local_year_month_day() -> Option<(i64, u32, u32)> {
    /// `SYSTEMTIME` (`minwinbase.h`): eight consecutive `WORD`s — year, month,
    /// day-of-week, day, hour, minute, second, millisecond.
    type SystemTime = [u16; 8];

    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// `void GetLocalTime(LPSYSTEMTIME lpSystemTime);` — `system` ABI.
        unsafe fn GetLocalTime(lp_system_time: *mut SystemTime);
    }

    let mut st: SystemTime = [0; 8];
    // SAFETY: `st` is a live, mutable buffer of eight `u16`s — the exact
    // `SYSTEMTIME` layout `GetLocalTime` writes — and the call keeps no
    // pointer, so the borrow ends when it returns.
    unsafe { GetLocalTime(&mut st) };
    if st[1] == 0 {
        return None;
    }
    Some((i64::from(st[0]), u32::from(st[1]), u32::from(st[3])))
}

/// The LOCAL calendar date via POSIX `localtime_r` — the `DateTime.Now` the C#
/// season and tombstone reads use (`Main.cs:13389`, `:13412`; `Player.cs:39128`).
/// The non-Windows twin of [`local_year_month_day`]: C# is local-time on every
/// platform, so a UTC fallback would shift the day-bounded season edges by up
/// to one calendar day on a host with a non-zero UTC offset.
#[cfg(unix)]
fn local_year_month_day() -> Option<(i64, u32, u32)> {
    /// POSIX `struct tm` (`<time.h>`): nine `int` fields then the platform
    /// tail `long tm_gmtoff; const char *tm_zone;` (glibc, musl, macOS, the
    /// BSDs). `#[repr(C)]` gives the ABI padding after the ints and the
    /// pointer/long alignment (8 on 64-bit, 4 on 32-bit) that `localtime_r`
    /// expects, so the call never gets a misaligned `struct tm *`.
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: std::ffi::c_long,
        tm_zone: *const std::ffi::c_char,
    }

    // Witness: the 64-bit POSIX `struct tm` layout (nine ints, 4 bytes of
    // padding, long, pointer).
    #[cfg(target_pointer_width = "64")]
    const _: () = {
        assert!(std::mem::size_of::<Tm>() == 56);
        assert!(std::mem::align_of::<Tm>() == 8);
    };

    /// `time_t` width follows the target pointer width on every POSIX ABI.
    #[cfg(target_pointer_width = "64")]
    type TimeT = i64;
    #[cfg(not(target_pointer_width = "64"))]
    type TimeT = i32;

    unsafe extern "C" {
        /// `struct tm *localtime_r(const time_t *timep, struct tm *result);`
        unsafe fn localtime_r(timep: *const TimeT, result: *mut Tm) -> *mut Tm;
    }

    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let secs = secs as TimeT;
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    // SAFETY: `secs` is a live `time_t` and `tm` a live `struct tm` with the
    // ABI layout/alignment; `localtime_r` keeps no pointer past the call.
    let ret = unsafe { localtime_r(&secs, &mut tm) };
    if ret.is_null() || (tm.tm_mon == 0 && tm.tm_mday == 0) {
        // `localtime_r` reports failure with NULL; a zeroed month/day means the
        // OS produced nothing usable (the Windows arm's `st[1] == 0` test).
        return None;
    }
    Some((i64::from(tm.tm_year) + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_halloween_window_edges_are_inclusive() {
        // Oct 10-31 + Nov 1 (`Main.cs:13410-13424`). Oct 9 / Nov 2 are out.
        assert!(!is_halloween_date(10, 9));
        assert!(is_halloween_date(10, 10));
        assert!(is_halloween_date(10, 31));
        assert!(is_halloween_date(11, 1));
        assert!(!is_halloween_date(11, 2));
        // Other months never open, whatever the day.
        assert!(!is_halloween_date(9, 15));
        assert!(!is_halloween_date(12, 1));
        assert!(!is_halloween_date(1, 1));
    }

    #[test]
    fn the_xmas_window_is_dec_15_to_31() {
        // `day >= 15 && month == 12` (`Main.cs:13392`).
        assert!(!is_xmas_date(12, 14));
        assert!(is_xmas_date(12, 15));
        assert!(is_xmas_date(12, 31));
        assert!(!is_xmas_date(1, 1));
        assert!(!is_xmas_date(11, 20));
    }

    #[test]
    fn the_force_flags_override_the_date() {
        // A mid-summer date opens under either force flag.
        assert!(check_halloween(7, 4, true, false));
        assert!(check_halloween(7, 4, false, true));
        assert!(!check_halloween(7, 4, false, false));
        assert!(check_xmas(7, 4, true, false));
        assert!(check_xmas(7, 4, false, true));
        assert!(!check_xmas(7, 4, false, false));
        // The date alone opens without any force.
        assert!(check_halloween(10, 20, false, false));
        assert!(check_xmas(12, 20, false, false));
    }

    #[test]
    fn the_moon_temporary_season_needs_wave_15() {
        // `waveNumber >= 15` (`Main.cs:11214`/`:11218`).
        assert_eq!(moon_event_temporary_seasons(true, false, 14, false, false), (false, false));
        assert_eq!(moon_event_temporary_seasons(true, false, 15, false, false), (true, false));
        assert_eq!(moon_event_temporary_seasons(false, true, 20, false, false), (false, true));
        // No event up: nothing, whatever the wave.
        assert_eq!(moon_event_temporary_seasons(false, false, 20, false, false), (false, false));
        // The forever seed suppresses its own today-flag (`:11222-11229`).
        assert_eq!(moon_event_temporary_seasons(true, false, 15, true, false), (false, false));
        assert_eq!(moon_event_temporary_seasons(false, true, 15, false, true), (false, false));
    }

    #[test]
    fn the_civil_conversion_pins_known_dates() {
        // 2026-10-31 and 2026-12-15 (the window edges) round-trip.
        let days = |y: i64, m: u32, d: u32| -> i64 {
            // days_from_civil (Hinnant inverse) for the fixture pins.
            let y = if m <= 2 { y - 1 } else { y };
            let era = if y >= 0 { y } else { y - 399 } / 400;
            let yoe = y - era * 400;
            let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
            let doy = (153 * mp + 2) / 5 + d as i64 - 1;
            let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
            era * 146_097 + doe - 719_468
        };
        assert_eq!(civil_from_days(days(2026, 10, 31)), (2026, 10, 31));
        assert_eq!(civil_from_days(days(2026, 12, 15)), (2026, 12, 15));
        assert_eq!(civil_from_days(days(2026, 11, 1)), (2026, 11, 1));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }
}
