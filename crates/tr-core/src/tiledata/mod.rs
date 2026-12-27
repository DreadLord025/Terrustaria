//! Tile-id lookup tables needed for automatic framing.
//!
//! Everything here is derived mechanically from `TileID.Sets.*` and `Main.tile*`
//! by `tools/GenTileData`, which writes the sibling `sets`/`emissive`/`merge`
//! data files — do not edit those by hand, re-run the generator instead. This
//! `mod.rs` carries only the shared counters, the bitset type and the
//! re-exports.

/// Number of tile types (`TileID.Count`) — `public static readonly ushort
/// Count = 754;` (`TileID.cs:1945`); the `tools/GenTileObjectData` preflight
/// asserts the same value against the decompile (`TileID.Count drift`).
pub const TILE_COUNT: usize = 754;

/// Number of wall types (`WallID.Count`).
pub const WALL_COUNT: usize = 367;

/// Bitset over tile ids.
pub struct TileSet(&'static [u64]);

impl TileSet {
    /// Const constructor for hand-transcribed sets (e.g. `wind.rs`'s
    /// `SwaysInWindBasic`); the generated tables use the tuple form directly.
    pub const fn from_words(words: &'static [u64]) -> Self {
        Self(words)
    }


    #[inline]
    pub fn has(&self, id: u16) -> bool {
        let i = id as usize;
        i < TILE_COUNT && self.0.get(i >> 6).is_some_and(|w| (w >> (i & 63)) & 1 != 0)
    }

    #[inline]
    pub fn any(&self) -> bool {
        self.0.iter().any(|w| *w != 0)
    }
}

mod emissive;
mod merge;
mod sets;

// S1-F-8: the full `TileID.Sets` emission — every bool set the static
// constructors assign plus the value tables (`CreateIntSet`/`CreateUshortSet`
// /`List<int>`/`CreateCustomSet<bool?>`), generated into `sets.rs` (the
// `--check` mode pins the regeneration to an empty diff). The re-export
// glob below keeps the committed hand-listed names importable.
pub use sets::*;

pub use emissive::{EMISSIVE, WALL_LIGHT};
pub use merge::{GRASS_DIRT, LARGE_FRAMES, WALL_LARGE_FRAMES, merges};
// `SET_GRASS` is `TileID.Sets.Conversion.Grass` (TileID.cs:18); it is re-exported
// under its source name to keep the mapping discoverable.
pub use sets::SET_GRASS;

#[cfg(test)]
mod s1_f_8_tests {
    use super::*;

    /// S1-F-8 — the set coverage: `sets.rs` emits EVERY `TileID.Sets` table
    /// the static constructors assign (`TileID.cs` — 134 `CreateBoolSet`
    /// sites + the value sets), not the 46 the old wanted-list filtered.
    /// The count pins the full emission; the spot checks carry the C#'s
    /// sampled members (`Conversion.Corrupt`'s evil family, the touch-damage
    /// int table, the gem tree ground set).
    #[test]
    fn s1_f_8_every_tile_id_sets_table_is_generated() {
        // The generated file's public table count (bool sets + value tables):
        // the walk reads sets.rs line starts so a hand-removed table fails the
        // count (and matches inside comments do not count). 177 = 163 `SET_` +
        // 14 `TILE_`; refresh this exact number when GenTileData emits more.
        let sets_src = include_str!("sets.rs");
        let count = sets_src
            .lines()
            .filter(|l| l.starts_with("pub static SET_") || l.starts_with("pub static TILE_"))
            .count();
        assert_eq!(
            count, 177,
            "the full TileID.Sets emission ({count} tables, was 46)"
        );
        // Spot checks against the C# (`TileID.cs:18`/`:333`/`:351`/`:389`/`:261`/`:329`):
        assert!(
            crate::tiledata::sets::SET_CRIMSON.has(199),
            "Sets.Crimson carries the crimson grass 199 (`TileID.cs:351`)"
        );
        assert!(
            crate::tiledata::sets::SET_CORRUPT.has(23),
            "Sets.Corrupt carries the corrupt grass 23 (`TileID.cs:333`)"
        );
        assert!(
            crate::tiledata::sets::SET_TOUCH_DAMAGE_HOT.has(37),
            "the touch-damage hot set carries the torch 37 (`TileID.cs:389`)"
        );
        assert_eq!(
            crate::tiledata::sets::SET_CONVEYOR_DIRECTION[421],
            1,
            "the conveyor int table (tile 421 is the left-facing belt, `TileID.cs:261`)"
        );
        assert_eq!(
            crate::tiledata::sets::SET_CORRUPT_COUNT_COLLECTION[23],
            1,
            "the corrupt count collection opens with the corrupt grass 23 (`TileID.cs:329`)"
        );
    }

    #[test]
    fn tile_set_short_slice_does_not_panic() {
        static ONE_WORD: [u64; 1] = [1];
        let set = TileSet::from_words(&ONE_WORD);
        assert!(set.has(0));
        assert!(!set.has(64));
        assert!(!set.has(753));
    }

    /// B2-1 — the static constructors assign `Main.tile*` from counted `for`
    /// loops too; the generator expands them (`Main.cs:10620-10628` gemspark
    /// 255-268, `:10256-10260` team blocks 727-732, `:10272-10281` team platforms
    /// 435-439). The literal-only tables missed exactly these ids, which made
    /// `is_solid`/`is_solid_top` false and broke every `CanPlace` anchor that
    /// reads them (`TileObject.cs:388,402,453,461,556,642`).
    #[test]
    fn b2_1_loop_assigned_tile_bitsets_are_generated() {
        // `Main.cs:10620-10628` — gemspark `tileSolid`; `:10623-10627` — the
        // `if (num3 > 261)` guarded `tileLighted`/`tileShine2`.
        for id in 255..=268 {
            assert!(TILE_SOLID.has(id), "gemspark {id} tileSolid (:10622)");
        }
        for id in 262..=268 {
            assert!(TILE_LIGHTED.has(id), "gemspark {id} tileLighted (:10626)");
        }
        for id in 255..=261 {
            assert!(!TILE_LIGHTED.has(id), "gemspark {id} stays unlit (:10623)");
        }
        // `Main.cs:10256-10260` — team blocks.
        for id in 727..=732 {
            assert!(TILE_SOLID.has(id), "team block {id} tileSolid (:10258)");
            assert!(
                TILE_BLOCK_LIGHT.has(id),
                "team block {id} tileBlockLight (:10259)"
            );
        }
        // `Main.cs:10272-10281` — team platforms: solid AND solid-top, lava death.
        for id in 435..=439 {
            assert!(TILE_SOLID.has(id), "team platform {id} tileSolid (:10276)");
            assert!(
                TILE_SOLID_TOP.has(id),
                "team platform {id} tileSolidTop (:10275)"
            );
            assert!(
                TILE_LAVA_DEATH.has(id),
                "team platform {id} tileLavaDeath (:10279)"
            );
        }
        // `SetupTileMerge` derives BlockMergesWithMergeAllBlock from the
        // Data1-only `tileSolid`/`tileSolidTop` (`Main.cs:10893`, `:3828`):
        // gemspark and team blocks (Data1 loops) merge, the solid-top team
        // platforms do not.
        assert!(MERGES_WITH_ALL.has(255), "gemspark merges with all");
        assert!(MERGES_WITH_ALL.has(727), "team block merges with all");
        assert!(!MERGES_WITH_ALL.has(435), "solid-top team platform does not");
        // The obsidian-kill table is the `tileLavaDeath` snapshot taken in
        // Data2 (`Main.cs:8549-8555`), AFTER `Initialize_TileAndNPCData1`
        // (`Main.cs:6894-6895`) ran the 435-439 team-platform loop
        // (`Main.cs:10272-10281`), so the copy carries 435 (F071 c3165).
        assert!(
            TILE_OBSIDIAN_KILL.has(435),
            "Data1 runs before Data2's snapshot"
        );
    }

    /// The runtime-filled `TileID.Sets` tables and the solid sweep of
    /// `Main.tileNoSunLight` are emitted with their final C# contents
    /// (`Main.cs:3828`, `TileID.cs:429-432`, `Main.cs:8673-8697`).
    #[test]
    fn runtime_filled_sets_and_nosun_sweep_are_generated() {
        // `Main.SetupTileMerge` (`Main.cs:3825-3829`) fills the C#-named table;
        // it must equal the populated `MERGES_WITH_ALL` alias.
        for id in 0..TILE_COUNT as u16 {
            assert_eq!(
                SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(id),
                MERGES_WITH_ALL.has(id),
                "BlockMergesWithMergeAllBlock[{id}]"
            );
        }
        assert!(!SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(1));
        assert!(SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(170));
        assert!(SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(255));
        assert!(SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(727));
        for id in [10u16, 387, 541, 435] {
            assert!(!SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(id));
        }
        // `TileID.Sets.PostSetupContent` (`TileID.cs:429-432`): tileSolid || NonSolidSaveSlopes.
        for id in 0..TILE_COUNT as u16 {
            let expected = TILE_SOLID.has(id)
                || [131u16, 336, 340, 341, 342, 343, 344, 351].contains(&id);
            assert_eq!(SET_SAVE_SLOPES.has(id), expected, "SaveSlopes[{id}]");
        }
        assert!(SET_SAVE_SLOPES.has(1));
        assert!(SET_SAVE_SLOPES.has(131));
        assert!(!SET_SAVE_SLOPES.has(13));
        // `Main.tileNoSunLight` after the solid sweep (`Main.cs:8673-8697`).
        for id in [0u16, 1, 53, 284, 427, 435, 727] {
            assert!(TILE_NO_SUN_LIGHT.has(id), "sweep-included {id}");
        }
        for id in [546u16, 379, 54, 328, 459, 19, 189, 196, 48, 232, 460, 541, 388, 748, 750] {
            assert!(!TILE_NO_SUN_LIGHT.has(id), "post-sweep clear {id}");
        }
        assert!(TILE_NO_SUN_LIGHT.has(11));
    }

    /// A05-0102 — fresh `GenTileData` emits `TILE_BLOCK_LIGHT` with tile 718
    /// (StarCloud) set: `Main.cs:67002` `tileBlockLight[718] = true;` is the
    /// last literal assignment (the `UpdateTime` day/night toggle at
    /// `Main.cs:66996-67003`), word 11 = `0x00006fffdfc44010`. The runtime
    /// day override lives in `tile_light::light_blocked` (A06-0044).
    #[test]
    fn a05_0102_tile_block_light_has_star_cloud_718() {
        assert!(TILE_BLOCK_LIGHT.has(718), "StarCloud 718 in TILE_BLOCK_LIGHT");
    }

    /// A05-0103 — `Main.SetupTileMerge()` (`Main.cs:10893`) is the LAST
    /// statement of `Initialize_TileAndNPCData1`, which runs BEFORE
    /// `Initialize_TileAndNPCData2` (`Main.cs:6894-6895`). At that point
    /// `tileSolid`/`tileSolidTop` carry only the Data1 writes (the Data2
    /// `tileSolid[0..2]` at `Main.cs:8142-8147` etc. have not run yet), so
    /// `BlockMergesWithMergeAllBlock` has 177 ids, not the post-Data2 312.
    #[test]
    fn a05_0103_merges_with_all_uses_data1_tile_solid() {
        for id in [170u16, 255, 268, 357, 727, 732] {
            assert!(MERGES_WITH_ALL.has(id), "Data1 solid {id} merges with all");
            assert!(
                SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(id),
                "BlockMergesWithMergeAllBlock[{id}]"
            );
        }
        for id in [0u16, 1, 2, 6, 7, 8, 9, 22, 23, 25, 30, 37, 38, 39, 40, 41] {
            assert!(
                !MERGES_WITH_ALL.has(id),
                "Data2-only solid {id} must not merge with all"
            );
            assert!(
                !SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(id),
                "BlockMergesWithMergeAllBlock[{id}] must be clear"
            );
        }
        for id in [10u16, 387, 541, 427, 435, 436, 437, 438, 439] {
            assert!(!SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(id));
        }
        let count = (0..TILE_COUNT as u16)
            .filter(|&id| SET_BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(id))
            .count();
        assert_eq!(count, 177, "Data1 SetupTileMerge snapshot");
    }

    /// A05-0195 — `GenTileData --check` (`tools/GenTileData/Program.cs:1001`,
    /// `if (current != fresh)`) compares the committed `merge.rs` byte-for-byte
    /// with a fresh build; the emitter ends on `sbMerge.AppendLine("}")` (:977),
    /// so a trailing blank line makes the check report drift (`merge.rs:2359`)
    /// with identical table bytes.
    #[test]
    fn a05_0195_merge_rs_has_no_trailing_blank_line() {
        let src = include_str!("merge.rs");
        let body = src
            .strip_suffix("\r\n")
            .or_else(|| src.strip_suffix('\n'))
            .expect("merge.rs ends with the newline AppendLine writes after `}`");
        assert!(
            body.ends_with('}'),
            "merge.rs ends with a single newline after `}}` and no trailing blank line (GenTileData --check)"
        );
    }
}
