//! The forest background-set animation and change-flash caches (W4-g70):
//! `Main.DoUpdate_AnimateBackgrounds` (`Main.cs:19930-20015`) and
//! `WorldGen.BackgroundsCache` (`GameContent/BackgroundChangeFlashInfo.cs`).
//! Both are update-side: the draw path only reads their resolved ids/powers.

/// `Main.bgFrame[bgIndex]` / `Main.bgFrameCounter[bgIndex]` for the four
/// forest slots (bg indexes 0/10/11/12 — the array is indexed by the
/// *front-layer* slot, but only these four entries are ever touched).
#[derive(Default)]
pub(crate) struct ForestBgAnimation {
    pub frame: [u32; 4],
    pub frame_counter: [u32; 4],
}

impl ForestBgAnimation {
    /// `DoUpdate_AnimateBackgrounds` (`Main.cs:19930-19936`): one
    /// `UpdateForest` per slot, in slot order 0, 10, 11, 12.
    pub fn update(&mut self, hills: &mut [[i32; 2]; 4]) {
        for i in 0..4 {
            self.update_forest(i, &mut hills[i]);
        }
    }

    /// `DoUpdate_AnimateBackgrounds_UpdateForest` (`Main.cs:19938-20015`).
    /// Two independent arms: the 94/114-116 near-hill family (which also
    /// rewrites the FAR hill to the 93/168-170 row) and the 180-183 near-hill
    /// family (near only). The gate reads the CURRENT `bgSet[1]`, so once the
    /// first arm has rewritten it out of 180..183 the second arm no-ops.
    fn update_forest(&mut self, i: usize, bg_set: &mut [i32; 2]) {
        // `Main.cs:19940-19984`: the 94-family arm.
        if bg_set[1] == 94 || (114..=116).contains(&bg_set[1]) {
            self.frame_counter[i] += 1;
            if self.frame_counter[i] >= 6 {
                self.frame_counter[i] = 0;
                self.frame[i] += 1;
                if self.frame[i] >= 4 {
                    self.frame[i] = 0;
                }
            }
            bg_set[1] = match self.frame[i] {
                0 => 94,
                1 => 114,
                2 => 115,
                _ => 116,
            };
            bg_set[0] = match self.frame[i] {
                0 => 93,
                1 => 168,
                2 => 169,
                _ => 170,
            };
        }
        // `Main.cs:19985-20014`: the 180-family arm (early return in C#).
        if !(180..=183).contains(&bg_set[1]) {
            return;
        }
        self.frame_counter[i] += 1;
        if self.frame_counter[i] >= 6 {
            self.frame_counter[i] = 0;
            self.frame[i] += 1;
            if self.frame[i] >= 4 {
                self.frame[i] = 0;
            }
        }
        bg_set[1] = match self.frame[i] {
            0 => 180,
            1 => 181,
            2 => 182,
            _ => 183,
        };
    }
}

/// The live hill ids: `Main.treeMntBGSet1..4` as `setBG` left them, stepped
/// by the animation each update. Kept beside the styles on `App` because the
/// animation mutates the ids in place (`bgSet[1] = 94` etc.), exactly like
/// the C# statics.
pub(crate) fn hills_from_styles(styles: &[u8; 4]) -> [[i32; 2]; 4] {
    std::array::from_fn(|i| tr_core::world::World::forest_bg_set(styles[i] as i32).0)
}

/// `WorldGen.BackgroundsCache` (`BackgroundChangeFlashInfo.cs:5-58`): the
/// 13-area variation snapshot and its change flash. The C# `UpdateCache`
/// runs only from the tail of `WorldGen.RandomizeBackgroundBasedOnPlayer`
/// (`WorldGen.cs:7892`, called by the WorldGlobe projectile 869,
/// `Projectile.cs:75139-75140`) and when the net world-info arrives
/// (`MessageBuffer.cs:557`); `ValueChanged` latches only when
/// `!Main.gameMenu` (`BackgroundChangeFlashInfo.cs:38-44`).
///
/// **Port status (c2651 / c2327 / c23793):** the boot snapshot was removed —
/// C# never calls `UpdateCache` at world load, and `Main.gameMenu` is true
/// there anyway. Both in-game C# call sites are wired: the net world-info
/// path (`App::apply_world_info_repush`, `MessageBuffer.cs:557`, carrying the
/// `!Main.gameMenu` gate) and the WorldGlobe projectile 869 death arm
/// (`Projectile.cs:75139` → `WorldGen.RandomizeBackgroundBasedOnPlayer`,
/// `WorldGen.cs:7740-7893`, whose tail `:7892` is the cache refresh; the
/// pool's `pending_worldgen_bg_resync` flag drains it in
/// `world_sim::projectiles::update_projectiles` with `game_menu = false`).
/// `UpdateFlashValues` decays every power 0.05 per update (`Main.cs:17493`);
/// the draw path reads `GetFlashPower` through `DrawSurfaceBG_DrawChangeOverlay`
/// (`Main.cs:62780-62789`).
#[derive(Default)]
pub(crate) struct BackgroundChangeFlash {
    variations: [i32; 13],
    flash_power: [f32; 13],
}

impl BackgroundChangeFlash {
    /// `UpdateCache` (`BackgroundChangeFlashInfo.cs:11-26`): the area order
    /// is treeBG1..4, corrupt, jungle, snow, hallow, crimson, desert, ocean,
    /// mushroom, underworld. `game_menu` is the C# `Main.gameMenu` static
    /// (`ValueChanged` skips the latch while it is true, `:38-44`).
    pub fn update_cache(&mut self, world: &tr_core::world::World, game_menu: bool) {
        let values = [
            world.forest_bg_styles[0] as i32,
            world.forest_bg_styles[1] as i32,
            world.forest_bg_styles[2] as i32,
            world.forest_bg_styles[3] as i32,
            world.corrupt_bg_style as i32,
            world.jungle_bg_style as i32,
            world.snow_bg_style as i32,
            world.hallow_bg_style as i32,
            world.crimson_bg_style as i32,
            world.desert_bg_style as i32,
            world.ocean_bg_style as i32,
            world.mushroom_bg_style as i32,
            world.underworld_bg_style as i32,
        ];
        for (area, &value) in values.iter().enumerate() {
            self.update_variation(area, value, game_menu);
        }
    }

    /// `UpdateVariation` + `ValueChanged` (`:28-44`): a changed variation
    /// latches the power to 1 only when `!Main.gameMenu`
    /// (`BackgroundChangeFlashInfo.cs:40`); the cached variation is always
    /// updated.
    fn update_variation(&mut self, area: usize, value: i32, game_menu: bool) {
        let old = self.variations[area];
        self.variations[area] = value;
        if old != value && !game_menu {
            self.flash_power[area] = 1.0;
        }
    }

    /// `UpdateFlashValues` (`:46-52`): `Clamp(power - 0.05, 0, 1)` per area.
    pub fn update_flash_values(&mut self) {
        for p in &mut self.flash_power {
            *p = (*p - 0.05).clamp(0.0, 1.0);
        }
    }

    /// `GetFlashPower` (`:54-57`).
    pub fn get_flash_power(&self, area: usize) -> f32 {
        self.flash_power[area]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DoUpdate_AnimateBackgrounds_UpdateForest`'s 94-family arm: the frame
    /// advances every 6 ticks, wraps at 4, and rewrites BOTH hill slots
    /// (`Main.cs:19940-19984`).
    #[test]
    fn the_94_family_steps_both_hills_every_six_ticks() {
        let mut anim = ForestBgAnimation::default();
        let mut hills = [[7i32, 94], [7, 8], [7, 8], [7, 8]];
        // Tick 1..5 hold frame 0; tick 6 lands frame 1.
        for _ in 0..5 {
            anim.update(&mut hills);
            assert_eq!(hills[0], [93, 94]);
        }
        anim.update(&mut hills);
        assert_eq!(hills[0], [168, 114]);
        for _ in 0..6 {
            anim.update(&mut hills);
        }
        assert_eq!(hills[0], [169, 115]);
        for _ in 0..6 {
            anim.update(&mut hills);
        }
        assert_eq!(hills[0], [170, 116]);
        for _ in 0..6 {
            anim.update(&mut hills);
        }
        // The wrap: frame 3 -> 0, counter back to 0.
        assert_eq!(hills[0], [93, 94]);
        assert_eq!(anim.frame[0], 0);
        assert_eq!(anim.frame_counter[0], 0);
    }

    /// The 180-family arm rewrites only the near hill, and the 94 arm's gate
    /// reads the CURRENT id — a style-8 set (179/180) never grows a far row
    /// (`Main.cs:19985-20014`).
    #[test]
    fn the_180_family_keeps_the_far_hill() {
        let mut anim = ForestBgAnimation::default();
        let mut hills = [[179i32, 180], [7, 8], [7, 8], [7, 8]];
        for _ in 0..6 {
            anim.update(&mut hills);
        }
        assert_eq!(hills[0], [179, 181]);
        for _ in 0..18 {
            anim.update(&mut hills);
        }
        assert_eq!(hills[0], [179, 180]);
    }

    /// A non-animated near hill (style 0's `8`) burns no counter and stays.
    #[test]
    fn a_static_hill_is_untouched() {
        let mut anim = ForestBgAnimation::default();
        let mut hills = [[7i32, 8], [7, 8], [7, 8], [7, 8]];
        for _ in 0..100 {
            anim.update(&mut hills);
        }
        assert_eq!(hills[0], [7, 8]);
        assert_eq!(anim.frame_counter[0], 0);
    }

    /// `hills_from_styles` resolves through `SetForestBGSet`.
    #[test]
    fn hills_resolve_from_the_four_styles() {
        let hills = hills_from_styles(&[0, 4, 8, 13]);
        assert_eq!(hills, [[7, 8], [93, 94], [179, 180], [7, -1]]);
    }

    /// `BackgroundChangeFlashInfo`: a variation change latches 1, the decay
    /// is 0.05/update clamped at 0, and an unchanged cache update pays no
    /// flash (`BackgroundChangeFlashInfo.cs:28-52`).
    #[test]
    fn the_flash_latches_on_change_and_decays_by_five_hundredths() {
        let mut cache = BackgroundChangeFlash::default();
        let mut w = tr_core::world::World::new("t".into(), 40, 40);
        cache.update_cache(&w, false); // first snapshot: all zeros, no change
        assert_eq!(cache.get_flash_power(0), 0.0);
        w.forest_bg_styles[0] = 1;
        cache.update_cache(&w, false);
        assert_eq!(cache.get_flash_power(0), 1.0);
        assert_eq!(cache.get_flash_power(1), 0.0);
        // 20 updates drain it exactly to 0; the 21st clamps.
        for _ in 0..20 {
            cache.update_flash_values();
        }
        assert_eq!(cache.get_flash_power(0), 0.0);
        cache.update_flash_values();
        assert_eq!(cache.get_flash_power(0), 0.0);
        // Re-snapshotting the same styles pays nothing.
        cache.update_cache(&w, false);
        assert_eq!(cache.get_flash_power(0), 0.0);
    }

    /// The area order of `UpdateCache`: forest slots first, then the nine
    /// variants at their C# areas (corrupt 4, jungle 5, snow 6, hallow 7,
    /// crimson 8, desert 9, ocean 10, mushroom 11, underworld 12).
    #[test]
    fn the_flash_areas_follow_the_update_cache_order() {
        let mut cache = BackgroundChangeFlash::default();
        let mut w = tr_core::world::World::new("t".into(), 40, 40);
        w.forest_bg_styles = [1, 2, 3, 4];
        w.corrupt_bg_style = 1;
        w.jungle_bg_style = 1;
        w.snow_bg_style = 1;
        w.hallow_bg_style = 1;
        w.crimson_bg_style = 1;
        w.desert_bg_style = 1;
        w.ocean_bg_style = 1;
        w.mushroom_bg_style = 1;
        w.underworld_bg_style = 1;
        cache.update_cache(&w, false);
        for area in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] {
            assert_eq!(cache.get_flash_power(area), 1.0, "area {area}");
        }
    }

    /// c2327: `ValueChanged` latches only when `!Main.gameMenu`
    /// (`BackgroundChangeFlashInfo.cs:38-44`); the cached variations still
    /// move, so a later in-world change compares against the new value.
    #[test]
    fn a_menu_snapshot_updates_the_cache_without_latching() {
        let mut cache = BackgroundChangeFlash::default();
        let mut w = tr_core::world::World::new("t".into(), 40, 40);
        w.forest_bg_styles[0] = 5;
        cache.update_cache(&w, true);
        assert_eq!(cache.get_flash_power(0), 0.0, "menu skips the latch");
        cache.update_cache(&w, false);
        assert_eq!(cache.get_flash_power(0), 0.0, "same style, no change");
    }
}
