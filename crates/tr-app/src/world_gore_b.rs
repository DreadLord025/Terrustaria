//! World-side `Gore.NewGore*` sites, wave B: the `WorldGen.CheckPot`
//! gore switch (`WorldGen.cs:57352-57510`, switch `:57434-57510`).
//! WIRED — `world_sim::editing::pot_break_drain` calls [`pot_break_gores`]
//! per `PotEvent` from `break_tile_inner`, the `17` reader and the edit-kill
//! resolver, ahead of the pot loot loop (`break_drop_events`). The C# `CheckPot` order is
//! sound → kill loop → gore switch → `SpawnThingsFromPot`
//! (`:57414-57433` → `:57434-57510` → `:57569`).
//!
//! ## Scope — this wave's sites so far (source order)
//!
//! | # | C# site | arm |
//! | --- | --- | --- |
//! | 1-3 | `:57437`-`:57439` | style 0 — the clay pot 51/52/53 |
//! | 4-6 | `:57442`-`:57444` | style 1 — 166/167/168 |
//! | 7-9 | `:57447`-`:57449` | style 2 — 169/170/171 |
//! | 10-12 | `:57452`-`:57454` | style 3 — 172/173/174 |
//! | 13-14 | `:57459`-`:57460` | styles 4-6 — 197/198 |
//! | 15-16 | `:57465`-`:57466` | styles 7-9 — 199/200 |
//! | 17-18 | `:57470`-`:57471` | styles 10-12 — 201/202 |
//! | 19-20 | `:57475`-`:57476` | styles 13-15 — 203/204 |
//! | 21-22 | `:57486`-`:57487` | styles 25-27 — 2× genRand.Next(217,220) |
//! | 23-24 | `:57491`-`:57492` | styles 28-30 — 2× genRand.Next(315,317) |
//! | 25 | `:57496`-`:57499` | styles 31-33 — genRand.Next(2,5) gores of 698+Next(6) |
//! | 26-28 | `:57504`-`:57506` | styles 34-36 — 1122/1123/1124 |
//!
//! Styles 16-24 spawn NOTHING (`:57480-57483`'s break). The switch is
//! COMPLETE with this commit.
//!
//! ## RNG contract
//!
//! The fixed-type rows draw NOTHING at the arm level — the types are
//! data; each spawn's kicks roll inside `GorePool::new_gore` on the
//! caller's `Main.rand` stream (Y `Next(10,31)` then X `Next(-20,21)`,
//! `Gore.cs:1401-1402`). `WorldGen.genRand` IS `Main.rand`
//! (`WorldGen.cs:4349`), so the `genRand` rows (styles 25-33) draw their
//! type picks on the SAME `UnifiedRandom` as the kicks. The type draw is
//! an ARGUMENT: it rides `rand` BEFORE that gore's kicks; the styles
//! 31-33 count roll (`Next(2,5)`) rides `rand` FIRST.
//!
//! ## Documented drops / stand-ins (this wave)
//!
//! * `CheckPot`'s 2x2 validation, the `destroyObject` latch, the
//!   break-sound pick (`:57412-57423`, already ported as
//!   `tr_core::edit::kill::pot_break_sound`), the `KillTile` loop and
//!   the `SpawnThingsFromPot` loot tail are the edit lane's — this
//!   module takes the resolved `style` (`frameY / 36`, `:57366-57372`)
//!   and the TRIGGER cell `(i, j)` (the C# spawns at `i*16, j*16`,
//!   NOT the pot's 2x2 origin).
//! * The post-spawn writes land on the returned slot, the sentinel
//!   included (the `npc_hit_effect_a.rs` convention); these rows have
//!   no post-writes.
//! * netMode: single-player port, the pool's own convention.
//!
//! See docs/ANALYSIS.md "The world gore sites (W4-g17, wave B)".
use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::{UnifiedRandom, World};

/// `WorldGen.CheckPot`'s gore switch (`WorldGen.cs:57352-57510`, switch
/// `:57434-57510`) — COMPLETE. `style` is the pot's `frameY / 36` row
/// (`:57366-57372`); `(i, j)` is the trigger cell — the C# spawns every
/// gore at `(i*16, j*16)` with zero velocity and scale 1. `rand` is the
/// caller's `Main.rand` stream (`WorldGen.genRand` IS `Main.rand`,
/// `WorldGen.cs:4349`): the styles 25-33 type picks and the kicks draw
/// on the same `UnifiedRandom` in source order.
pub fn pot_break_gores(
    style: i32,
    i: i32,
    j: i32,
    gore: &mut GorePool,
    rand: &mut UnifiedRandom,
    world: &World,
) {
    let pos = Vec2::new((i * 16) as f32, (j * 16) as f32);
    // `:57437-57476` — the fixed-type rows (3-gore styles 0-3, then
    // the 2-gore bands 4-6 / 7-9 / 10-12 / 13-15).
    let types: &[i32] = match style {
        0 => &[51, 52, 53],     // :57437-57439
        1 => &[166, 167, 168],  // :57442-57444
        2 => &[169, 170, 171],  // :56891-56893
        3 => &[172, 173, 174],  // :56896-56898
        4..=6 => &[197, 198],   // :56903-56904
        7..=9 => &[199, 200],   // :56909-56910
        10..=12 => &[201, 202], // :56914-56915
        13..=15 => &[203, 204], // :56919-56920
        // `:56924-56927` — styles 16-24 break with NO gores.
        16..=24 => return,
        // `:56928-56937` — the genRand type-pick pairs (`genRand` IS
        // `Main.rand`, `:4349`). The type draw is an ARGUMENT: it rides
        // `rand` BEFORE the same gore's kicks.
        25..=27 => {
            for _ in 0..2 {
                let ty = rand.next_range(217, 220); // :57486-57487
                gore.new_gore(rand, world, pos, Vec2::ZERO, ty, 1.0);
            }
            return;
        }
        28..=30 => {
            for _ in 0..2 {
                let ty = rand.next_range(315, 317); // :57491-57492
                gore.new_gore(rand, world, pos, Vec2::ZERO, ty, 1.0);
            }
            return;
        }
        // `:57494-57501` — the count roll FIRST, then per gore the
        // 698+Next(6) type + the kicks, all on the one `rand` stream.
        31..=33 => {
            let num6 = rand.next_range(2, 5); // :57496
            for _ in 0..num6 {
                let ty = 698 + rand.next_max(6); // :57499
                gore.new_gore(rand, world, pos, Vec2::ZERO, ty, 1.0);
            }
            return;
        }
        34..=36 => &[1122, 1123, 1124], // :57504-57506
        _ => return,
    };
    for &ty in types {
        gore.new_gore(rand, world, pos, Vec2::ZERO, ty, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air() -> World {
        World::new("t".into(), 200, 200)
    }

    /// Replay `n` fixed-row gores' kicks (`GorePool::new_gore`: Y then X).
    fn twin_kicks(seed: i32, n: usize) -> UnifiedRandom {
        let mut twin = UnifiedRandom::new(seed);
        for _ in 0..n {
            let _ky = twin.next_range(10, 31);
            let _kx = twin.next_range(-20, 21);
        }
        twin
    }

    /// `WorldGen.cs:57437-57454` — the four 3-gore rows, the types in
    /// source order, every gore at the trigger cell's top-left.
    #[test]
    fn w4_g17_the_pot_rows_match_the_csharp() {
        let rows = [
            (0, [51, 52, 53]),
            (1, [166, 167, 168]),
            (2, [169, 170, 171]),
            (3, [172, 173, 174]),
        ];
        for (style, types) in rows {
            let w = air();
            let mut gore = GorePool::new();
            let mut rand = UnifiedRandom::new(4);
            pot_break_gores(style, 7, 9, &mut gore, &mut rand, &w);
            let got: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
            assert_eq!(got, types.to_vec(), "style {style}");
            for g in &gore.slots()[..3] {
                assert_eq!(g.position, Vec2::new(112.0, 144.0));
                assert!(g.active);
            }
            // The fixed rows draw only the kicks on the shared Main.rand stream.
            let twin = twin_kicks(4, 3);
            assert_eq!(rand.peek(), twin.peek(), "style {style}");
        }
    }

    /// The fixed rows draw NOTHING but the kicks: 2 draws per gore on
    /// the caller's stream, in the pool's Y-then-X order.
    #[test]
    fn w4_g17_the_pot_rows_draw_kicks_only() {
        let w = air();
        let mut gore = GorePool::new();
        let mut rand = UnifiedRandom::new(8);
        pot_break_gores(2, 7, 9, &mut gore, &mut rand, &w);
        let twin = twin_kicks(8, 3);
        assert_eq!(rand.peek(), twin.peek(), "kicks only");
    }

    /// `WorldGen.cs:57456-57476` — the 2-gore bands: styles 4-6 share
    /// 197/198, 7-9 share 199/200, 10-12 share 201/202, 13-15 share
    /// 203/204 (the C# range guards, not per-style rows).
    #[test]
    fn w4_g17_the_pot_two_gore_bands_match_the_csharp() {
        let bands = [
            (4, [197, 198]), (5, [197, 198]), (6, [197, 198]),
            (7, [199, 200]), (8, [199, 200]), (9, [199, 200]),
            (10, [201, 202]), (11, [201, 202]), (12, [201, 202]),
            (13, [203, 204]), (14, [203, 204]), (15, [203, 204]),
        ];
        for (style, types) in bands {
            let w = air();
            let mut gore = GorePool::new();
            let mut rand = UnifiedRandom::new(6);
            pot_break_gores(style, 3, 4, &mut gore, &mut rand, &w);
            let got: Vec<i32> = gore.slots()[..2].iter().map(|g| g.gore_type).collect();
            assert_eq!(got, types.to_vec(), "style {style}");
            assert!(!gore.slot(2).active, "style {style} spawns exactly two");
        }
    }

    /// `WorldGen.cs:57480-57483` — styles 16-24 break with NO gores
    /// and draw nothing on the shared stream; unknown styles too.
    #[test]
    fn w4_g17_the_no_gore_styles_spawn_nothing() {
        let w = air();
        for style in [16, 17, 18, 19, 20, 21, 22, 23, 24, 99, -1] {
            let mut gore = GorePool::new();
            let mut rand = UnifiedRandom::new(8);
            pot_break_gores(style, 7, 9, &mut gore, &mut rand, &w);
            assert!(!gore.slots().iter().any(|g| g.active), "style {style}");
            let fresh_r = UnifiedRandom::new(8);
            assert_eq!(rand.peek(), fresh_r.peek(), "style {style} rand");
        }
    }

    /// `WorldGen.cs:57484-57492` — styles 25-27 pick TWO types from
    /// genRand.Next(217,220), styles 28-30 from Next(315,317). `genRand` IS
    /// `Main.rand` (`WorldGen.cs:4349`), so the type draw and the kicks share
    /// `rand` in source order (type first, then the gore's kicks).
    #[test]
    fn w4_g17_the_genrand_pairs_draw_the_type_before_the_kicks() {
        for (style, lo, hi) in [(25, 217, 220), (26, 217, 220), (27, 217, 220),
                                (28, 315, 317), (29, 315, 317), (30, 315, 317)] {
            let w = air();
            let mut gore = GorePool::new();
            let mut rand = UnifiedRandom::new(11);
            pot_break_gores(style, 5, 6, &mut gore, &mut rand, &w);
            let mut twin = UnifiedRandom::new(11);
            for slot in 0..2 {
                let ty = twin.next_range(lo, hi);
                assert_eq!(gore.slot(slot).gore_type, ty, "style {style} slot {slot}");
                assert!((lo..hi).contains(&gore.slot(slot).gore_type));
                let _ky = twin.next_range(10, 31);
                let _kx = twin.next_range(-20, 21);
            }
            assert_eq!(rand.peek(), twin.peek(), "style {style} type+kicks");
            assert!(!gore.slot(2).active, "style {style} spawns exactly two");
        }
    }

    /// `WorldGen.cs:57494-57501` — styles 31-33 roll the COUNT first
    /// (genRand.Next(2,5) → 2..4 gores), then per gore 698+Next(6), all on the
    /// single `Main.rand` stream interleaved with the kicks.
    #[test]
    fn w4_g17_the_genrand_count_roll_precedes_the_types() {
        for style in [31, 32, 33] {
            let w = air();
            let mut gore = GorePool::new();
            let mut rand = UnifiedRandom::new(13);
            pot_break_gores(style, 5, 6, &mut gore, &mut rand, &w);
            let mut twin = UnifiedRandom::new(13);
            let count = twin.next_range(2, 5);
            assert!((2..=4).contains(&count));
            for slot in 0..count as usize {
                let ty = 698 + twin.next_max(6);
                assert_eq!(gore.slot(slot).gore_type, ty, "style {style} slot {slot}");
                assert!((698..=703).contains(&gore.slot(slot).gore_type));
                let _ky = twin.next_range(10, 31);
                let _kx = twin.next_range(-20, 21);
            }
            assert!(!gore.slot(count as usize).active, "style {style} count");
            assert_eq!(rand.peek(), twin.peek(), "style {style} count+types");
        }
    }

    /// `WorldGen.cs:57502-57506` — styles 34-36 spawn the fixed
    /// 1122/1123/1124 trio (no genRand draws, only the kicks).
    #[test]
    fn w4_g17_the_high_style_trio_is_fixed() {
        for style in [34, 35, 36] {
            let w = air();
            let mut gore = GorePool::new();
            let mut rand = UnifiedRandom::new(17);
            pot_break_gores(style, 5, 6, &mut gore, &mut rand, &w);
            let got: Vec<i32> = gore.slots()[..3].iter().map(|g| g.gore_type).collect();
            assert_eq!(got, vec![1122, 1123, 1124], "style {style}");
            let twin = twin_kicks(17, 3);
            assert_eq!(rand.peek(), twin.peek(), "style {style} kicks only");
        }
    }
}
