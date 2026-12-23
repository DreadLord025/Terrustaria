//! The `MechSpawn` caps — `NPC.MechSpawn` (`NPC.cs:7454-7542`) and
//! `Item.MechSpawn` (`Item.cs:41576-41606`): the same-type entity counts
//! within the distance rings must stay under 3 (near), 6 (mid) and 10
//! (global). The NPC rings are 200/600 px, the item rings 300/800 px.
//!
//! The M7-WIRE-2 request carries the C# ids to cap on (`cap_ids` — the
//! spawn id itself when empty, plus the seasonal item ids and style 63's
//! 165 veto), and the app counts its entities through their C# ids.

/// `NPC.MechSpawn` (`NPC.cs:7454-7542`) — the implementation lives in
/// [`tr_core::wiring::npc_mech_spawn`] so the core's style-28 statue arm can
/// run its cap inline against the app-stamped NPC snapshot
/// (`Wiring.cs:2426-2431`). `entities` yields the active NPCs' positions and
/// C# NPC ids; `cap_ids` is the request's cap list (an empty list means "cap
/// on `request_id`"). Kept as the app-side entry for the other `MechSpawn`
/// gates (the statue Npc/Item drains).
pub fn npc_mech_spawn<I>(entities: I, cap_ids: &[u16], request_id: u16, x: f32, y: f32) -> bool
where
    I: IntoIterator<Item = (f32, f32, u16)>,
{
    tr_core::wiring::npc_mech_spawn(entities, cap_ids, request_id, x, y)
}

/// `Item.MechSpawn` (`Item.cs:41576-41606`): the item rings are 300/800 px and
/// there are no groups — each cap id must pass on its own exact type count.
pub fn item_mech_spawn<I>(items: I, cap_ids: &[u16], request_id: u16, x: f32, y: f32) -> bool
where
    I: IntoIterator<Item = (f32, f32, u16)>,
{
    let mut ids: Vec<u16> = cap_ids.to_vec();
    if ids.is_empty() {
        ids.push(request_id);
    }
    let positions: Vec<(f32, f32, u16)> = items.into_iter().collect();
    for id in ids {
        let (mut global, mut near, mut mid) = (0u32, 0u32, 0u32);
        for &(ix, iy, itype) in &positions {
            if itype != id {
                continue;
            }
            global += 1;
            let dist = ((ix - x).powi(2) + (iy - y).powi(2)).sqrt();
            if dist < 300.0 {
                near += 1;
            }
            if dist < 800.0 {
                mid += 1;
            }
        }
        if near >= 3 || mid >= 6 || global >= 10 {
            return false;
        }
    }
    true
}
