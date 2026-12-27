//! Shared little-endian binary cursor for the save-file formats.
//!
//! One cursor serves the three hand-rolled readers that used to live in
//! `save.rs` (`TRWLD`), `wld.rs` (`.wld`) and `map/file.rs` (`.map` prefix and
//! body). Every read primitive returns `Option` and leaves the cursor untouched
//! on a short read; each parser converts `None` into its own error type in one
//! place, so the original per-format error behaviour is preserved (`anyhow`
//! bail for `.wld`/`.trwld`, `Ok(None)` rejection for the `.map` prefix,
//! `io::Error` for the `.map` body).
//!
//! The `.trwld` **header prefix** reader ([`read_trwld_header`]) also lives
//! here: it is the header half of the `save.rs` parse, shared by the save
//! listing (`ui/save_list.rs`) and anyone that needs the world's name/size
//! without loading the tile body.

/// A little-endian cursor over a borrowed byte slice.
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Starts a cursor at offset 0.
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Offset of the next byte. A failed read leaves it unchanged, so callers
    /// can name the position a short read stopped at.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Bytes left after the cursor — the `.trwld` optional-tail gate.
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// Borrows the next `n` bytes.
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let bytes = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(bytes)
    }

    /// Jumps to `pos`; `None` past the end of the buffer.
    pub fn seek(&mut self, pos: usize) -> Option<()> {
        if pos > self.data.len() {
            return None;
        }
        self.pos = pos;
        Some(())
    }

    /// Drops the next `n` bytes.
    pub fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(|_| ())
    }

    pub fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    pub fn i16(&mut self) -> Option<i16> {
        Some(i16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    pub fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub fn f64(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    /// A `bool` stored as one byte (non-zero is true, `BinaryWriter` style).
    pub fn boolean(&mut self) -> Option<bool> {
        Some(self.u8()? != 0)
    }

    /// The `.wld` `BitsByte`: one byte holding up to eight flags
    /// (`Terraria.BitsByte`, `BitsByte.cs:7`), bit 0 first.
    pub fn bits_byte(&mut self) -> Option<BitsByte> {
        self.u8().map(BitsByte)
    }

    /// .NET `BinaryReader.ReadString`: 7-bit length prefix + UTF-8 payload,
    /// decoded lossily (the `.wld` reader's behaviour).
    pub fn cs_string_lossy(&mut self) -> Option<String> {
        Some(String::from_utf8_lossy(self.cs_string_bytes()?).into_owned())
    }

    /// [`Reader::cs_string_lossy`], but `None` on invalid UTF-8. The `.map`
    /// reader now uses the lossy form (`.NET BinaryReader.ReadString`'s
    /// replacement fallback, `a15-binio01-4`); this strict variant remains for
    /// tests and any caller that must reject a foreign name outright.
    pub fn cs_string(&mut self) -> Option<String> {
        String::from_utf8(self.cs_string_bytes()?.to_vec()).ok()
    }

    /// A 7-bit-encoded length prefix followed by that many payload bytes.
    ///
    /// The length accumulates in a 32-bit word with wrapping semantics, like
    /// .NET `BinaryReader.Read7BitEncodedInt` (`int count; count |= (b & 0x7F)
    /// << shift`): a five-byte terminator whose low nibble is 0 (e.g. `0x10`)
    /// shifts its high bits past bit 31, so `[0x80, 0x80, 0x80, 0x80, 0x10]` is
    /// length 0 (C# `ReadString` returns `""`) rather than 2^32. A negative
    /// `int` result is rejected like `ReadString`'s `if (stringLength < 0)
    /// throw new IOException(...)`, and a sixth continuation byte is rejected
    /// like `Read7BitEncodedInt`'s `shift == 35` `FormatException`.
    fn cs_string_bytes(&mut self) -> Option<&'a [u8]> {
        let mut len = 0u32;
        let mut shift = 0u32;
        loop {
            let b = self.u8()?;
            len |= ((b & 0x7f) as u32) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 28 {
                return None;
            }
        }
        // `ReadString` throws IOException on a negative length (`int` sign).
        if (len as i32) < 0 {
            return None;
        }
        self.take(len as usize)
    }
}

/// The `.trwld` container magic (`save.rs:16` writes it) — the port's own
/// format, not a decompiled constant.
pub const TRWLD_MAGIC: &[u8; 8] = b"TRWLD01\0";

/// The header plausibility ceiling — `save::parse`'s own private
/// `MAX_TILES_X`/`MAX_TILES_Y` (`save.rs:1505-1506`, applied at `:1526-1528`)
/// mirrored here: a `.trwld` the loader would bail on must not list as valid.
/// Keep in sync with `save.rs`.
const MAX_TILES_X: i32 = 8400;
const MAX_TILES_Y: i32 = 2400;

/// The `.trwld` header prefix — the part of the save header every consumer
/// needs before the tile body (magic, version, seed, name, size).
///
/// The port's own container format (`tr_core::save`), not a decompiled layout:
/// `save.rs:740-747` writes it and `save.rs:1508-1528` reads it, `Main.cs` has
/// no counterpart — the listing stands in for `WorldFileData`
/// (`WorldFileData.cs:87`'s `IsValid` is `LoadStatus == Ok`, the port's `valid`
/// below).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TrwldHeader {
    /// The on-disk format version word (magic + 4); `0` when the prefix failed
    /// before or at the version read or is the `Default` invalid header. The
    /// listing branches on `version >= 23` for the v23 dates exactly like the
    /// C# `num >= 284` / `num >= 141` gates (`WorldFile.cs:303-322`); the port's
    /// v23 header version is 23 (`save.rs:182`'s `VERSION` is past it).
    pub version: u32,
    /// The world name; `None` when the prefix is truncated before it.
    pub name: Option<String>,
    /// The world width; 1 when the prefix is truncated (`FromInvalidWorld`'s
    /// 1x1 world, `WorldFileData.cs:360`).
    pub width: i32,
    /// `WorldFileData.GameMode` (`Main.GameMode`) from the v19 header
    /// (`save.rs`'s writer / `WorldFile.cs:1257`); a pre-v19 `.trwld` has no
    /// field and reports 0/Classic (the pre-K5-1 hard-code).
    pub game_mode: u8,
    /// v22: the classic seed bitmask (`World.seeds`, the C#
    /// `WorldFileData` nine booleans — K5-9/K5-10); a pre-v22 header reports 0.
    pub seeds: u16,
    /// v22: `WorldFileData.IsHardMode` (`AWorldListItem.cs:190`); pre-v22 false.
    pub hard_mode: bool,
    /// v22: `WorldFileData.HasCorruption` is `!crimson` (`:194-197`); pre-v22
    /// false (crimson), matching the old fixed `IconCrimson`.
    pub crimson: bool,
    /// v22: `WorldFileData.DefeatedMoonlord` (`UIWorldListItem.cs:72`); pre-v22
    /// false.
    pub defeated_moon_lord: bool,
    /// v23: `WorldFileData.CreationTime` as `DateTime.ToBinary` ticks (the
    /// `WorldFile.cs:1267` value), duplicated into the fixed prefix so the
    /// listing can render the "Created:" panel without reading the tile body.
    /// `0` when the header predates v23 (the loader's `File.GetCreationTime`
    /// fallback, `WorldFile.cs:309`).
    pub creation_time: i64,
    /// v23: `WorldFileData.LastPlayed` as `DateTime.ToBinary` ticks (the
    /// `WorldFile.cs:1268` / `:317` value). `0` pre-v23 (the loader's
    /// `File.GetLastWriteTimeUtc` fallback, `:319-321`).
    pub last_played: i64,
    /// The prefix parses and passes the plausibility guard.
    pub valid: bool,
}

/// Reads the `.trwld` header prefix over `data`, applying the same guards
/// `tr_core::save::parse` applies (`save.rs:1508-1528`): the 8-byte magic, a
/// version of 0 or beyond `version_ceiling` refused (vanilla refuses later
/// versions the same way, `WorldFile.cs:198-200`, `StatusID.LaterVersion`),
/// the UTF-8 name check, and the width/height plausibility band. The tile body
/// is never read.
pub fn read_trwld_header(data: &[u8], version_ceiling: u32) -> TrwldHeader {
    let mut r = Reader::new(data);
    // magic (`save.rs:128-130`)
    if r.take(8) != Some(TRWLD_MAGIC.as_slice()) {
        return TrwldHeader { name: None, width: 1, game_mode: 0, valid: false, ..Default::default() };
    }
    let Some(version) = r.u32() else {
        return TrwldHeader { name: None, width: 1, game_mode: 0, valid: false, ..Default::default() };
    };
    if version == 0 || version > version_ceiling {
        return TrwldHeader { name: None, width: 1, game_mode: 0, valid: false, ..Default::default() };
    }
    // seed (`save.rs:135`) — not needed past here.
    if r.take(8).is_none() {
        return TrwldHeader { name: None, width: 1, game_mode: 0, valid: false, ..Default::default() };
    }
    let Some(name_len) = r.u32() else {
        return TrwldHeader { name: None, width: 1, game_mode: 0, valid: false, ..Default::default() };
    };
    let name = match r.take(name_len as usize) {
        // `save::parse` rejects a non-UTF-8 name (`world name is not UTF-8`),
        // so the listing rejects it too: a listed-valid `.trwld` must be one
        // the loader accepts. (C# `BinaryReader.ReadString`, `WorldFile.cs:216`,
        // would decode with U+FFFD replacement instead of throwing.)
        Some(bytes) => match std::str::from_utf8(bytes) {
            Ok(name) => Some(name.to_owned()),
            Err(_) => return TrwldHeader { name: None, width: 1, game_mode: 0, valid: false, ..Default::default() },
        },
        // An over-long name is fatal, like `save.rs:1518-1519`'s `r.take(name_len)?`
        // (and the C# `ReadString`, `WorldFile.cs:1981`): a failed take leaves the
        // cursor unmoved, so parsing on would read the size out of the name bytes
        // and could still answer `valid`.
        None => return TrwldHeader { name: None, width: 1, game_mode: 0, valid: false, ..Default::default() },
    };
    let Some(width) = r.i32() else {
        return TrwldHeader { name, width: 1, game_mode: 0, valid: false, ..Default::default() };
    };
    let Some(height) = r.i32() else {
        return TrwldHeader { name, width: 1, game_mode: 0, valid: false, ..Default::default() };
    };
    // The plausibility guard `save.rs:1522-1528` — a world the port cannot load
    // stays listed but not valid.
    if width <= 0 || height <= 0 || width > MAX_TILES_X || height > MAX_TILES_Y {
        return TrwldHeader { name, width: 1, game_mode: 0, valid: false, ..Default::default() };
    }
    // v19: `Main.GameMode` (`WorldFile.cs:1257`/`:2011`); a pre-v19 header
    // stops at the size block and reports Classic.
    let game_mode = if version >= 19 {
        match r.u32() {
            Some(v) => v.min(u8::MAX as u32) as u8,
            None => return TrwldHeader { name, width: 1, game_mode: 0, valid: false, ..Default::default() },
        }
    } else {
        0
    };
    // v22: the fixed-header listing flags (K5-9/K5-10). A pre-v22 header keeps
    // the all-false defaults (the old fixed `IconCrimson`/Classic card look).
    let mut seeds = 0u16;
    let mut hard_mode = false;
    let mut crimson = false;
    let mut defeated_moon_lord = false;
    if version >= 22 {
        match (r.u16(), r.u8(), r.u8(), r.u8()) {
            (Some(s), Some(h), Some(c), Some(m)) => {
                seeds = s;
                hard_mode = h != 0;
                crimson = c != 0;
                defeated_moon_lord = m != 0;
            }
            // A truncated v22 flag block fails the header (the listing falls
            // back to `FromInvalidWorld`'s defaults, like every other prefix
            // miss above), so the parsed width/GameMode are discarded with it.
            _ => return TrwldHeader { name, width: 1, game_mode: 0, valid: false, ..Default::default() },
        }
    }
    // v23: the listing dates in the fixed prefix (the C# loader's
    // `CreationTime`/`LastPlayed` reads, `WorldFile.cs:303-317`). A pre-v23
    // header keeps the 0 sentinels and the listing falls back to the
    // filesystem stamps (`:309`/`:321`).
    let (mut creation_time, mut last_played) = (0i64, 0i64);
    if version >= 23 {
        match (r.u64(), r.u64()) {
            (Some(c), Some(p)) => {
                creation_time = c as i64;
                last_played = p as i64;
            }
            // A truncated identity block fails the header like every other
            // prefix miss (the listing falls back to `FromInvalidWorld`, so the
            // parsed width/GameMode are discarded with it).
            _ => {
                return TrwldHeader { name, width: 1, game_mode: 0, valid: false, ..Default::default() }
            }
        }
    }
    // A08-0380: continue through the rest of the fixed header that
    // `save::parse` requires (`save.rs:2081-2095`): spawn_x/spawn_y (8),
    // world_surface/rock_layer/time (24), day_time (1), [v2+] moon_type +
    // moon_phase (2), the u32 importance length (capped at 1<<16, `:2092`)
    // and that many bitmap bytes. Truncation here fails `save::parse`, so it
    // must not list as valid/Ok (the C# `GetAllMetadata` also reads on through
    // its fixed metadata to `DefeatedMoonlord`, `WorldFile.cs:533-590`, and
    // its catch answers `UnknownError`).
    let rest_ok = r.take(4 + 4 + 8 + 8 + 8 + 1).is_some()
        && (version < 2 || r.take(2).is_some())
        && match r.u32() {
            Some(imp_len) if imp_len <= 1 << 16 => r.take(imp_len as usize).is_some(),
            _ => false,
        };
    if !rest_ok {
        return TrwldHeader { name, width: 1, game_mode: 0, valid: false, ..Default::default() };
    }
    TrwldHeader {
        version,
        name,
        width,
        game_mode,
        seeds,
        hard_mode,
        crimson,
        defeated_moon_lord,
        creation_time,
        last_played,
        valid: true,
    }
}

/// A little-endian writer over an owned buffer, the counterpart of [`Reader`]
/// (`BinaryWriter`-shaped: raw scalars and 7-bit-prefixed strings).
#[derive(Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the written bytes.
    pub fn into_inner(self) -> Vec<u8> {
        self.buf
    }

    /// Appends raw bytes.
    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    /// `BinaryWriter.Write(string)`: 7-bit-encoded byte length, then UTF-8.
    pub fn cs_string(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let mut len = bytes.len();
        while len >= 0x80 {
            self.buf.push(((len & 0x7f) | 0x80) as u8);
            len >>= 7;
        }
        self.buf.push(len as u8);
        self.buf.extend_from_slice(bytes);
    }

    pub fn boolean(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn i16(&mut self, v: i16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// Writes a [`BitsByte`] as its one backing byte
    /// (`BinaryWriter.Write(BitsByte)` via the implicit byte conversion).
    pub fn bits_byte(&mut self, bb: BitsByte) {
        self.u8(bb.0);
    }
}

/// One byte addressed as eight LSB-first flags — the port of `Terraria.BitsByte`
/// (`BitsByte.cs:7-99`): `this[key]` is `value & (1 << key)`, so bit 0 is the
/// first flag and bit 7 the last. C#'s shift is a 32-bit `int` masked to five
/// bits and cast back to `byte`, so `bb[32]` is bit 0 and `bb[32] = true` sets
/// it, while a key whose masked count is 8..=31 reads `false` and its write is
/// dropped (the cast clears those bits). This type mirrors that.
///
/// The bool ctor (`BitsByte.cs:32-42`) is [`BitsByte::from_flags`] and the
/// `Retrieve` overloads (`:54-99`) are [`BitsByte::retrieve`]; in 1.4.6.2 the
/// bool ctor is used outside the save/load reader (`Chest.cs:316`,
/// `NetMessage.cs:39`, `Projectile.cs:25621`), while the `Retrieve` overloads
/// have no caller in the decompiled tree. `ComposeBitsBytesChain` /
/// `DecomposeBitsBytesChain` (`:114-161`) stay omitted: no caller uses them.
/// The `net` wire code keeps its own `get`/`set` copy (`net.rs:998`, without
/// this type's five-bit key mask), because the save-file and network cursors
/// are separate.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct BitsByte(pub u8);

impl BitsByte {
    /// An all-clear byte.
    pub fn new() -> Self {
        Self(0)
    }

    /// The bool ctor `BitsByte(bool b1 = false, ..., bool b8 = false)`
    /// (`BitsByte.cs:32-42`): flag `i` fills bit `i` through the indexer.
    pub fn from_flags(flags: [bool; 8]) -> Self {
        let mut bb = Self::new();
        for (i, &flag) in flags.iter().enumerate() {
            bb.set(i, flag);
        }
        bb
    }

    /// `Retrieve(ref b0, ..., ref b7)` (`BitsByte.cs:89-99`): the eight-flag
    /// unpack (the shorter overloads at `:54-87` pass the unused `Null` flags).
    pub fn retrieve(&self) -> [bool; 8] {
        std::array::from_fn(|i| self.bit(i))
    }

    /// `this[key]` (`BitsByte.cs:13-20`).
    pub fn bit(self, key: usize) -> bool {
        // C# masks the `int` shift count to five bits (`bb[32]` is bit 0).
        let k = key & 31;
        k < 8 && self.0 & (1u8 << k) != 0
    }

    /// `this[key] = value` (`BitsByte.cs:20-29`).
    pub fn set(&mut self, key: usize, value: bool) {
        // Same five-bit mask as `bit`; keys whose masked count is 8..=31 stay a
        // no-op after C#'s `(byte)` cast.
        let k = key & 31;
        if k >= 8 {
            return;
        }
        if value {
            self.0 |= 1u8 << k;
        } else {
            self.0 &= !(1u8 << k);
        }
    }

    /// `ClearAll` (`BitsByte.cs:44-47`).
    pub fn clear_all(&mut self) {
        self.0 = 0;
    }

    /// `SetAll` (`BitsByte.cs:49-52`).
    pub fn set_all(&mut self) {
        self.0 = u8::MAX;
    }
}

impl From<u8> for BitsByte {
    fn from(value: u8) -> Self {
        Self(value)
    }
}

impl From<BitsByte> for u8 {
    fn from(bb: BitsByte) -> Self {
        bb.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_primitive() {
        let mut w = Writer::new();
        w.boolean(true);
        w.u8(7);
        w.i16(-2);
        w.u16(65535);
        w.i32(-123456);
        w.u32(4_000_000_000);
        w.f32(1.5);
        w.f64(-0.25);
        w.u64(u64::MAX);
        w.bytes(b"raw");
        w.cs_string("");
        w.cs_string("Terrustaria");
        let long = "x".repeat(200); // a two-byte 7-bit length prefix
        w.cs_string(&long);
        let buf = w.into_inner();

        let mut r = Reader::new(&buf);
        assert_eq!(r.boolean(), Some(true));
        assert_eq!(r.u8(), Some(7));
        assert_eq!(r.i16(), Some(-2));
        assert_eq!(r.u16(), Some(65535));
        assert_eq!(r.i32(), Some(-123456));
        assert_eq!(r.u32(), Some(4_000_000_000));
        assert_eq!(r.f32(), Some(1.5));
        assert_eq!(r.f64(), Some(-0.25));
        assert_eq!(r.u64(), Some(u64::MAX));
        assert_eq!(r.take(3), Some(&b"raw"[..]));
        assert_eq!(r.cs_string(), Some(String::new()));
        assert_eq!(r.cs_string(), Some("Terrustaria".into()));
        assert_eq!(r.cs_string_lossy(), Some(long));
        assert_eq!(r.pos(), buf.len());
    }

    #[test]
    fn short_reads_return_none_and_hold_the_cursor() {
        let mut r = Reader::new(&[1, 2, 3, 4, 5]);
        assert_eq!(r.u32(), Some(0x0403_0201));
        assert_eq!(r.pos(), 4);
        assert_eq!(r.u32(), None); // one byte short
        assert_eq!(r.pos(), 4);
        assert_eq!(r.u8(), Some(5));
        assert_eq!(r.u8(), None);
        assert_eq!(r.pos(), 5);
        assert_eq!(r.seek(2), Some(()));
        assert_eq!(r.seek(99), None); // past the end
        assert_eq!(r.pos(), 2);
        assert_eq!(r.skip(2), Some(())); // pos 2 -> 4
        assert_eq!(r.skip(1), Some(())); // pos 4 -> 5
        assert_eq!(r.skip(1), None); // the buffer is exhausted
        assert_eq!(r.pos(), 5);
    }

    /// DW-1.2: every byte value survives a write/read round trip through
    /// `bits_byte`, and the accessors match the C# indexer bit-for-bit.
    #[test]
    fn bits_byte_round_trips_every_value() {
        for value in 0..=u8::MAX {
            let mut w = Writer::new();
            w.bits_byte(BitsByte(value));
            let buf = w.into_inner();
            assert_eq!(buf, vec![value]);
            let mut r = Reader::new(&buf);
            assert_eq!(r.bits_byte(), Some(BitsByte(value)));
        }
    }

    /// DW-1.2: bit order is LSB-first — bit `k` of the byte is flag `k`,
    /// exactly as `BitsByte.this[key]` computes `value & (1 << key)`.
    #[test]
    fn bits_byte_accessors_are_lsb_first() {
        for bit in 0..8usize {
            let mut bb = BitsByte::new();
            assert!(!bb.bit(bit));
            bb.set(bit, true);
            assert_eq!(u8::from(bb), 1 << bit);
            assert!(bb.bit(bit));
            for other in 0..8usize {
                assert_eq!(bb.bit(other), other == bit);
            }
            bb.set(bit, false);
            assert_eq!(u8::from(bb), 0);
        }
        let mut all = BitsByte::new();
        all.set_all();
        assert_eq!(u8::from(all), 0xFF);
        assert!((0..8).all(|b| all.bit(b)));
        all.clear_all();
        assert_eq!(u8::from(all), 0);
        assert!(!(0..8).any(|b| all.bit(b)));
        // Keys whose masked count is 8..=31 answer false and are dropped
        // (C#'s `(byte)` cast of `1 << key`).
        assert!(!BitsByte::new().bit(8));
        let mut bb = BitsByte(0xFF);
        bb.set(8, false);
        assert_eq!(u8::from(bb), 0xFF);
        // A key past 31 wraps like the C# `int` shift mask: `bb[32]` is bit 0.
        assert!(!BitsByte::new().bit(32));
        let mut wrap = BitsByte(0b1);
        assert!(wrap.bit(32));
        wrap.set(33, true);
        assert_eq!(u8::from(wrap), 0b11);
        assert!(!wrap.bit(40), "masked count 8 -> no such byte bit");
    }

    /// c2966: `Read7BitEncodedInt` accumulates in a 32-bit `int`, so a 5-byte
    /// terminator with low nibble 0 (e.g. `0x10`) shifts its high bits past
    /// bit 31 (`0x10 << 28` is 0 in C#): `[0x80, 0x80, 0x80, 0x80, 0x10]` is
    /// length 0 and `ReadString` returns `""`, while a negative `int` result
    /// throws `IOException`.
    #[test]
    fn cs_string_wraps_a_five_byte_length_prefix_like_read7_bit_encoded_int() {
        // 0x10 << 28 = 0x1_0000_0000 -> 0 in a 32-bit wrapped word.
        let wrap_zero = [0x80, 0x80, 0x80, 0x80, 0x10, b'x'];
        let mut r = Reader::new(&wrap_zero);
        assert_eq!(r.cs_string(), Some(String::new()));
        assert_eq!(r.pos(), 5, "only the 5-byte prefix is consumed");
        assert_eq!(r.u8(), Some(b'x'));
        // Low nibble 8..=15 sets the sign bit (`0x08 << 28 = int.MinValue`),
        // where `ReadString` throws IOException (`stringLength < 0`).
        let negative = [0x80, 0x80, 0x80, 0x80, 0x08];
        assert_eq!(Reader::new(&negative).cs_string(), None);
        // Low nibble 1..=7 stays a huge positive `int` -> short read -> None.
        let huge = [0x80, 0x80, 0x80, 0x80, 0x11];
        assert_eq!(Reader::new(&huge).cs_string(), None);
    }

    /// c2969: the bool ctor (`BitsByte.cs:32-42`) and `Retrieve`
    /// (`BitsByte.cs:89-99`) mirror the C# flag order: bit `i` is flag `i`.
    #[test]
    fn bits_byte_from_flags_and_retrieve_mirror_the_bool_ctor() {
        let flags = [true, false, true, false, false, false, false, true];
        let bb = BitsByte::from_flags(flags);
        assert_eq!(u8::from(bb), 0b1000_0101);
        assert_eq!(bb.retrieve(), flags);
        assert_eq!(BitsByte::from_flags([false; 8]), BitsByte::new());
        assert_eq!(BitsByte::from_flags([true; 8]), BitsByte(u8::MAX));
        // The 1.4.6.2 bool-ctor calls only set the leading flags: the 3-arg
        // `NetMessage.cs:39` and the 4-arg `Chest.cs:316`.
        let three = BitsByte::from_flags([true, false, true, false, false, false, false, false]);
        assert_eq!(u8::from(three), 0b0000_0101);
        let four = BitsByte::from_flags([false, true, false, true, false, false, false, false]);
        assert_eq!(u8::from(four), 0b0000_1010);
    }

    #[test]
    fn truncated_cs_strings_are_rejected() {
        // A 7-bit prefix that keeps going past five bytes.
        let bad_prefix = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
        assert_eq!(Reader::new(&bad_prefix).cs_string(), None);
        // A length prefix that promises more than the buffer holds: the prefix
        // is consumed, the missing payload is not.
        let short_payload = [3, b'a', b'b'];
        let mut r = Reader::new(&short_payload);
        assert_eq!(r.cs_string(), None);
        assert_eq!(r.pos(), 1);
        // Invalid UTF-8 is a hard reject for the strict variant only.
        let bad_utf8 = [2, 0xff, 0xfe];
        assert_eq!(Reader::new(&bad_utf8).cs_string(), None);
        assert_eq!(
            Reader::new(&bad_utf8).cs_string_lossy(),
            Some(String::from("\u{fffd}\u{fffd}"))
        );
    }

    /// Builds the `.trwld` header prefix for the reader tests (magic, version,
    /// seed, name, width, height) — the shape `ui/save_list.rs`'s test writer
    /// hands the listing.
    fn trwld_header_bytes(version: u32, name: &str, width: i32, height: i32) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"TRWLD01\0");
        buf.extend_from_slice(&version.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&(name.len() as u32).to_le_bytes());
        buf.extend_from_slice(name.as_bytes());
        buf.extend_from_slice(&width.to_le_bytes());
        buf.extend_from_slice(&height.to_le_bytes());
        // v19's `GameMode` (`save.rs`'s writer); older headers stop at the size.
        if version >= 19 {
            buf.extend_from_slice(&0u32.to_le_bytes());
        }
        // v22's seed bitmask + hardmode/evil/Moon-Lord (K5-9/K5-10).
        if version >= 22 {
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&[0, 0, 0]);
        }
        // v23's CreationTime/LastPlayed ToBinary longs (the listing dates).
        if version >= 23 {
            buf.extend_from_slice(&0u64.to_le_bytes());
            buf.extend_from_slice(&0u64.to_le_bytes());
        }
        // A08-0380: the fixed metadata `save::parse` reads next
        // (`save.rs:2081-2095`): spawn_x/spawn_y, world_surface, rock_layer,
        // time, day_time, [v2+] moon pair, u32 importance length + bitmap.
        if version >= 1 {
            buf.extend_from_slice(&0i32.to_le_bytes()); // spawn_x
            buf.extend_from_slice(&0i32.to_le_bytes()); // spawn_y
            buf.extend_from_slice(&0f64.to_le_bytes()); // world_surface
            buf.extend_from_slice(&0f64.to_le_bytes()); // rock_layer
            buf.extend_from_slice(&0f64.to_le_bytes()); // time
            buf.push(0); // day_time
            if version >= 2 {
                buf.extend_from_slice(&[0, 0]); // moon_type, moon_phase
            }
            buf.extend_from_slice(&0u32.to_le_bytes()); // imp_len
        }
        buf
    }

    #[test]
    fn trwld_header_parses_the_prefix() {
        let data = trwld_header_bytes(2, "Alpha", 6400, 1800);
        let h = read_trwld_header(&data, 4);
        assert_eq!(h.name.as_deref(), Some("Alpha"));
        assert_eq!(h.width, 6400);
        assert_eq!(h.version, 2, "the version word is kept for the v23 date gate");
        assert_eq!(h.game_mode, 0, "a pre-v19 header has no GameMode");
        assert!(h.valid, "the prefix passes every guard");
    }

    #[test]
    fn trwld_header_reads_the_v19_game_mode() {
        // v19 appends `Main.GameMode` after the size block (K5-1). The listing
        // reads it without the tile body, so a 3/Journey world lists as 3.
        let mut data = trwld_header_bytes(19, "Journey", 6400, 1800);
        // magic(8)+version(4)+seed(8)+nameLen(4)+name+width(4)+height(4).
        let game_mode_at = 24 + "Journey".len() + 8;
        data[game_mode_at..game_mode_at + 4].copy_from_slice(&3u32.to_le_bytes());
        let h = read_trwld_header(&data, 19);
        assert_eq!(h.name.as_deref(), Some("Journey"));
        assert_eq!(h.game_mode, 3);
        assert!(h.valid);
        // A v19 header truncated inside the GameMode is not valid.
        data.truncate(game_mode_at + 2);
        assert!(!read_trwld_header(&data, 19).valid);
    }

    #[test]
    fn trwld_header_reads_the_v22_listing_flags() {
        // v22 appends the seed bitmask + hardmode/evil/Moon-Lord after GameMode
        // (K5-9/K5-10), so the world-select cards can cycle the seed icons,
        // apply the FTW difficulty bump and draw the completion overlay without
        // the tile body. FTW = bit 4, Crimson evil, hardmode + Moon Lord set.
        let mut data = trwld_header_bytes(22, "Worthy", 6400, 1800);
        // GameMode i32 sits right before the 5-byte v22 block.
        let gm = 24 + "Worthy".len() + 8;
        data[gm..gm + 4].copy_from_slice(&1u32.to_le_bytes()); // Expert
        // The v22 block: seeds u16 + hardmode, crimson, moonlord.
        data[gm + 4..gm + 6].copy_from_slice(&4u16.to_le_bytes()); // FOR_THE_WORTHY
        data[gm + 6..gm + 9].copy_from_slice(&[1, 1, 1]);
        let h = read_trwld_header(&data, 22);
        assert_eq!(h.name.as_deref(), Some("Worthy"));
        assert_eq!(h.seeds, 4);
        assert!(h.hard_mode && h.crimson && h.defeated_moon_lord);
        assert!(h.valid);
        // A pre-v22 header keeps the all-false defaults.
        let old = trwld_header_bytes(21, "Old", 6400, 1800);
        let h = read_trwld_header(&old, 22);
        assert_eq!(h.seeds, 0);
        assert!(!h.hard_mode && !h.crimson && !h.defeated_moon_lord);
        assert!(h.valid);
    }

    #[test]
    fn trwld_header_reads_the_v23_listing_dates() {
        // v23 duplicates CreationTime/LastPlayed into the fixed prefix (the
        // `WorldFile.cs:303-317` reads) so the listing needs no tile body.
        let created = 0x48DF_4506_E391_C000u64 as i64; // 2026-11-18T00:00:00Z
        let played = created + 10_000_000; // +1 s of ticks
        let mut data = trwld_header_bytes(23, "Dated", 6400, 1800);
        let dates_end = 24 + "Dated".len() + 8 + 4 + 5 + 16;
        data[dates_end - 16..dates_end - 8].copy_from_slice(&(created as u64).to_le_bytes());
        data[dates_end - 8..dates_end].copy_from_slice(&(played as u64).to_le_bytes());
        let h = read_trwld_header(&data, 23);
        assert_eq!(h.name.as_deref(), Some("Dated"));
        assert_eq!(h.version, 23, "v23 carries the dates in the fixed prefix");
        assert_eq!(h.creation_time, created);
        assert_eq!(h.last_played, played);
        assert!(h.valid);
        // A pre-v23 header reports the 0 sentinels (the fs fallback), and the
        // version word lets the listing tell the two apart (the C# `num >= 284`
        // gate, `WorldFile.cs:315`).
        let old = trwld_header_bytes(22, "Old", 6400, 1800);
        let h = read_trwld_header(&old, 23);
        assert_eq!(h.version, 22);
        assert_eq!(h.creation_time, 0);
        assert_eq!(h.last_played, 0);
        assert!(h.valid);
        // A v23 header truncated inside the date block is invalid.
        let mut short = trwld_header_bytes(23, "Short", 6400, 1800);
        let short_dates_end = 24 + "Short".len() + 8 + 4 + 5 + 16;
        short.truncate(short_dates_end - 4);
        assert!(!read_trwld_header(&short, 23).valid);
    }

    #[test]
    fn trwld_header_rejects_the_bad_guards() {
        // Garbage fails the magic (`WorldFileData.FromInvalidWorld`).
        assert!(!read_trwld_header(b"not a world at all", 4).valid);
        // Version 0 and versions past the ceiling are refused
        // (`save.rs:131-134`, `WorldFile.cs:198-200`'s `StatusID.LaterVersion`).
        assert!(!read_trwld_header(&trwld_header_bytes(0, "X", 4200, 1200), 4).valid);
        assert!(!read_trwld_header(&trwld_header_bytes(5, "X", 4200, 1200), 4).valid);
        // Implausible sizes fail the plausibility guard (`save.rs:1522-1528`):
        // the same ceiling `save::parse` applies, so a listed-valid header can
        // never be one the loader bails on (8400x2400 is the largest accepted).
        assert!(!read_trwld_header(&trwld_header_bytes(2, "X", 0, 1800), 4).valid);
        assert!(!read_trwld_header(&trwld_header_bytes(2, "X", 4200, 0), 4).valid);
        assert!(!read_trwld_header(&trwld_header_bytes(2, "X", 20_001, 1800), 4).valid);
        assert!(!read_trwld_header(&trwld_header_bytes(2, "X", 8_401, 1800), 4).valid);
        assert!(!read_trwld_header(&trwld_header_bytes(2, "X", 4200, 2_401), 4).valid);
        let large = read_trwld_header(&trwld_header_bytes(2, "X", 8_400, 2_400), 4);
        assert!(large.valid, "the engine's largest selectable world still lists");
        assert_eq!(large.width, 8_400);
    }

    /// An over-promised name length is a fatal miss (the `save.rs:1519`
    /// `r.take(name_len)?`), not a silent shift: the size block that follows
    /// the short name must not be read as the name's replacement.
    #[test]
    fn trwld_header_rejects_an_over_promised_name_length() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"TRWLD01\0");
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&12u32.to_le_bytes()); // promises 12 name bytes
        buf.extend_from_slice(&6400i32.to_le_bytes()); // only 8 present
        buf.extend_from_slice(&1800i32.to_le_bytes());
        let h = read_trwld_header(&buf, 4);
        assert!(!h.valid, "an over-long name fails the header");
        assert_eq!(h.name, None);
        assert_eq!(h.width, 1, "the width parsed out of the name bytes is not kept");
    }

    /// A non-UTF-8 name fails `save::parse` (`world name is not UTF-8`), so the
    /// listing prefix rejects it too: a listed-valid `.trwld` is one the
    /// loader accepts.
    #[test]
    fn trwld_header_rejects_a_non_utf8_name() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"TRWLD01\0");
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&[0xff, 0xfe]); // not UTF-8
        buf.extend_from_slice(&6400i32.to_le_bytes());
        buf.extend_from_slice(&1800i32.to_le_bytes());
        let h = read_trwld_header(&buf, 4);
        assert!(!h.valid, "a non-UTF-8 name must not list as valid");
        assert_eq!(h.name, None);
        assert_eq!(h.width, 1);
    }

    #[test]
    fn trwld_header_truncation_reports_the_partial_state() {
        // Truncated before the size block: the name is known, the width falls
        // back to `FromInvalidWorld`'s 1x1 (`WorldFileData.cs:360`).
        let mut short = trwld_header_bytes(2, "Alpha", 4200, 1200);
        short.truncate(24 + "Alpha".len() + 4 + 2); // inside height, after width
        let h = read_trwld_header(&short, 4);
        assert_eq!(h.name.as_deref(), Some("Alpha"));
        assert_eq!(h.width, 1);
        assert!(!h.valid);
        // Truncated before the name: nothing is known.
        let mut shorter = trwld_header_bytes(2, "Alpha", 4200, 1200);
        shorter.truncate(20);
        let h = read_trwld_header(&shorter, 4);
        assert_eq!(h.name, None);
        assert_eq!(h.width, 1);
        assert!(!h.valid);
        // An empty buffer (an unreadable file in the listing).
        assert!(!read_trwld_header(&[], 4).valid);
    }

    /// A08-0380: `read_trwld_header` validates the fixed metadata through the
    /// importance table (`save.rs:2081-2095`): a file cut after the v23 dates
    /// but before the spawn/surface/importance block is not valid, mirroring
    /// the C# `GetAllMetadata`, which reads on through its fixed metadata to
    /// `DefeatedMoonlord` (`WorldFile.cs:533-590`).
    #[test]
    fn a08_0380_trwld_header_validates_the_fixed_metadata_through_the_importance_table() {
        let full = trwld_header_bytes(23, "Cut", 6400, 1800);
        assert!(read_trwld_header(&full, 23).valid);
        // magic(8)+version(4)+seed(8)+nameLen(4)+name+size(8)+gm(4)+v22(5)+dates(16)
        let dates_end = 24 + "Cut".len() + 8 + 4 + 5 + 16;
        assert!(
            !read_trwld_header(&full[..dates_end], 23).valid,
            "cut right after the dates: spawn_x..imp_len are gone"
        );
        assert!(
            !read_trwld_header(&full[..dates_end + 2], 23).valid,
            "cut inside spawn_x"
        );
        // spawn_x(4)+spawn_y(4)+surface(8)+rock(8)+time(8)+day(1)+moon(2)
        let imp_len_at = dates_end + 35;
        assert!(!read_trwld_header(&full[..imp_len_at + 2], 23).valid);
        // Over-long importance table (past save.rs's 1<<16 cap) is invalid.
        let mut bad = full.clone();
        bad[imp_len_at..imp_len_at + 4].copy_from_slice(&((1u32 << 16) + 1).to_le_bytes());
        assert!(!read_trwld_header(&bad, 23).valid);
        // A table promised within the cap is valid when whole, invalid when cut.
        let mut with_table = trwld_header_bytes(23, "Tab", 6400, 1800);
        let at = 24 + "Tab".len() + 8 + 4 + 5 + 16 + 35;
        with_table[at..at + 4].copy_from_slice(&4u32.to_le_bytes());
        with_table.extend_from_slice(&[1, 0, 1, 0]);
        assert!(read_trwld_header(&with_table, 23).valid);
        with_table.truncate(with_table.len() - 1);
        assert!(!read_trwld_header(&with_table, 23).valid);
    }
}
