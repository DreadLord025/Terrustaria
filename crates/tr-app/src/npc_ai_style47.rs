//! Retired (audit 4 c11097 / a04-s106-3) — the aiStyle-47 Golem-fist family is
//! live in `npc.rs`: `47 => self.ai_047_golem_fist_family` →
//! `update_golem_rng`'s `GolemFistLeft`/`GolemFistRight` branch
//! (`AI_047_GolemFist`, `NPC.cs:19280-19554`), the single shipped copy. The old
//! `#[cfg(test)]`-only reference duplicate of `AI_047_GolemFist` and its tests
//! were deleted; the witnesses now drive the live `Npc::update_rng` path, and
//! `main.rs` no longer declares `mod npc_ai_style47;`. This stub keeps the
//! `anchors.txt` row (S1-D-3 aiStyle-47) resolvable — delete both together.




