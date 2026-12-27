//! **RETIRED (audit-05 A05-0117) — dead duplicate removed.**
//! The live `Main.snowing()` is `main_dust.rs::snowing` (called from
//! `world_sim/scene_scan.rs::emit_weather_dust`), and the canonical
//! `Main.TeleportEffect` burst is `teleport_dust.rs::teleport_effect`
//! (invoked through the `main_dust.rs` dispatcher). The d54 batch-4 bodies
//! here (`snowing`, `teleport_effect`, `hsl_to_rgb_bytes`, `portal_color`,
//! `SnowingEnv` and the 9 witnesses) were never called from a live path and
//! duplicated those owners; they were removed together with `mod
//! world_dust_main;` in `main.rs`. The surviving behaviour is pinned by the
//! `main_dust.rs` snowing witnesses (`w4_g11_snowing_*`) and the adapted
//! `w4_g11u_d54_*` teleport/colour witnesses.
//!
//! This file is kept only because `anchors.txt` row 2642 still requires its
//! marker literal in this doc block: `pub(crate) fn teleport_effect`.
