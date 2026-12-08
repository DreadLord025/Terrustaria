//! The `MechSpawn` caps — `NPC.MechSpawn` (`NPC.cs:7420-7506`) and
//! `Item.MechSpawn` (`Item.cs:49385-49406`): the same-type entity counts
//! within the distance rings must stay under 3 (near), 6 (mid) and 10
//! (global). The NPC rings are 200/600 px, the item rings 300/800 px.
//!
//! The M7-WIRE-2 request carries the C# ids to cap on (`cap_ids` — the
//! spawn id itself when empty, plus the seasonal item ids and style 63's
//! 165 veto), and the app counts its entities through their C# ids.

/// `NPC.MechSpawn`'s per-NPC membership test (`NPC.cs:7428-7483`): the
/// request id selects a family arm — an `else if` chain, so only the ids
/// named on the request side broaden — and the exact type always matches
/// first. The dragonfly arm is `NPCID.Sets.IsDragonfly[type]` on both
/// sides: the seven ids 595-601 (`NPCID.cs:10431`).
fn mech_spawn_matches(request: u16, npc_type: u16) -> bool {
    if npc_type == request {
        return true;
    }
    match request {
        74 | 297 | 298 => matches!(npc_type, 74 | 297 | 298), // the birds
        46 | 540 | 303 | 337 => matches!(npc_type, 46 | 540 | 303 | 337), // the bunnies
        362 | 364 => matches!(npc_type, 362 | 363 | 364 | 365), // the ducks
        602 => matches!(npc_type, 602 | 603),                 // the seagulls
        608 => matches!(npc_type, 608 | 609),
        616 | 617 => matches!(npc_type, 616 | 617),           // the turtles
        // `else if (type == 55 && Main.npc[i].type == 230)`: the exact 55
        // already matched above, so this arm adds only the gold variant.
        55 => npc_type == 230,
        // `NPCID.Sets.IsDragonfly[type] && NPCID.Sets.IsDragonfly[npc.type]`.
        _ => is_dragonfly(request) && is_dragonfly(npc_type),
    }
}

/// `NPCID.Sets.IsDragonfly` (`NPCID.cs:10431`): ids 595-601.
fn is_dragonfly(id: u16) -> bool {
    matches!(id, 595 | 596 | 597 | 598 | 599 | 600 | 601)
}

/// `NPC.MechSpawn` (`NPC.cs:7420-7506`): `entities` yields the active NPCs'
/// positions and C# NPC ids. `cap_ids` is the request's cap list — the C#
/// `MechSpawn` argument for every id in it must pass (an empty list means
/// "cap on `request_id`"). The distance is measured from the entity's
/// `position` (the port's `n.x/n.y` top-left, as in the C#).
pub fn npc_mech_spawn<I>(entities: I, cap_ids: &[u16], request_id: u16, x: f32, y: f32) -> bool
where
    I: IntoIterator<Item = (f32, f32, u16)>,
{
    let mut ids: Vec<u16> = cap_ids.to_vec();
    if ids.is_empty() {
        ids.push(request_id);
    }
    // Collect the entity positions once — every cap id scans the same list.
    let positions: Vec<(f32, f32, u16)> = entities.into_iter().collect();
    for id in ids {
        let (mut global, mut near, mut mid) = (0u32, 0u32, 0u32);
        for &(ex, ey, etype) in &positions {
            if !mech_spawn_matches(id, etype) {
                continue;
            }
            global += 1;
            let dist = ((ex - x).powi(2) + (ey - y).powi(2)).sqrt();
            if dist < 200.0 {
                near += 1;
            }
            if dist < 600.0 {
                mid += 1;
            }
        }
        if near >= 3 || mid >= 6 || global >= 10 {
            return false;
        }
    }
    true
}

/// `Item.MechSpawn` (`Item.cs:49385-49406`): the item rings are 300/800 px and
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
