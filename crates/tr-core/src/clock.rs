//! The save files' wall-clock seam — .NET `DateTime` ticks / `ToBinary`
//! (`WorldFile.cs:1267-1268`, `Player.cs:55632`, `LoadPlayer:55822`).
//!
//! .NET ticks are 100 ns units since 0001-01-01T00:00:00; the Unix epoch sits
//! at tick 621355968000000000. `DateTime.ToBinary` (the form both file formats
//! store) packs the ticks with a 2-bit kind in bits 62-63: `Utc` = `01`
//! (bit 62 set), `Local` = `10` (bit 63 set, ticks offset-adjusted),
//! `Unspecified` = `00`. `CreationTime`'s C# source is `DateTime.Now`
//! (`WorldFile.CreateMetadata:604`, Local kind): .NET stores `Ticks - offset`
//! (the UTC ticks) under bit 63, so the port writes the same UTC ticks with
//! the Local kind bit (`local_now_binary`). `LastPlayed` (`:1268`) and the
//! mtime fallbacks stay Utc-kind (`utc_now_binary`). Reads follow
//! `DateTime.FromBinary`: the kind bits are masked off, and a Local-kind
//! stamp stores UTC ticks, so the host's local UTC offset at that instant is
//! added back (`local_offset_ticks`) — Utc/Unspecified keep their ticks as-is.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Ticks between 0001-01-01 and 1970-01-01 (`DateTime.UnixEpoch.Ticks`).
pub const TICKS_AT_UNIX_EPOCH: i64 = 621_355_968_000_000_000;
/// `DateTimeKind.Utc`'s `ToBinary` flag (bit 62).
const KIND_UTC: i64 = 0x4000_0000_0000_0000;
/// `DateTimeKind.Local`'s `ToBinary` flag (bit 63).
const KIND_LOCAL: i64 = 0x8000_0000_0000_0000u64 as i64;
/// The two kind bits `ToBinary` may set (bits 62-63).
const KIND_MASK: i64 = 0xC000_0000_0000_0000u64 as i64;

/// Unix seconds + sub-second nanos -> .NET ticks.
pub fn unix_to_ticks(secs: u64, subsec_nanos: u32) -> i64 {
    TICKS_AT_UNIX_EPOCH + (secs as i64) * 10_000_000 + (subsec_nanos as i64) / 100
}

/// `DateTime.ToBinary` for a Utc-kind value: ticks with bit 62 set.
pub fn to_binary_utc(ticks: i64) -> i64 {
    ticks | KIND_UTC
}

/// `DateTime.ToBinary` for a Local-kind value: the UTC ticks with bit 63 set
/// (C# `DateTime.Now.ToBinary()` stores `Ticks - utcOffset`, the UTC ticks).
pub fn to_binary_local(ticks: i64) -> i64 {
    ticks | KIND_LOCAL
}

/// `DateTime.FromBinary`'s tick extraction: the kind bits are masked off and
/// a Local-kind stamp (bit 63) gets the host's local UTC offset at its stored
/// UTC instant added back (the `.NET` Local arm); Utc/Unspecified return the
/// stored ticks unchanged.
pub fn from_binary_ticks(binary: i64) -> i64 {
    let ticks = binary & !KIND_MASK;
    if binary & KIND_LOCAL != 0 {
        ticks + local_offset_ticks(ticks)
    } else {
        ticks
    }
}

/// `DateTime.UtcNow.ToBinary()` right now (`WorldFile.cs:1268`,
/// `Player.cs:55632`). A pre-1970 clock stays a valid sub-epoch stamp
/// ([`system_time_to_ticks`] — ticks count from 0001-01-01).
pub fn utc_now_binary() -> i64 {
    to_binary_utc(system_time_to_ticks(SystemTime::now()))
}

/// `DateTime.Now.ToBinary()` right now (`WorldFile.cs:604`,
/// `WorldFile.CreateMetadata`) — the Local-kind twin of [`utc_now_binary`]
/// (same sub-epoch handling via [`system_time_to_ticks`]).
pub fn local_now_binary() -> i64 {
    to_binary_local(system_time_to_ticks(SystemTime::now()))
}

/// One `SystemTime` stamp as .NET ticks without the Unix-epoch floor: a
/// pre-1970 stamp subtracts its distance before the epoch from
/// [`TICKS_AT_UNIX_EPOCH`] instead of flooring to the epoch (C#
/// `File.GetLastWriteTimeUtc`/`GetCreationTime` return a valid `DateTime` for
/// every representable stamp; ticks count from 0001-01-01).
fn system_time_to_ticks(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(since) => unix_to_ticks(since.as_secs(), since.subsec_nanos()),
        Err(before_epoch) => {
            let before = before_epoch.duration();
            TICKS_AT_UNIX_EPOCH
                - (before.as_secs() as i64) * 10_000_000
                - (before.subsec_nanos() as i64) / 100
        }
    }
}

/// `File.GetLastWriteTimeUtc(path).ToBinary()` — the load-side fallbacks
/// (`WorldFile.cs:321`, `Player.cs:55822`). `GetLastWriteTimeUtc` returns a
/// Utc-kind DateTime, so the stamp carries bit 62. A pre-1970 mtime stays a
/// valid stamp below [`TICKS_AT_UNIX_EPOCH`] ([`system_time_to_ticks`]).
/// `None` only when the file's mtime cannot be read.
pub fn file_mtime_binary(path: &Path) -> Option<i64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(to_binary_utc(system_time_to_ticks(modified)))
}

/// `File.GetCreationTime(path).ToBinary()` — the pre-141 `.wld` fallback
/// (`WorldFile.cs:733`). `GetCreationTime` returns a Local-kind DateTime, so
/// the stamp carries bit 63 like [`local_now_binary`].
/// A pre-1970 creation stamp (Windows FILETIME starts 1601-01-01) stays a
/// valid stamp below [`TICKS_AT_UNIX_EPOCH`] ([`system_time_to_ticks`]).
/// `None` only when the platform/filesystem does not expose a creation time.
pub fn file_created_binary(path: &Path) -> Option<i64> {
    let created = std::fs::metadata(path).ok()?.created().ok()?;
    Some(to_binary_local(system_time_to_ticks(created)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-c43 witness: the tick conversion reproduces the fixture harness's
    /// pinned clock — `FixtureClock.UtcNow` = 2026-11-18T00:00:00Z, whose
    /// `ToBinary` is `0x48DF_4506_E391_C000` (the `golden.plr` timestamp,
    /// `player_file.rs`'s byte-parity test).
    #[test]
    fn w4_c43_the_fixture_clock_pins_the_conversion() {
        // 2026-11-18T00:00:00Z = Unix 1_794_960_000.
        let ticks = unix_to_ticks(1_794_960_000, 0);
        assert_eq!(ticks, 639_305_568_000_000_000);
        assert_eq!(to_binary_utc(ticks), 0x48DF_4506_E391_C000u64 as i64);
        assert_eq!(from_binary_ticks(0x48DF_4506_E391_C000u64 as i64), ticks);
    }

    #[test]
    fn w4_c43_the_epoch_and_sub_second_arms() {
        assert_eq!(unix_to_ticks(0, 0), TICKS_AT_UNIX_EPOCH);
        // 999_999_999 ns = 9_999_999 ticks (the sub-100ns remainder drops).
        assert_eq!(unix_to_ticks(0, 999_999_999), TICKS_AT_UNIX_EPOCH + 9_999_999);
        // The kind bits round-trip off, both Utc and a foreign Local stamp.
        let local = TICKS_AT_UNIX_EPOCH | (0x8000_0000_0000_0000u64 as i64);
        assert_eq!(from_binary_ticks(local), TICKS_AT_UNIX_EPOCH);
    }

    #[test]
    fn w4_c43_utc_now_carries_the_kind_bit_and_advances() {
        let a = utc_now_binary();
        assert_ne!(a & KIND_UTC, 0, "the Utc kind bit is set");
        assert!(from_binary_ticks(a) > TICKS_AT_UNIX_EPOCH);
    }

    #[test]
    fn w4_c43_local_now_carries_the_local_kind_bit() {
        let a = local_now_binary();
        assert_ne!(a & KIND_LOCAL, 0, "the Local kind bit is set (bit 63)");
        assert_eq!(a & KIND_UTC, 0, "the Utc kind bit stays clear");
        assert!(from_binary_ticks(a) > TICKS_AT_UNIX_EPOCH);
        assert_eq!(
            to_binary_local(TICKS_AT_UNIX_EPOCH),
            TICKS_AT_UNIX_EPOCH | KIND_LOCAL
        );
    }

    /// c2970 — `WorldFile.cs:321` `File.GetLastWriteTimeUtc` and `:733`
    /// `File.GetCreationTime` yield a valid `DateTime` for pre-1970 stamps, so
    /// the file seams must not floor to `None` (and the callers must not fall
    /// back to the epoch / `utc_now_binary` / 0).
    #[test]
    fn c2970_pre_epoch_stamps_convert_to_valid_ticks() {
        use std::time::Duration;
        assert_eq!(system_time_to_ticks(UNIX_EPOCH), TICKS_AT_UNIX_EPOCH);
        assert_eq!(
            system_time_to_ticks(UNIX_EPOCH + Duration::from_secs(1)),
            TICKS_AT_UNIX_EPOCH + 10_000_000
        );
        // 1969-12-31T23:59:59Z: one second before the epoch subtracts.
        let before = UNIX_EPOCH - Duration::from_secs(1);
        assert_eq!(
            system_time_to_ticks(before),
            TICKS_AT_UNIX_EPOCH - 10_000_000
        );
        // A pre-epoch sub-second remainder truncates to whole 100 ns ticks.
        let near = UNIX_EPOCH - Duration::from_nanos(999_999_900);
        assert_eq!(
            system_time_to_ticks(near),
            TICKS_AT_UNIX_EPOCH - 9_999_999
        );
        // The ToBinary round-trip keeps only the Utc kind bit set.
        let binary = to_binary_utc(system_time_to_ticks(before));
        assert_eq!(binary & KIND_UTC, KIND_UTC);
        assert_eq!(
            from_binary_ticks(binary),
            TICKS_AT_UNIX_EPOCH - 10_000_000
        );
    }
}
