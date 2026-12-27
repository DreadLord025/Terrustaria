//! `Main.SwapRandom`'s named per-stage RNG streams (`Main.cs:3416-3427`).
//!
//! The C# keeps one dictionary on `Main` (`Main.cs:1394`), fills it lazily
//! with `new UnifiedRandom(_sessionRngSeed ^ key.GetHashCode())` per key
//! (`:3424`, `_sessionRngSeed = (int)DateTime.Now.Ticks` at `:1396`) and swaps
//! the entry into `Main.rand` for the duration of a
//! `using (Main.SwapRandom("Key"))` block (`:18012` outer, `:18029-18086` inner
//! stage wrappers, `:18167` SpawnNPC, `WorldGen.cs:72297` UpdateLiquid).
//!
//! **DELIBERATE DEVIATION — the seeding (a13-rng-01-1).** Vanilla keys every
//! stage stream off the process clock XORed with `string.GetHashCode`, i.e. a
//! different, non-reproducible seed per process and per key, and seeds the bare
//! `Main.rand` separately from `DateTime.Now.Ticks` (`Main.cs:6746`). The port
//! instead seeds each stream with the WORLD seed, so a world replays
//! byte-identically from one run to the next (the same contract that makes
//! `world_hash` and the `generation_is_reproducible_for_a_seed` tests
//! meaningful). This is recorded, not accidental: copying `DateTime.Now.Ticks`
//! would make the fixed-step simulation non-deterministic and is explicitly out
//! of scope (ANALYSIS "RNG order contract"; the golden stream tests below pin
//! the world-seed behaviour). The stream SPLIT (one independent `UnifiedRandom`
//! per key, `stream()`/`global()`) is vanilla's, but the port drops BOTH seed
//! halves: all 17 keys and `global()` start from the same raw world seed and
//! emit the IDENTICAL sequence prefix, diverging only by the draws each stage
//! has consumed (C# gives each key `_sessionRngSeed ^ key.GetHashCode()` and
//! seeds `Main.rand` separately, so vanilla's streams are mutually uncorrelated).
//!
//! **The dictionary's lifetime (corrected from the S1-A-2 note):** `Main._rngs`
//! is created once per process in `Main.Initialize()` (`Main.cs:6748`, the
//! same method that seeds the bare `Main.rand` at `:6746`) and no world-load
//! hook clears it — the stage streams persist across worlds within a session.
//! The port matches this: `App::swap_world` carries the live `NamedRngs`
//! registry (the bare-`Main.rand` `global` stand-in included) across the
//! rebuild (a13-rng-01-2; `std::mem::replace` out before the fresh `App::new`,
//! restored after), so a swapped world is indistinguishable from a booted one
//! for RNG state, like the C#.
//!
//! The port needs no swap: `Main.rand` is only ever read through the stream of
//! the stage that is running, so the stage asks the registry for its key and
//! passes the `&mut UnifiedRandom` down. The streams diverge only by how many
//! draws each stage has consumed (or, under a13-rng-01-1, share the same
//! prefix until a stage's draws diverge). [`NamedRngs::global`] stands in for
//! the bare `Main.rand` draws that run outside every swap.

use std::collections::BTreeMap;

use tr_core::UnifiedRandom;

/// The `Main.SwapRandom` keys of the 1.4.6.2 source: the 14 nested stage
/// wrappers of `DoUpdateInWorld_Inner` (`Main.cs:18029-18086`, including
/// `UpdateWorldGen` at `:18082` and `UpdateServerOrClient` at `:18086`) plus
/// the three wrappers outside it: the outer `DoUpdateInWorld` wrapper
/// (`:18012`), the `SpawnNPC` wrapper in `Main.UpdateWorld_SpawnNPCs`
/// (`:18167`) and `UpdateLiquid` (`WorldGen.cs:72297`).
///
/// The research note counted 13 (`docs/research/35-rng-utils.md`) — that is an
/// undercount of the inner block, which has 14; with the three wrappers
/// outside it the total is 17.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RngKey {
    DoUpdateInWorld,
    SpawnNpc,
    SpawnNpcs,
    UpdateDust,
    UpdateFloatingText,
    UpdateGores,
    UpdateItems,
    UpdateLeashedEntities,
    UpdateLiquid,
    UpdateNpcs,
    UpdateParticleSystemsWorld,
    UpdatePlayers,
    UpdatePressurePlates,
    UpdateProjectiles,
    UpdateServerOrClient,
    UpdateTime,
    UpdateWorldGen,
}

impl RngKey {
    /// The exact string literal the C# passes to `Main.SwapRandom`.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            RngKey::DoUpdateInWorld => "DoUpdateInWorld",
            RngKey::SpawnNpc => "SpawnNPC",
            RngKey::SpawnNpcs => "SpawnNPCs",
            RngKey::UpdateDust => "UpdateDust",
            RngKey::UpdateFloatingText => "UpdateFloatingText",
            RngKey::UpdateGores => "UpdateGores",
            RngKey::UpdateItems => "UpdateItems",
            RngKey::UpdateLeashedEntities => "UpdateLeashedEntities",
            RngKey::UpdateLiquid => "UpdateLiquid",
            RngKey::UpdateNpcs => "UpdateNPCs",
            RngKey::UpdateParticleSystemsWorld => "UpdateParticleSystems_World",
            RngKey::UpdatePlayers => "UpdatePlayers",
            RngKey::UpdatePressurePlates => "UpdatePressurePlates",
            RngKey::UpdateProjectiles => "UpdateProjectiles",
            RngKey::UpdateServerOrClient => "UpdateServerOrClient",
            RngKey::UpdateTime => "UpdateTime",
            RngKey::UpdateWorldGen => "UpdateWorldGen",
        }
    }

    /// Every key the decompiled source uses, in alphabetical order.
    pub(crate) const ALL: [RngKey; 17] = [
        RngKey::DoUpdateInWorld,
        RngKey::SpawnNpc,
        RngKey::SpawnNpcs,
        RngKey::UpdateDust,
        RngKey::UpdateFloatingText,
        RngKey::UpdateGores,
        RngKey::UpdateItems,
        RngKey::UpdateLeashedEntities,
        RngKey::UpdateLiquid,
        RngKey::UpdateNpcs,
        RngKey::UpdateParticleSystemsWorld,
        RngKey::UpdatePlayers,
        RngKey::UpdatePressurePlates,
        RngKey::UpdateProjectiles,
        RngKey::UpdateServerOrClient,
        RngKey::UpdateTime,
        RngKey::UpdateWorldGen,
    ];
}

/// W5 arch-dead — the five `Main.SwapRandom` keys whose owning stage is not
/// ported yet (the audit's "7 dead RNG keys" minus `UpdateDust`, which the
/// dust pass now consumes, and `DoUpdateInWorld`, which the world-tick
/// ambient-wind and chest-frames draws now stream). They stay in
/// [`RngKey::ALL`] because the C# dictionary really has them; no production
/// caller asks for them until their stage lands:
/// * `SpawnNpcs` — the batched spawner pass (runs on the growth/sim streams
///   today);
/// * `UpdateFloatingText`, `UpdateLeashedEntities`,
///   `UpdateParticleSystemsWorld` — the systems are not ported;
/// * `UpdateServerOrClient` — the net-mode wrapper around the NPC/projectile
///   passes (the port runs those directly).
///
/// `UpdateDust` is NOT in this set: `app/frame/world.rs::dust_phase` streams
/// `RngKey::UpdateDust` from the registry, matching the C#
/// `SwapRandom("UpdateDust")` block (`Main.cs:18063-18066`).
/// `DoUpdateInWorld` is NOT in this set either: `ambient_wind_phase`
/// (`Main.cs:18091`) and `chest_frames_phase` (`:18090`) stream it from the
/// registry, matching the outer `SwapRandom("DoUpdateInWorld")` block
/// (`Main.cs:18012-18015`, which encloses `DoUpdateInWorld_Inner`).
///
/// Wiring any of these changes a live stream's draw order, which the
/// determinism invariant forbids without a byte-equality proof — so this
/// constant is the documented resolution: reserved, not deleted.
pub(crate) const RESERVED_UNPORTED_STAGES: [RngKey; 5] = [
    RngKey::SpawnNpcs,
    RngKey::UpdateFloatingText,
    RngKey::UpdateLeashedEntities,
    RngKey::UpdateParticleSystemsWorld,
    RngKey::UpdateServerOrClient,
];

/// `Main._rngs` (`Main.cs:1394`): one `UnifiedRandom` per `SwapRandom`
/// key, created on first use and seeded from the world's seed.
///
/// `BTreeMap` rather than the C# `Dictionary` only so iterating the created
/// keys is deterministic (tests/diagnostics); lookup semantics are identical.
pub(crate) struct NamedRngs {
    world_seed: i32,
    streams: BTreeMap<&'static str, UnifiedRandom>,
    /// The bare-`Main.rand` stand-in — deliberately NOT a map entry, so the
    /// `RngKey` pins and `created()` stay honest about the 17 swap keys.
    global: Option<UnifiedRandom>,
}

impl NamedRngs {
    /// An empty registry for a world. Streams are created lazily like the C#
    /// (`Main.cs:3422-3424`).
    pub(crate) fn new(world_seed: i32) -> Self {
        Self {
            world_seed,
            streams: BTreeMap::new(),
            global: None,
        }
    }

    /// The port's explicit form of a world-load stream restart, unit-tested
    /// for a future in-place load. Production does not rebuild `NamedRngs`:
    /// `App::swap_world` carries the live registry across the rebuild
    /// (a13-rng-01-2; `mod.rs`), matching the C# — `Main._rngs` is created
    /// once per process (`Main.cs:6748`, `Initialize()`) and persists across
    /// worlds; see the module comment.
    #[allow(dead_code)]
    pub(crate) fn reset(&mut self, world_seed: i32) {
        self.world_seed = world_seed;
        self.streams.clear();
        self.global = None;
    }

    /// A09-0155 — re-point a carried registry at the new world's seed without
    /// disturbing the live streams: `App::swap_world` carries `NamedRngs`
    /// across the rebuild (a13-rng-01-2, `Main.cs:6748`), but the port seeds
    /// each stream first created from the WORLD seed (a13-rng-01-1), unlike
    /// the C# per-key `_sessionRngSeed ^ key.GetHashCode()` (`Main.cs:3424`)
    /// which never depends on the old world. Without this the boot sentinel
    /// world leaves `world_seed == 0`, so every stream (and the lazy
    /// `global`) first created after the swap would stay on seed 0 instead
    /// of the new world's seed. Existing streams keep their positions.
    pub(crate) fn set_world_seed(&mut self, world_seed: i32) {
        self.world_seed = world_seed;
    }

    /// `Main.SwapRandom(key)` without the swap: returns the key's stream,
    /// creating it on first use. The C# seed is
    /// `_sessionRngSeed ^ key.GetHashCode()` (`Main.cs:3424`, with
    /// `_sessionRngSeed = (int)DateTime.Now.Ticks`, `:1396`) — a different seed
    /// per key, so the 17 streams are mutually uncorrelated. The port drops BOTH
    /// halves: it seeds every key with the bare world seed, so all 17 streams
    /// (and [`Self::global`]) start from the same integer and emit the IDENTICAL
    /// sequence prefix, diverging only by how many draws each stage has consumed
    /// (the a13-rng-01-1 deviation, module doc; pinned by
    /// `every_stream_is_seeded_with_the_world_seed` /
    /// `all_streams_and_global_share_one_world_seed`). Restoring the per-key XOR
    /// deterministically (`world_seed ^ stable_hash(key.name())`) is a
    /// cross-file re-baseline of every seeded stream, not a local edit.
    pub(crate) fn stream(&mut self, key: RngKey) -> &mut UnifiedRandom {
        let seed = self.world_seed;
        self.streams
            .entry(key.name())
            .or_insert_with(|| UnifiedRandom::new(seed))
    }

    /// The bare-`Main.rand` stand-in: one shared stream for the draws that run
    /// outside every `SwapRandom` block in the C# (ambience, chat commands,
    /// reforge, char-creation randomize — all consumers share it, reproducing
    /// the C# interleave).
    ///
    /// Deviation (research §4): the C# bare stream is seeded
    /// `new UnifiedRandom((int)DateTime.Now.Ticks)` (`Main.cs:6746`) and never
    /// re-seeded — non-reproducible; the port seeds it with the world seed so
    /// sessions stay deterministic. Because the swap keys take the SAME bare
    /// world seed (`stream`), the global stand-in is currently a clone of every
    /// named stream, not an independent sequence (a13-rng-01-1; see `stream`).
    /// Lazily created on first use, like the swap keys.
    pub(crate) fn global(&mut self) -> &mut UnifiedRandom {
        let seed = self.world_seed;
        self.global.get_or_insert_with(|| UnifiedRandom::new(seed))
    }

    /// Whether the key's stream has been instantiated yet.
    #[allow(dead_code)]
    pub(crate) fn is_created(&self, key: RngKey) -> bool {
        self.streams.contains_key(key.name())
    }

    /// The keys created so far, in name order (diagnostics/tests).
    #[allow(dead_code)]
    pub(crate) fn created(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.streams.keys().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::{NamedRngs, RngKey, RESERVED_UNPORTED_STAGES};
    use tr_core::UnifiedRandom;

    /// The literals `Main.SwapRandom` is called with (alphabetical, matching
    /// `RngKey::ALL`), transcribed from `decompiled/Terraria/Main.cs:18012-18167`
    /// (outer `DoUpdateInWorld` at `:18012`, 14 inner wrappers at `:18029-18086`,
    /// `SpawnNPC` at `:18167` in `Main.UpdateWorld_SpawnNPCs`) and
    /// `decompiled/Terraria/WorldGen.cs:72297` (`UpdateLiquid`).
    const CSHARP_KEYS: [&str; 17] = [
        "DoUpdateInWorld",
        "SpawnNPC",
        "SpawnNPCs",
        "UpdateDust",
        "UpdateFloatingText",
        "UpdateGores",
        "UpdateItems",
        "UpdateLeashedEntities",
        "UpdateLiquid",
        "UpdateNPCs",
        "UpdateParticleSystems_World",
        "UpdatePlayers",
        "UpdatePressurePlates",
        "UpdateProjectiles",
        "UpdateServerOrClient",
        "UpdateTime",
        "UpdateWorldGen",
    ];

    /// The first eight `Next()` values of `new UnifiedRandom(42)`, generated by
    /// running the decompiled `UnifiedRandom.cs` under `dotnet` (the same vector
    /// `tr-core::unified_random`'s `GOLDEN_42` pins). Every registry stream is
    /// seeded with the world seed, so each one must reproduce this prefix.
    const GOLDEN_42: [i32; 8] = [
        1434747710, 302596119, 269548474, 1122627734, 361709742, 563913476, 1555655117, 1101493307,
    ];

    #[test]
    fn the_registry_uses_the_csharp_key_names() {
        let names: Vec<&str> = RngKey::ALL.iter().map(|k| k.name()).collect();
        assert_eq!(names, CSHARP_KEYS, "keys must match Main.cs's literals");
        // No duplicate keys: a duplicate would silently share one stream.
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "duplicate SwapRandom key");
    }

    /// W5 arch-dead — the audit's dead keys minus `UpdateDust` (now consumed
    /// by `dust_phase`) and `DoUpdateInWorld` (now consumed by
    /// `ambient_wind_phase`/`chest_frames_phase`) are the documented reserved
    /// set (unported stages), all real names, no duplicates.
    #[test]
    fn the_unported_stage_keys_are_reserved_and_documented() {
        assert_eq!(RESERVED_UNPORTED_STAGES.len(), 5);
        let mut names: Vec<&str> = RESERVED_UNPORTED_STAGES.iter().map(|k| k.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 5, "reserved key duplicate");
        for key in RESERVED_UNPORTED_STAGES {
            assert!(
                RngKey::ALL.contains(&key),
                "{} must stay in the C# source's key set",
                key.name()
            );
        }
    }

    #[test]
    fn every_stream_is_seeded_with_the_world_seed() {
        // The a13-rng-01-1 deviation: vanilla seeds each key with
        // `_sessionRngSeed ^ key.GetHashCode()` (clock-derived); the port
        // pins the world seed so a world replays identically (module doc).
        let mut rngs = NamedRngs::new(42);
        for key in RngKey::ALL {
            let got: Vec<i32> = (0..GOLDEN_42.len())
                .map(|_| rngs.stream(key).next())
                .collect();
            assert_eq!(got, GOLDEN_42, "{} stream's C# prefix", key.name());
        }
    }

    /// The a13-rng-01-1 consequence pinned explicitly: the port drops the C#
    /// per-key XOR (`_sessionRngSeed ^ key.GetHashCode()`, `Main.cs:3424`), so
    /// all 17 swap streams AND the bare-`Main.rand` stand-in start from the
    /// same world seed and emit the identical prefix (C# seeds each key, and
    /// bare `Main.rand` at `:6746`, separately). If the seeding is ever given
    /// the C# per-key mix, this witness is the one to flip.
    #[test]
    fn all_streams_and_global_share_one_world_seed() {
        let mut rngs = NamedRngs::new(42);
        let first = UnifiedRandom::new(42).next();
        for key in RngKey::ALL {
            assert_eq!(
                rngs.stream(key).next(),
                first,
                "{} is a clone of the raw world seed (a13-rng-01-1)",
                key.name()
            );
        }
        // The bare-`Main.rand` stand-in takes the same seed, not its own.
        assert_eq!(rngs.global().next(), first, "global is seeded like the keys");
        // A different world still replays deterministically (only the value
        // differs, not the shared-seed rule).
        let mut other = NamedRngs::new(7);
        let other_first = UnifiedRandom::new(7).next();
        assert_ne!(other_first, first);
        assert_eq!(other.stream(RngKey::UpdateNpcs).next(), other_first);
        assert_eq!(other.global().next(), other_first);
    }

    #[test]
    fn streams_are_independent() {
        const DRAWS: usize = 5;
        let mut rngs = NamedRngs::new(42);
        let items: Vec<i32> = (0..DRAWS)
            .map(|_| rngs.stream(RngKey::UpdateItems).next())
            .collect();
        assert_eq!(items, GOLDEN_42[..DRAWS]);

        // Drawing from UpdateItems must not advance any other stage: each key
        // starts its own `UnifiedRandom` (the split is vanilla's; the seed is
        // the shared raw world seed, not vanilla's `_sessionRngSeed ^ key hash`,
        // so the other stages restart the same prefix, a13-rng-01-1).
        assert_eq!(rngs.stream(RngKey::UpdateNpcs).next(), GOLDEN_42[0]);
        assert_eq!(rngs.stream(RngKey::UpdateTime).next(), GOLDEN_42[0]);
    }

    #[test]
    fn asking_twice_continues_the_same_stream() {
        let mut rngs = NamedRngs::new(42);
        assert_eq!(rngs.stream(RngKey::UpdateProjectiles).next(), GOLDEN_42[0]);
        // Second call returns the same instance (the C# dictionary entry), not
        // a fresh one.
        assert_eq!(rngs.stream(RngKey::UpdateProjectiles).next(), GOLDEN_42[1]);
    }

    #[test]
    fn keys_are_created_lazily() {
        let mut rngs = NamedRngs::new(1);
        assert_eq!(
            rngs.created().count(),
            0,
            "no stream exists before first use"
        );
        rngs.stream(RngKey::UpdateGores);
        assert!(rngs.is_created(RngKey::UpdateGores));
        assert!(!rngs.is_created(RngKey::UpdateItems));
        assert_eq!(rngs.created().collect::<Vec<_>>(), vec!["UpdateGores"]);
    }

    #[test]
    fn reset_restarts_every_stream_from_the_new_seed() {
        let mut rngs = NamedRngs::new(42);
        rngs.stream(RngKey::UpdateItems).next();
        rngs.stream(RngKey::UpdateNpcs).next();
        rngs.reset(7);

        assert_eq!(rngs.created().count(), 0, "reset clears the dictionary");
        let first = UnifiedRandom::new(7).next();
        assert_eq!(rngs.stream(RngKey::UpdateItems).next(), first);
        assert_eq!(rngs.stream(RngKey::UpdateNpcs).next(), first);
    }

    /// DW-1.3: `global()` is created lazily, seeded with the world seed, and
    /// shared — every caller continues the same stream (the C# bare
    /// `Main.rand` interleave).
    #[test]
    fn global_is_lazily_created_world_seed_seeded_and_shared() {
        let mut rngs = NamedRngs::new(42);
        assert_eq!(
            rngs.created().count(),
            0,
            "nothing exists before first use"
        );
        // First draw replays the seed-42 golden prefix — the world seed, not
        // a clock seed (the C#'s `DateTime.Now.Ticks` is the recorded
        // deviation).
        assert_eq!(rngs.global().next(), GOLDEN_42[0]);
        assert_eq!(rngs.global().next(), GOLDEN_42[1], "same stream continues");
        // A fresh registry for the same world replays it — the seeding is a
        // pure function of the world seed.
        let mut again = NamedRngs::new(42);
        assert_eq!(again.global().next(), GOLDEN_42[0]);
        // A different world seeds differently.
        let mut other = NamedRngs::new(7);
        assert_ne!(other.global().next(), GOLDEN_42[0]);
    }

    /// DW-1.3: the global stream is NOT a `SwapRandom` key — it must not
    /// appear in `created()` and must not touch the 17 named streams.
    #[test]
    fn global_is_not_a_swap_random_key() {
        let mut rngs = NamedRngs::new(42);
        rngs.global().next();
        assert_eq!(
            rngs.created().collect::<Vec<_>>(),
            Vec::<&str>::new(),
            "the global stream stays out of the key map"
        );
        // The named keys are untouched by global draws.
        assert_eq!(rngs.stream(RngKey::UpdateWorldGen).next(), GOLDEN_42[0]);
        // And the reset clears it too.
        rngs.reset(1);
        assert_eq!(
            rngs.created().collect::<Vec<_>>(),
            Vec::<&str>::new(),
            "reset clears the global stream as well"
        );
    }

    /// A09-0155 — a carried registry keeps its live streams' positions
    /// (a13-rng-01-2), but streams (and the lazy `global`) first created
    /// after the swap must seed from the NEW world's seed, not the boot
    /// sentinel world's 0 (`Main.cs:6748`, `:3424`; `WorldGen.cs:11170`).
    #[test]
    fn a09_0155_set_world_seed_reseeds_only_not_yet_created_streams() {
        let mut rngs = NamedRngs::new(0);
        let mut seed0 = UnifiedRandom::new(0);
        assert_eq!(rngs.stream(RngKey::UpdateItems).next(), seed0.next());
        rngs.set_world_seed(42);
        // Existing stream continues from where it was (seed 0, draw #2).
        assert_eq!(rngs.stream(RngKey::UpdateItems).next(), seed0.next());
        // Not-yet-created stage and the lazy global take the new world seed.
        let first42 = UnifiedRandom::new(42).next();
        assert_eq!(rngs.stream(RngKey::UpdateNpcs).next(), first42);
        assert_eq!(rngs.global().next(), first42);

        // An already-created global keeps its live position too.
        let mut booted = NamedRngs::new(0);
        let mut seed0_global = UnifiedRandom::new(0);
        assert_eq!(booted.global().next(), seed0_global.next());
        booted.set_world_seed(99);
        assert_eq!(booted.global().next(), seed0_global.next());
        assert_eq!(
            booted.stream(RngKey::UpdateGores).next(),
            UnifiedRandom::new(99).next()
        );
    }
}
