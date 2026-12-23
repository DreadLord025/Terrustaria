//! W4-g56 — the inventory/chest slot glow (`ItemSlot.cs`'s glow arrays).
//!
//! The C# keeps four static arrays: `inventoryGlowTime`/`inventoryGlowHue`
//! (the player grid, contexts 0/2) and `inventoryGlowTimeChest`/
//! `inventoryGlowHueChest` (the open container, contexts 3/4/32). The pieces
//! ported here:
//! * `ItemSlot.SetGlowForChest` (`ItemSlot.cs:480-492`) — the open-time CLEAR:
//!   `PrepareForChest` resizes the chest arrays to `maxItems`, then
//!   `SetGlow(i, -1f, chest: true)` zeroes every slot's time/hue. The
//!   `CoinSlot.ForceSlotState(j, 3, ...)` half rides `coin_slot.rs` (the
//!   caller threads it).
//! * `ItemSlot.SetGlow` (`:494-514`) — the writer: a negative hue clears the
//!   slot, a non-negative hue arms `time = 300` + the hue. The chest flag
//!   selects the array pair.
//! * `ItemSorting.Sort`'s feedback (`ItemSorting.cs:1584-1587`) — the only
//!   non-clear writer: `SetGlow(num5, num4, Main.player[myPlayer].chest !=
//!   -1)` per written-back slot, `num4` the layer-band hue ramp.
//! * `ItemSlot.UpdateInterface`'s decay (`:494-525`) — per frame `time--`,
//!   the hue zeroes at 0 (the chest pair also on `forceClearGlowsOnChest`,
//!   set by `Player.ChestChangeEvents:28771` when the open chest changes to a
//!   world chest `>= 0`); the blocked-pulse loop (`:517-524`) also clears on
//!   the slot's live `Item.IsAir`.
//! * `ItemSlot.Draw`'s tint (`:2287-2310`) — a glowing non-air non-favorited
//!   slot swaps to `Inventory_Back13` and lerps the base colour toward
//!   `hslToRgb(hue, 1, 0.5)` by `t²/2` (`t = time/300`) after byte-scaling
//!   both endpoints by `Main.invAlpha/255` (`Color * float`).
//!
//! Out (recorded): `ItemSorting.FillAmmoFromInventory`'s ammo-row glow
//! (`:1695`, `SetGlow(i, 0.31f, chest: false)`) — the ammo-sort producer is
//! unported; the grid glow array exists for when it lands. The
//! `forceClearGlowsOnChest` flag is modelled on the chest pair only (the C#
//! reads it solely there, `:538`).

use crate::ui::color;
use std::collections::HashMap;

/// `ItemSlot.PulseEffect` (`ItemSlot.cs:225-240`): a blocked-slot red pulse.
/// `time` counts 0..`EFFECT_DURATION`; the draw reads `time / EffectDuration`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BlockedPulse {
    pub(crate) color: [f32; 4],
    pub(crate) time: i32,
}

/// `PulseEffect.EffectDuration` (`ItemSlot.cs:227`).
pub(crate) const BLOCKED_EFFECT_DURATION: i32 = 40;

/// The stride of the port's `(context, local slot)` pulse key: slots stay
/// below 1000 (`ui/inventory.rs` asks contexts 0/1/2/32; `inv::INV` is 50,
/// `COINS`/`AMMO` are 4, `bank::BANK_SLOTS` is 40).
const KEY_STRIDE: i32 = 1000;

/// The port's `(context, local slot)` → key mapping for the pulse map. The C#
/// keys by the global `PlayerItemSlotID` id; the port's arrays are split, so
/// keep the context in the key.
fn blocked_key(context: i32, slot: i32) -> i32 {
    context * KEY_STRIDE + slot
}

/// `ItemSlot.inventoryGlowTime`'s arm value (`ItemSlot.cs:505`/`:511`).
const GLOW_TIME: i32 = 300;
/// The player grid's glow-array length (`ItemSlot.cs:360-361`, `new int[58]`).
const GRID_LEN: usize = 58;

/// The four glow arrays (`ItemSlot.cs:302-304` + the static ctor `:360-361`).
/// The chest pair starts at the 58-slot default and grows to the open
/// container's `maxItems` (`PrepareForChest`, `:467-478`); the port keeps a
/// `Vec` so a 40-slot bank/vault and a resized world chest both fit.
#[derive(Clone, Debug)]
pub(crate) struct GlowState {
    /// `inventoryGlowTime[58]` — the player grid (contexts 0/2).
    pub(crate) grid_time: [i32; GRID_LEN],
    /// `inventoryGlowHue[58]`.
    pub(crate) grid_hue: [f32; GRID_LEN],
    /// `inventoryGlowTimeChest` — the open container (contexts 3/4/32).
    pub(crate) chest_time: Vec<i32>,
    /// `inventoryGlowHueChest`.
    pub(crate) chest_hue: Vec<f32>,
    /// `ItemSlot.forceClearGlowsOnChest` (`ItemSlot.cs:310`) — set by
    /// `ChestChangeEvents` (`Player.cs:28771`), consumed by the decay.
    pub(crate) force_clear_chest: bool,
    /// `ItemSlot.playerSlotPulseEffects` (`ItemSlot.cs:306`) keyed by the
    /// VANILLA inventory slot id (K1-23): the blocked-slot red pulses.
    pub(crate) blocked: HashMap<i32, BlockedPulse>,
}

impl Default for GlowState {
    fn default() -> Self {
        Self {
            grid_time: [0; GRID_LEN],
            grid_hue: [0.0; GRID_LEN],
            // The static ctor's `new int[58]`/`new float[58]` (`:360-361`).
            chest_time: vec![0; GRID_LEN],
            chest_hue: vec![0.0; GRID_LEN],
            force_clear_chest: false,
            blocked: HashMap::new(),
        }
    }
}

impl GlowState {
    /// `ItemSlot.PrepareForChest` (`ItemSlot.cs:467-478`): grow the chest
    /// arrays to `maxItems` (never shrink — the C# `Array.Resize` only fires
    /// when `Length < maxItems`).
    pub(crate) fn prepare_for_chest(&mut self, max_items: usize) {
        if self.chest_time.len() < max_items {
            self.chest_time.resize(max_items, 0);
            self.chest_hue.resize(max_items, 0.0);
        }
    }

    /// `ItemSlot.SetGlowForChest` (`ItemSlot.cs:480-492`): the open-time clear
    /// — `PrepareForChest` then `SetGlow(i, -1f, chest: true)` for every slot.
    /// The `CoinSlot.ForceSlotState` half is the caller's (it owns the coin
    /// state). `max_items` is the open container's slot count.
    pub(crate) fn set_glow_for_chest(&mut self, max_items: usize) {
        self.prepare_for_chest(max_items);
        for i in 0..max_items {
            self.set_glow(i, -1.0, true);
        }
    }

    /// `ItemSlot.SetGlow` (`ItemSlot.cs:494-514`): a negative hue clears the
    /// slot (`time = 0`, `hue = 0`), a non-negative hue arms `time = 300` +
    /// the hue. `chest` selects the array pair. Out-of-range indices are
    /// ignored (the C# would throw; the port's callers stay in bounds).
    pub(crate) fn set_glow(&mut self, index: usize, hue: f32, chest: bool) {
        if chest {
            if index >= self.chest_time.len() {
                return;
            }
            if hue < 0.0 {
                self.chest_time[index] = 0;
                self.chest_hue[index] = 0.0;
            } else {
                self.chest_time[index] = GLOW_TIME;
                self.chest_hue[index] = hue;
            }
        } else if index < GRID_LEN {
            // `:509-513` — the grid arm always arms 300 (no negative-hue
            // clear; the C# grid branch has no `hue < 0` test).
            self.grid_time[index] = GLOW_TIME;
            self.grid_hue[index] = hue;
        }
    }

    /// `ItemSlot.UpdateInterface`'s glow decay (`ItemSlot.cs:494-516`): per
    /// frame `time--` on every positive entry; the hue zeroes when the time
    /// hits 0 (the chest pair also on `forceClearGlowsOnChest`, which then
    /// clears). Runs once per game update (`Main.cs:17046`).
    ///
    /// The pulse loop (`ItemSlot.cs:517-524`) also drops an armed pulse once
    /// its slot's live item is air:
    /// `if (pulseEffect.itemInSlot != null && (++playerSlotPulseEffects[k].time >= PulseEffect.EffectDuration || pulseEffect.slotRef.Item.IsAir)) playerSlotPulseEffects[k] = default;`.
    /// The C# `PulseEffect` holds a `SlotReference` into the live array: the
    /// production call (`app/frame.rs` frame head) goes through
    /// [`update_interface_with_air`] with the live `Item.IsAir` predicate; this
    /// false-predicate wrapper remains for the decay-only unit tests below.
    pub(crate) fn update_interface(&mut self) {
        self.update_interface_with_air(|_, _| false);
    }

    /// [`update_interface`] with the C# `pulseEffect.slotRef.Item.IsAir`
    /// check (`ItemSlot.cs:520`): `is_air(context, slot)` reports the live
    /// slot's `Item.IsAir` (`Item.cs:379-389`: `type > 0 ? stack <= 0 : true`,
    /// the port's `item::ItemSlot::is_air`) for the pulse map's
    /// `(context, slot)` key. An air slot's pulse is cleared before its
    /// `EffectDuration` expires, exactly like the C# `= default`.
    pub(crate) fn update_interface_with_air(&mut self, is_air: impl Fn(i32, i32) -> bool) {
        for i in 0..GRID_LEN {
            if self.grid_time[i] > 0 {
                self.grid_time[i] -= 1;
                if self.grid_time[i] == 0 {
                    self.grid_hue[i] = 0.0;
                }
            }
        }
        for j in 0..self.chest_time.len() {
            if self.chest_time[j] > 0 {
                self.chest_time[j] -= 1;
                if self.chest_time[j] == 0 || self.force_clear_chest {
                    self.chest_hue[j] = 0.0;
                }
            }
        }
        self.force_clear_chest = false;
        // `ItemSlot.UpdateInterface`'s pulse decay (`ItemSlot.cs:517-524`):
        // `++time >= EffectDuration || slotRef.Item.IsAir` clears the entry.
        let mut done = Vec::new();
        for (key, p) in self.blocked.iter_mut() {
            p.time += 1;
            let context = key.div_euclid(KEY_STRIDE);
            let slot = key.rem_euclid(KEY_STRIDE);
            if p.time >= BLOCKED_EFFECT_DURATION || is_air(context, slot) {
                done.push(*key);
            }
        }
        for key in done {
            self.blocked.remove(&key);
        }
    }

    /// `ItemSlot.IndicateBlockedSlot` → `AddPulseEffect(slot, (250,40,40,255))`
    /// (`ItemSlot.cs:527-539`). `AddPulseEffect` refuses an AIR slot:
    /// `if (!pulseEffect.itemInSlot.IsAir) { playerSlotPulseEffects[slot.SlotId] = pulseEffect; }`
    /// (`:535-538`). This two-argument arm keeps the existing
    /// `app/netglue.rs` call (which only fires for a stack-bearing item)
    /// until the caller threads the slot's air bit — see
    /// [`add_blocked_pulse_with_air`].
    pub(crate) fn add_blocked_pulse(&mut self, context: i32, slot: i32) {
        self.add_blocked_pulse_with_air(context, slot, false);
    }

    /// [`add_blocked_pulse`] with the `ItemSlot.AddPulseEffect` air refusal
    /// (`ItemSlot.cs:535-538`): an air slot (`is_air = true`) never arms a
    /// pulse.
    pub(crate) fn add_blocked_pulse_with_air(&mut self, context: i32, slot: i32, is_air: bool) {
        if is_air {
            return;
        }
        self.blocked.insert(
            blocked_key(context, slot),
            BlockedPulse {
                color: [250.0 / 255.0, 40.0 / 255.0, 40.0 / 255.0, 1.0],
                time: 0,
            },
        );
    }

    /// The blocked pulse `(colour, t)` for `(context, slot)` (`t = time / 40`),
    /// or `None`.
    pub(crate) fn blocked_pulse(&self, context: i32, slot: i32) -> Option<([f32; 4], f32)> {
        let p = self.blocked.get(&blocked_key(context, slot))?;
        Some((p.color, p.time as f32 / BLOCKED_EFFECT_DURATION as f32))
    }

    /// The chest glow time at `index` (0 when out of range / not glowing).
    pub(crate) fn chest_time_at(&self, index: usize) -> i32 {
        self.chest_time.get(index).copied().unwrap_or(0)
    }

    /// The chest glow hue at `index`.
    pub(crate) fn chest_hue_at(&self, index: usize) -> f32 {
        self.chest_hue.get(index).copied().unwrap_or(0.0)
    }
}

/// `ItemSlot.Draw`'s chest-glow tint (`ItemSlot.cs:2297-2310`): a glowing
/// (`time > 0`) non-air non-favorited slot in context 3/4/32 swaps to
/// `Inventory_Back13` and lerps the base colour toward `hslToRgb(hue, 1, 0.5)`
/// by `t²/2` (`t = time/300`).
///
/// c2484 — the C# pre-scales BOTH endpoints by `num8 = Main.invAlpha / 255f`
/// with XNA's byte-truncating `Color * float`, and only then runs the
/// byte-space `Color.Lerp` (`ItemSlot.cs:2299-2308`):
/// `Color value4 = new Color(130, 62, 102, 255) * num8; if (context == 3)
/// value4 = new Color(104, 52, 52, 255) * num8; Color value5 =
/// Main.hslToRgb(inventoryGlowHueChest[slot], 1f, 0.5f) * num8; ... color2 =
/// Color.Lerp(value4, value5, num9 * num9 / 2f);`. `inv_alpha` is `num8` —
/// the port's `pulse.inventory_back[0]` (`(byte)Main.invAlpha / 255`,
/// `ui/inv_pulse.rs:61-64`). Returns `None` when the slot does not glow (the
/// caller keeps its own background/tint). `time`/`hue` are the slot's
/// glow-array entries.
pub(crate) fn chest_glow_tint_scaled(
    context: i32,
    time: i32,
    hue: f32,
    inv_alpha: f32,
) -> Option<[f32; 4]> {
    if !matches!(context, 3 | 4 | 32) || time <= 0 {
        return None;
    }
    let base: [u8; 4] = if context == 3 {
        [104, 52, 52, 255]
    } else {
        [130, 62, 102, 255]
    };
    let hsl = color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
    let t = time as f32 / GLOW_TIME as f32;
    let amount = t * t / 2.0;
    // `new Color(...) * num8`: byte truncation of each channel BEFORE the
    // byte-space `Color.Lerp` (`ui::color::mul` / `ui::color::lerp`).
    let value4 = color::mul(base, inv_alpha);
    let value5 = color::mul(hsl, inv_alpha);
    Some(color::tint(color::lerp(value4, value5, amount)))
}

/// The unscaled `(invAlpha = 255)` entry point kept for the current
/// `ui/slot.rs` caller, which still post-multiplies the returned tint by
/// `scale_glow_by_inv_alpha`. With `inv_alpha = 1.0` the byte output is
/// identical to the old single Lerp; the C#-exact path is
/// [`chest_glow_tint_scaled`] called with `pulse.inventory_back[0]`
/// (`ItemSlot.cs:2299-2308`).
pub(crate) fn chest_glow_tint(context: i32, time: i32, hue: f32) -> Option<[f32; 4]> {
    chest_glow_tint_scaled(context, time, hue, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SetGlowForChest` (`ItemSlot.cs:480-492`) clears every chest slot and
    /// grows the arrays to `maxItems`; a subsequent `SetGlow` arms 300 + hue.
    #[test]
    fn w4_g56_set_glow_for_chest_clears_and_arms() {
        let mut g = GlowState::default();
        // Arm a slot, then the open-time clear zeroes it.
        g.set_glow(2, 0.4, true);
        assert_eq!(g.chest_time_at(2), 300);
        g.set_glow_for_chest(40);
        assert_eq!(g.chest_time_at(2), 0, "the open clears the glow");
        assert_eq!(g.chest_hue_at(2), 0.0);
        assert!(g.chest_time.len() >= 40, "PrepareForChest grows to maxItems");
        // The sort-feedback writer arms a fresh glow.
        g.set_glow(5, 0.25, true);
        assert_eq!(g.chest_time_at(5), 300);
        assert_eq!(g.chest_hue_at(5), 0.25);
    }

    /// `UpdateInterface`'s decay (`ItemSlot.cs:533-544`): time counts down,
    /// the hue zeroes at 0; `forceClearGlowsOnChest` zeroes the hue early.
    #[test]
    fn w4_g56_the_glow_decays_and_force_clears() {
        let mut g = GlowState::default();
        g.set_glow(0, 0.5, true);
        g.update_interface();
        assert_eq!(g.chest_time_at(0), 299, "one tick of decay");
        assert_eq!(g.chest_hue_at(0), 0.5, "the hue survives while glowing");
        // The force-clear zeroes the hue on the next decay (time still > 0).
        g.force_clear_chest = true;
        g.update_interface();
        assert_eq!(g.chest_hue_at(0), 0.0, "forceClearGlowsOnChest zeroes the hue");
        assert!(!g.force_clear_chest, "the flag consumes");
        // Run the time to 0: the hue stays 0.
        for _ in 0..300 {
            g.update_interface();
        }
        assert_eq!(g.chest_time_at(0), 0);
        assert_eq!(g.chest_hue_at(0), 0.0);
    }

    /// `ItemSlot.Draw`'s chest-glow tint (`:2314-2326`): only contexts 3/4/32
    /// with a positive time glow; the base differs (world chest vs bank/vault)
    /// and the lerp amount is `t²/2`.
    #[test]
    fn w4_g56_the_chest_glow_tint_gates_and_lerps() {
        assert!(chest_glow_tint(0, 300, 0.5).is_none(), "the grid context never glows here");
        assert!(chest_glow_tint(4, 0, 0.5).is_none(), "time 0 does not glow");
        // Full time (t=1): amount = 0.5, the midpoint of base and hsl.
        let full = chest_glow_tint(4, 300, 0.0).expect("the vault glows");
        // hsl(0,1,0.5) = pure red (255,0,0); base (130,62,102).
        // lerp at 0.5: (192,31,51) truncated.
        assert_eq!(full, color::tint([192, 31, 51, 255]));
        // The world chest (3) uses the darker base (104,52,52).
        let chest = chest_glow_tint(3, 300, 0.0).expect("the world chest glows");
        assert_eq!(chest, color::tint([179, 26, 26, 255]));
    }

    /// c2483 — `ItemSlot.UpdateInterface` (`ItemSlot.cs:517-524`) clears a
    /// pulse when the slot's live item is air (`pulseEffect.slotRef.Item.IsAir`)
    /// as well as on `++time >= EffectDuration`, and `AddPulseEffect`
    /// (`:532-539`) refuses an air slot (`if (!pulseEffect.itemInSlot.IsAir)`).
    #[test]
    fn c2483_the_pulse_clears_on_air_and_refuses_air_slots() {
        let mut g = GlowState::default();
        // `AddPulseEffect` refusal: an air slot never arms (`:535-538`).
        g.add_blocked_pulse_with_air(0, 6, true);
        assert!(g.blocked_pulse(0, 6).is_none());
        // Occupied slot arms; one update increments `time` (t = 1/40).
        g.add_blocked_pulse_with_air(0, 5, false);
        g.update_interface_with_air(|_, _| false);
        let (_, t) = g.blocked_pulse(0, 5).expect("occupied slot keeps the pulse");
        assert_eq!(t, 1.0 / 40.0);
        // The slot empties mid-pulse: the next update clears it immediately.
        g.update_interface_with_air(|ctx, slot| ctx == 0 && slot == 5);
        assert!(
            g.blocked_pulse(0, 5).is_none(),
            "IsAir clears the pulse before time expires (:520)"
        );
        // The time arm still clears at 40 ticks.
        g.add_blocked_pulse(1, 2);
        for _ in 0..39 {
            g.update_interface();
        }
        assert!(g.blocked_pulse(1, 2).is_some(), "39 ticks stay armed");
        g.update_interface();
        assert!(g.blocked_pulse(1, 2).is_none(), "++time >= EffectDuration clears");
    }

    /// c2484 — `ItemSlot.Draw` (`ItemSlot.cs:2299-2308`): both endpoints are
    /// `Color * num8 = Main.invAlpha / 255f` byte-truncated BEFORE
    /// `Color.Lerp(value4, value5, num9 * num9 / 2f)`; the old order (Lerp
    /// unscaled, multiply the continuous f32 tint after) was 1 byte off.
    #[test]
    fn c2484_the_chest_glow_prescales_both_endpoints_by_inv_alpha() {
        // num8 = 204/255: vault base (130,62,102,255)*0.8 = (104,49,81,204),
        // red*0.8 = (204,0,0,204); Lerp 0.5 -> (154,24,40,204).
        let scaled = chest_glow_tint_scaled(4, 300, 0.0, 204.0 / 255.0)
            .expect("the vault glows");
        assert_eq!(scaled, color::tint([154, 24, 40, 204]));
        // World-chest base (104,52,52,255)*0.8 = (83,41,41,204); Lerp 0.5 ->
        // (143,20,20,204).
        let chest = chest_glow_tint_scaled(3, 300, 0.0, 204.0 / 255.0)
            .expect("the chest glows");
        assert_eq!(chest, color::tint([143, 20, 20, 204]));
        // `inv_alpha = 1.0` is the unscaled wrapper's exact output.
        assert_eq!(
            chest_glow_tint(4, 300, 0.0),
            chest_glow_tint_scaled(4, 300, 0.0, 1.0)
        );
        assert!(chest_glow_tint_scaled(0, 300, 0.5, 0.8).is_none());
    }
}
