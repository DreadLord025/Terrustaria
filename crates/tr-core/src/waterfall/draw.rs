//! `WaterfallManager.DrawWaterfall`: the per-waterfall geometry walk that turns
//! each found fall into textured quads. Split out of [`super`] so the manager
//! (finding, frame counters, cadence) stays readable; the walk is a faithful
//! port and keeps the original local numbering (`num11`..`num34`).

use super::{AmbientScan, ScreenInfo, WaterfallDraw, WaterfallManager};
use crate::lighting::{DynamicLight, LightMap, LightStyle};
use crate::tile::Tile;
use crate::UnifiedRandom;
use crate::tiledata as td;
use crate::world::World;
use super::SparkleSpawn;

/// `TileID.Sets.BlocksWaterDrawingBehindSelf`.
fn blocks_water_drawing_behind_self(kind: u16) -> bool {
    matches!(kind, 54 | 328 | 459 | 470 | 541)
}

impl WaterfallManager {
    /// `WaterfallManager.DrawWaterfall`. Returns the pass's
    /// `Main.ambientWaterfallX/Y/Strength` + `Main.ambientLavafallX/Y/Strength`
    /// stores (`WaterfallManager.cs:962-967`), in that order.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_waterfall(
        &mut self,
        draw_style: i32,
        draw_alpha: f32,
        world: &World,
        light: &LightMap,
        style: &LightStyle,
        time: f32,
        mouse_text: u8,
        sparkle_rng: &mut UnifiedRandom,
        screen: ScreenInfo,
        drew_lava: bool,
        mut pool: Option<&mut crate::particles::DustPool>,
        spawn_ctx: Option<&crate::particles::SpawnCtx>,
        out: &mut Vec<WaterfallDraw>,
        lights: &mut Vec<DynamicLight>,
    ) -> (AmbientScan, AmbientScan) {
        // The water-style ambience locals (`WaterfallManager.cs:328-332`): num
        // strength, num2/num3 nearest distances (99999 sentinels), num4/num5
        // the nearest segment's cell-centre world pixels (-1 until visited).
        let mut num = 0.0f32;
        let mut num2 = 99999.0f32;
        let mut num3 = 99999.0f32;
        let mut num4 = -1i32;
        let mut num5 = -1i32;
        // The lavafall ambience locals (`WaterfallManager.cs:333-337`): num6
        // strength, num7/num8 nearest distances (99999 sentinels), num9/num10
        // the nearest segment's cell-centre world pixels (-1 until visited).
        let mut num6 = 0.0f32;
        let mut num7 = 99999.0f32;
        let mut num8 = 99999.0f32;
        let mut num9 = -1i32;
        let mut num10 = -1i32;
        for index in 0..self.current_max {
            let mut wf = self.waterfalls[index];
            let mut num13 = wf.x;
            let mut num14 = wf.y;
            // `DrawWaterfall` declares these inside the per-waterfall loop.
            let mut num11 = 0;
            let mut num15 = 0;
            let mut num16 = 0;
            let mut num17 = 0;
            let mut num18 = 0;
            let mut num19 = 0;
            let mut num20 = 0;
            let mut color4 = [1.0f32, 1.0, 1.0, 1.0];

            let mut num12 = wf.kind;
            let num21;
            if num12 == 1 || num12 == 14 || num12 == 25 {
                // `WaterfallManager.cs:354`: `Main.drewLava || stopAtStep == 0`.
                if drew_lava || wf.stop_at_step == 0 {
                    continue;
                }
                num21 = 32 * self.slow_frame;
            } else if num12 == 11 || num12 == 22 || num12 == 26 {
                // `WaterfallManager.cs:368`: the rain arms skip on drewLava.
                if drew_lava {
                    continue;
                }
                let mut num22 = self.waterfall_dist / 4;
                if num12 == 22 {
                    num22 = self.waterfall_dist / 2;
                }
                if wf.stop_at_step > num22 {
                    wf.stop_at_step = num22;
                    // `WaterfallManager.cs:377-380` clamps the array entry
                    // itself (`waterfalls[i].stopAtStep = num22`), not a copy.
                    self.waterfalls[index].stop_at_step = num22;
                }
                // `WaterfallManager.cs:381`: the view cull reads the raw
                // `Main.screenPosition`/`screenWidth`, not the scan rectangle.
                if wf.stop_at_step == 0
                    || ((num14 + num22) as f32) < screen.position[1] / 16.0
                    || ((num13 as f32)) < screen.position[0] / 16.0 - 20.0
                    || ((num13 as f32)) > (screen.position[0] + screen.width) / 16.0 + 20.0
                {
                    continue;
                }
                let (num23, num24) = rain_frames(self, num12, num13 % 2 == 0);
                let mut source = [num24 * 18, 0, 16, 16];
                let mut source2 = [num23 * 18, 0, 16, 16];
                let mut position = if num14 % 2 != 0 {
                    [num13 as f32 * 16.0, num14 as f32 * 16.0]
                } else {
                    [num13 as f32 * 16.0 + 1.0, num14 as f32 * 16.0]
                };
                if !in_world(world, num13, num14 - 1) {
                    continue;
                }
                let above = world.tile(num13, num14 - 1).copied().unwrap_or_default();
                if above.active() && above.bottom_slope() {
                    position[1] -= 16.0;
                }
                let mut flag = false;
                for j in 0..num22 {
                    let mut color = light_tint(light, style, num13, num14, time);
                    let mut num25 = 0.6f32;
                    let mut num26 = 0.3f32;
                    if num12 == 26 {
                        color = [1.0, 1.0, 1.0, 127.0 / 255.0];
                        // `WaterfallManager.AddLight(num12, num13, num14)` per
                        // fountain cell (`WaterfallManager.cs:464`).
                        lights.push(DynamicLight {
                            x: num13,
                            y: num14,
                            rgb: add_light(num12, mouse_text, self.disco_rgb()),
                        });
                        num25 = 0.9;
                        num26 = 0.4;
                    }
                    if j > num22 - 8 {
                        let num27 = (num22 - j) as f32 / 8.0;
                        num25 *= num27;
                        num26 *= num27;
                    }
                    let color2 = scale_color(color, num25);
                    let color3 = scale_color(color, num26);
                    // `Main.tileBatch.SetLayer(Layer_Rain, 0)` arms every
                    // rain-arm draw in the `j` loop (`WaterfallManager.cs:457`).
                    let rain = super::WATERFALL_LAYER_RAIN;
                    match num12 {
                        22 => push_layer(out, rain, 22, position, source2, color2, false),
                        26 => {
                            push_layer(out, rain, 27, position, source, color3, false);
                            push_layer(out, rain, 26, position, source2, color2, false);
                        }
                        _ => {
                            push_layer(out, rain, 12, position, source, color3, false);
                            push_layer(out, rain, 11, position, source2, color2, false);
                        }
                    }
                    if flag {
                        break;
                    }
                    num14 += 1;
                    if num14 >= world.height {
                        break;
                    }
                    let below = world.tile(num13, num14).copied().unwrap_or_default();
                    if solid_tile_draw(&below) {
                        flag = true;
                    }
                    if below.liquid > 0 {
                        let num28 = (16.0 * (below.liquid as f32 / 255.0)) as i32 & 0xfe;
                        if num28 >= 15 {
                            break;
                        }
                        source2[3] -= num28;
                        source[3] -= num28;
                    }
                    if num14 % 2 == 0 {
                        position[0] += 1.0;
                    } else {
                        position[0] -= 1.0;
                    }
                    position[1] += 16.0;
                }
                self.waterfalls[index].stop_at_step = 0;
                continue;
            } else {
                match num12 {
                    0 => num12 = draw_style,
                    // `WaterfallManager.cs:531`: the disco fall skips on drewLava.
                    2 => {
                        if drew_lava {
                            continue;
                        }
                    }
                    _ => {}
                }
                num21 = 32 * self.regular_frame;
            }

            let mut num29 = 0;
            let mut num22 = self.waterfall_dist;
            let mut k = 0;
            while k < num22 {
                if num29 >= 2 {
                    break;
                }
                // `WaterfallManager.AddLight(num12, num13, num14)` at the top of
                // every step (`WaterfallManager.cs:548`) — before the solid-tile
                // break, so the last cell lights too.
                let light_rgb = add_light(num12, mouse_text, self.disco_rgb());
                if light_rgb != [0.0; 3] {
                    lights.push(DynamicLight {
                        x: num13,
                        y: num14,
                        rgb: light_rgb,
                    });
                }
                let tile3 = world.tile(num13, num14).copied().unwrap_or_default();
                // `tile3.nactive()` (`WaterfallManager.cs:555`): the break
                // needs active AND not actuated-off; `solid_tile_draw` already
                // carries the same `nactive` half (the explicit gate mirrors
                // the C# call shape).
                if tile3.active()
                    && !tile3.inactive()
                    && solid_tile_draw(&tile3)
                    && !td::TILE_SOLID_TOP.has(tile3.kind)
                    && !td::SET_PLATFORMS.has(tile3.kind)
                    && !tile3.half_brick()
                    && tile3.slope() == 0
                {
                    break;
                }
                let tile4 = world.tile(num13 - 1, num14).copied().unwrap_or_default();
                let tile5 = world.tile(num13, num14 + 1).copied().unwrap_or_default();
                let tile6 = world.tile(num13 + 1, num14).copied().unwrap_or_default();
                if solid_tile_draw(&tile5) && !tile3.half_brick() {
                    num11 = 8;
                } else if num16 != 0 {
                    num11 = 0;
                }
                let mut num30 = 0;
                let num31 = num18;
                let mut num32;
                let num33;
                let mut flag2 = false;
                if tile5.top_slope() && !tile3.half_brick() && tile5.kind != 19 {
                    flag2 = true;
                    if tile5.slope() == 1 {
                        num30 = 1;
                        num32 = 1;
                        num17 = 1;
                        num18 = num17;
                    } else {
                        num30 = -1;
                        num32 = -1;
                        num17 = -1;
                        num18 = num17;
                    }
                    num33 = 1;
                } else if (!solid_tile_draw(&tile5) && !tile5.bottom_slope() && !tile3.half_brick())
                    || (!tile5.active() && !tile3.half_brick())
                {
                    num29 = 0;
                    num33 = 1;
                    num32 = 0;
                } else if (solid_tile_draw(&tile4) || tile4.top_slope() || tile4.liquid > 0)
                    && !solid_tile_draw(&tile6)
                    && tile6.liquid == 0
                {
                    if num17 == -1 {
                        num29 += 1;
                    }
                    num32 = 1;
                    num33 = 0;
                    num17 = 1;
                } else if (solid_tile_draw(&tile6) || tile6.top_slope() || tile6.liquid > 0)
                    && !solid_tile_draw(&tile4)
                    && tile4.liquid == 0
                {
                    if num17 == 1 {
                        num29 += 1;
                    }
                    num32 = -1;
                    num33 = 0;
                    num17 = -1;
                } else if ((!solid_tile_draw(&tile6) && !tile3.top_slope()) || tile6.liquid == 0)
                    && !solid_tile_draw(&tile4)
                    && !tile3.top_slope()
                    && tile4.liquid == 0
                {
                    num33 = 0;
                    num32 = num17;
                } else {
                    num29 += 1;
                    num33 = 0;
                    num32 = 0;
                }
                if num29 >= 2 {
                    num17 *= -1;
                    num32 *= -1;
                }

                let mut num34 = -1i32;
                if num12 != 1 && num12 != 14 && num12 != 25 {
                    if tile5.active() {
                        num34 = tile5.kind as i32;
                    }
                    if tile3.active() {
                        num34 = tile3.kind as i32;
                    }
                }
                match num34 {
                    160 => num12 = 2,
                    262..=268 => num12 = 15 + num34 - 262,
                    _ => {}
                }

                // `WaterfallManager.cs:678-682`: `Lighting.GetColor` is
                // evaluated ONCE and reused for both `TrySparkling` (k > 50)
                // and `StylizeColor` (C1099/C1100 — the raw light is a pure
                // function, so the second lookup was a duplicate).
                let raw = light_tint(light, style, num13, num14, time);
                if k > 50 {
                    try_sparkling(
                        sparkle_rng,
                        num13,
                        num14,
                        num17,
                        raw,
                        screen,
                        Some(world),
                        pool.as_deref_mut(),
                        spawn_ctx,
                        &mut self.pending_sparkles,
                    );
                }
                let alpha = get_alpha(
                    draw_alpha,
                    num22,
                    num12,
                    num14,
                    k,
                    &tile3,
                    world,
                    num13,
                    self.show_invisible_blocks_and_walls,
                );
                let mut color5 = stylize_color(
                    alpha,
                    num12,
                    raw,
                    self.disco_r,
                    self.disco_g,
                    self.disco_b,
                );

                // `Main.ambientLavafall*` scan (`WaterfallManager.cs:685-707`):
                // per lava segment inside the 2x-screen box, sum
                // `1 - dist/(screenWidth*0.75)` when positive; track the
                // nearest cell-centre world pixel per axis. The Y arm keeps
                // the original's verbatim quirk (`:702-705`): it tests num36
                // but stores num35 (the X distance) into num8.
                if num12 == 1 {
                    let centre = screen.centre();
                    let num35 = ((num13 * 16 + 8) as f32 - centre[0]).abs();
                    let num36 = ((num14 * 16 + 8) as f32 - centre[1]).abs();
                    if num35 < screen.width * 2.0 && num36 < screen.height * 2.0 {
                        let num37 = 1.0
                            - (num35 * num35 + num36 * num36).sqrt() / (screen.width * 0.75);
                        if num37 > 0.0 {
                            num6 += num37;
                        }
                    }
                    if num35 < num7 {
                        num7 = num35;
                        num9 = num13 * 16 + 8;
                    }
                    if num36 < num8 {
                        num8 = num35;
                        num10 = num14 * 16 + 8;
                    }
                } else if num12 != 1
                    && num12 != 14
                    && num12 != 25
                    && num12 != 11
                    && num12 != 12
                    && num12 != 22
                {
                    // `Main.ambientWaterfall*` scan (`WaterfallManager.cs:708-729`):
                    // the same near-screen strength sum for every fall type
                    // EXCEPT the lava (1), honey (14), shimmer (25) and the
                    // rain arms (11/12/22) — the honey fall contributes to
                    // neither ambience triple. The Y arm keeps the original's
                    // verbatim quirk (`:725-728`): it tests num39 but stores
                    // num38 (the X distance) into num3.
                    let centre = screen.centre();
                    let num38 = ((num13 * 16 + 8) as f32 - centre[0]).abs();
                    let num39 = ((num14 * 16 + 8) as f32 - centre[1]).abs();
                    if num38 < screen.width * 2.0 && num39 < screen.height * 2.0 {
                        let num40 = 1.0
                            - (num38 * num38 + num39 * num39).sqrt() / (screen.width * 0.75);
                        if num40 > 0.0 {
                            num += num40;
                        }
                    }
                    if num38 < num2 {
                        num2 = num38;
                        num4 = num13 * 16 + 8;
                    }
                    if num39 < num3 {
                        num3 = num38;
                        num5 = num14 * 16 + 8;
                    }
                }

                let num41 = tile3.liquid as i32 / 16;
                // Every quad the geometry arms push this step belongs to the
                // walked cell `(num13, num14)` at `GetAlpha`'s opacity — the
                // `DrawWaterfall(int, ...)` overload's `(x, y, opacity)`
                // arguments (`WaterfallManager.cs:971`), which the shimmer
                // consumer needs for its vertex colours. Filled below,
                // before the cell advances.
                let quad_mark = out.len();
                if flag2 && num17 != num31 {
                    let num42 = 2;
                    let src = [num21, 24, 32, 16 - num41 - num42];
                    if num31 == 1 {
                        push(
                            out,
                            num12 as u8,
                            [
                                num13 as f32 * 16.0 - 16.0,
                                num14 as f32 * 16.0 + 16.0 - num42 as f32,
                            ],
                            src,
                            color5,
                            true,
                        );
                    } else {
                        push(
                            out,
                            num12 as u8,
                            [
                                num13 as f32 * 16.0,
                                num14 as f32 * 16.0 + 16.0 - num42 as f32,
                            ],
                            src,
                            color5,
                            false,
                        );
                    }
                }
                if num15 == 0 && num30 != 0 && num16 == 1 && num17 != num18 {
                    num30 = 0;
                    num17 = num18;
                    // `WaterfallManager.cs:749`: `color5 = Color.White` — the
                    // MUTATION sticks for the rest of the step (the later
                    // arms draw white and `color4 = color5` carries it into
                    // the next step), not just this quad.
                    color5 = [1.0, 1.0, 1.0, 1.0];
                    let src = [num21, 24, 32, 16 - num41];
                    push(
                        out,
                        num12 as u8,
                        [num13 as f32 * 16.0 - 16.0, num14 as f32 * 16.0 + 16.0],
                        src,
                        color5,
                        true,
                    );
                }
                if num19 != 0 && num32 == 0 && num33 == 1 {
                    if num17 == 1 {
                        let color = if num20 != num12 { color4 } else { color5 };
                        push(
                            out,
                            num12 as u8,
                            [
                                num13 as f32 * 16.0,
                                num14 as f32 * 16.0 + num11 as f32 + 8.0,
                            ],
                            [num21, 0, 16, 16 - num41 - 8],
                            color,
                            true,
                        );
                    } else {
                        push(
                            out,
                            num12 as u8,
                            [
                                num13 as f32 * 16.0,
                                num14 as f32 * 16.0 + num11 as f32 + 8.0,
                            ],
                            [num21, 0, 16, 16 - num41 - 8],
                            color5,
                            false,
                        );
                    }
                }
                if num11 == 8 && num16 == 1 && num19 == 0 {
                    if num18 == -1 {
                        if num20 != num12 {
                            push(
                                out,
                                num20 as u8,
                                [num13 as f32 * 16.0, num14 as f32 * 16.0],
                                [num21, 24, 32, 8],
                                color4,
                                false,
                            );
                        } else {
                            push(
                                out,
                                num12 as u8,
                                [num13 as f32 * 16.0, num14 as f32 * 16.0],
                                [num21, 24, 32, 8],
                                color5,
                                false,
                            );
                        }
                    } else if num20 != num12 {
                        push(
                            out,
                            num20 as u8,
                            [num13 as f32 * 16.0 - 16.0, num14 as f32 * 16.0],
                            [num21, 24, 32, 8],
                            color4,
                            true,
                        );
                    } else {
                        push(
                            out,
                            num12 as u8,
                            [num13 as f32 * 16.0 - 16.0, num14 as f32 * 16.0],
                            [num21, 24, 32, 8],
                            color5,
                            true,
                        );
                    }
                }
                if num30 != 0 && num15 == 0 {
                    if num31 == 1 {
                        if num20 != num12 {
                            push(
                                out,
                                num20 as u8,
                                [num13 as f32 * 16.0 - 16.0, num14 as f32 * 16.0],
                                [num21, 24, 32, 16 - num41],
                                color4,
                                true,
                            );
                        } else {
                            push(
                                out,
                                num12 as u8,
                                [num13 as f32 * 16.0 - 16.0, num14 as f32 * 16.0],
                                [num21, 24, 32, 16 - num41],
                                color5,
                                true,
                            );
                        }
                    } else if num20 != num12 {
                        push(
                            out,
                            num20 as u8,
                            [num13 as f32 * 16.0, num14 as f32 * 16.0],
                            [num21, 24, 32, 16 - num41],
                            color4,
                            false,
                        );
                    } else {
                        push(
                            out,
                            num12 as u8,
                            [num13 as f32 * 16.0, num14 as f32 * 16.0],
                            [num21, 24, 32, 16 - num41],
                            color5,
                            false,
                        );
                    }
                }
                if num33 == 1 && num30 == 0 && num19 == 0 {
                    if num17 == -1 {
                        if num16 == 0 {
                            push(
                                out,
                                num12 as u8,
                                [num13 as f32 * 16.0, num14 as f32 * 16.0 + num11 as f32],
                                [num21, 0, 16, 16 - num41],
                                color5,
                                false,
                            );
                        } else if num20 != num12 {
                            push(
                                out,
                                num20 as u8,
                                [num13 as f32 * 16.0, num14 as f32 * 16.0],
                                [num21, 24, 32, 16 - num41],
                                color4,
                                false,
                            );
                        } else {
                            push(
                                out,
                                num12 as u8,
                                [num13 as f32 * 16.0, num14 as f32 * 16.0],
                                [num21, 24, 32, 16 - num41],
                                color5,
                                false,
                            );
                        }
                    } else if num16 == 0 {
                        push(
                            out,
                            num12 as u8,
                            [num13 as f32 * 16.0, num14 as f32 * 16.0 + num11 as f32],
                            [num21, 0, 16, 16 - num41],
                            color5,
                            true,
                        );
                    } else if num20 != num12 {
                        push(
                            out,
                            num20 as u8,
                            [num13 as f32 * 16.0 - 16.0, num14 as f32 * 16.0],
                            [num21, 24, 32, 16 - num41],
                            color4,
                            true,
                        );
                    } else {
                        push(
                            out,
                            num12 as u8,
                            [num13 as f32 * 16.0 - 16.0, num14 as f32 * 16.0],
                            [num21, 24, 32, 16 - num41],
                            color5,
                            true,
                        );
                    }
                } else {
                    match num32 {
                        1 => {
                            if !(tile3.liquid > 0 && !tile3.half_brick()) {
                                if num30 == 1 {
                                    for m in 0..8 {
                                        let num46 = m * 2;
                                        let num47 = 14 - m * 2;
                                        let mut num48 = num46;
                                        num11 = 8;
                                        if num15 == 0 && m < 2 {
                                            num48 = 4;
                                        }
                                        push(
                                            out,
                                            num12 as u8,
                                            [
                                                num13 as f32 * 16.0 + num46 as f32,
                                                num14 as f32 * 16.0 + num11 as f32 + num48 as f32,
                                            ],
                                            [16 + num21 + num47, 0, 2, 16 - num11],
                                            color5,
                                            true,
                                        );
                                    }
                                } else {
                                    let mut height = 16;
                                    if blocks_water_drawing_behind_self(tile3.kind) {
                                        height = 8;
                                    } else if blocks_water_drawing_behind_self(tile5.kind) {
                                        height = 8;
                                    }
                                    push(
                                        out,
                                        num12 as u8,
                                        [num13 as f32 * 16.0, num14 as f32 * 16.0 + num11 as f32],
                                        [16 + num21, 0, 16, height],
                                        color5,
                                        true,
                                    );
                                }
                            }
                        }
                        -1 => {
                            if !(tile3.liquid > 0 && !tile3.half_brick()) {
                                if num30 == -1 {
                                    for l in 0..8 {
                                        let num43 = l * 2;
                                        let num44 = l * 2;
                                        let mut num45 = 14 - l * 2;
                                        num11 = 8;
                                        if num15 == 0 && l > 5 {
                                            num45 = 4;
                                        }
                                        push(
                                            out,
                                            num12 as u8,
                                            [
                                                num13 as f32 * 16.0 + num43 as f32,
                                                num14 as f32 * 16.0 + num11 as f32 + num45 as f32,
                                            ],
                                            [16 + num21 + num44, 0, 2, 16 - num11],
                                            color5,
                                            true,
                                        );
                                    }
                                } else {
                                    let mut height = 16;
                                    if blocks_water_drawing_behind_self(tile3.kind) {
                                        height = 8;
                                    } else if blocks_water_drawing_behind_self(tile5.kind) {
                                        height = 8;
                                    }
                                    push(
                                        out,
                                        num12 as u8,
                                        [num13 as f32 * 16.0, num14 as f32 * 16.0 + num11 as f32],
                                        [16 + num21, 0, 16, height],
                                        color5,
                                        false,
                                    );
                                }
                            }
                        }
                        _ => {
                            if num33 == 0 {
                                if tile3.liquid <= 0 || tile3.half_brick() {
                                    push(
                                        out,
                                        num12 as u8,
                                        [num13 as f32 * 16.0, num14 as f32 * 16.0 + num11 as f32],
                                        [16 + num21, 0, 16, 16],
                                        color5,
                                        false,
                                    );
                                }
                                k = 1000;
                            }
                        }
                    }
                }
                if tile3.liquid > 0 && !tile3.half_brick() {
                    k = 1000;
                }
                // The overload arguments for this step's quads (see
                // `quad_mark` above) — captured before the cell advances.
                for q in &mut out[quad_mark..] {
                    q.cell = [num13, num14];
                    q.opacity = alpha;
                }
                num16 = num33;
                num18 = num17;
                num15 = num32;
                num13 += num32;
                num14 += num33;
                num19 = num30;
                color4 = color5;
                if num20 != num12 {
                    num20 = num12;
                }
                if (tile4.active() && (tile4.kind == 189 || tile4.kind == 196))
                    || (tile6.active() && (tile6.kind == 189 || tile6.kind == 196))
                    || (tile5.active() && (tile5.kind == 189 || tile5.kind == 196))
                {
                    num22 = (40.0 * (world.width as f32 / 4200.0) * self.gfx_quality) as i32;
                }
                if !in_world(world, num13, num14) {
                    break;
                }
                k += 1;
            }
        }
        // `WaterfallManager.cs:962-967`: the water-style then lavafall triple
        // stores, verbatim order.
        (
            AmbientScan {
                x: num4 as f32,
                y: num5 as f32,
                strength: num,
            },
            AmbientScan {
                x: num9 as f32,
                y: num10 as f32,
                strength: num6,
            },
        )
    }
}

/// `WaterfallManager.DrawWaterfall` rain animation frames (`num23` foreground,
/// `num24` background): even columns lead the foreground by 3 frames and the
/// background by 2, both wrapping at the 8-frame rain sheet; snow falls (22)
/// have no background sheet, so the background frame stays 0.
fn rain_frames(manager: &WaterfallManager, kind: i32, even_column: bool) -> (i32, i32) {
    /// `frame + ahead`, wrapping at the 8-frame rain sheet.
    fn lead(frame: i32, ahead: i32) -> i32 {
        let frame = frame + ahead;
        if frame > 7 {
            frame - 8
        } else {
            frame
        }
    }
    match (kind, even_column) {
        (22, true) => (lead(manager.snow_frame_foreground, 3), 0),
        (26, true) => (
            lead(manager.lava_rain_frame_foreground, 3),
            lead(manager.lava_rain_frame_background, 2),
        ),
        (_, true) => (
            lead(manager.rain_frame_foreground, 3),
            lead(manager.rain_frame_background, 2),
        ),
        (22, false) => (manager.snow_frame_foreground, 0),
        (26, false) => (
            manager.lava_rain_frame_foreground,
            manager.lava_rain_frame_background,
        ),
        (_, false) => (manager.rain_frame_foreground, manager.rain_frame_background),
    }
}

fn scale_color(c: [f32; 4], scale: f32) -> [f32; 4] {
    [
        (c[0] * 255.0 * scale) as i32 as f32 / 255.0,
        (c[1] * 255.0 * scale) as i32 as f32 / 255.0,
        (c[2] * 255.0 * scale) as i32 as f32 / 255.0,
        ((c[3] * 255.0 * scale) as i32).clamp(0, 255) as f32 / 255.0,
    ]
}

/// `Lighting.GetColor` through the active light style, as byte-normalised colour.
fn light_tint(light: &LightMap, style: &LightStyle, x: i32, y: i32, time: f32) -> [f32; 4] {
    let c = style.shade(light.get(x, y), x, y, time);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as i32;
    [
        byte(c[0]) as f32 / 255.0,
        byte(c[1]) as f32 / 255.0,
        byte(c[2]) as f32 / 255.0,
        1.0,
    ]
}

/// `WaterfallManager.StylizeColor`.
fn stylize_color(
    alpha: f32,
    kind: i32,
    color: [f32; 4],
    disco_r: i32,
    disco_g: i32,
    disco_b: i32,
) -> [f32; 4] {
    let mut num = color[0] * 255.0 * alpha;
    let mut num2 = color[1] * 255.0 * alpha;
    let mut num3 = color[2] * 255.0 * alpha;
    let num4 = color[3] * 255.0 * alpha;
    match kind {
        1 => {
            num = num.max(190.0 * alpha);
            num2 = num2.max(190.0 * alpha);
            num3 = num3.max(190.0 * alpha);
        }
        2 => {
            num = disco_r as f32 * alpha;
            num2 = disco_g as f32 * alpha;
            num3 = disco_b as f32 * alpha;
        }
        15..=21 => {
            num = 255.0 * alpha;
            num2 = 255.0 * alpha;
            num3 = 255.0 * alpha;
        }
        _ => {}
    }
    [
        num.clamp(0.0, 255.0) as i32 as f32 / 255.0,
        num2.clamp(0.0, 255.0) as i32 as f32 / 255.0,
        num3.clamp(0.0, 255.0) as i32 as f32 / 255.0,
        num4.clamp(0.0, 255.0) as i32 as f32 / 255.0,
    ]
}

/// `WaterfallManager.GetAlpha` (`WaterfallManager.cs:1032-1046`).
#[allow(clippy::too_many_arguments)]
fn get_alpha(
    alpha: f32,
    max_steps: i32,
    kind: i32,
    y: i32,
    s: i32,
    tile: &Tile,
    world: &World,
    x: i32,
    show_invisible: bool,
) -> f32 {
    let mut num = match kind {
        1 => 1.0,
        14 => 0.8,
        25 => 0.75,
        // `:1039`: `(wall != 0 && (showInvisible || (wall != 318 &&
        // !invisibleWall()))) || !(y < worldSurface)` — the Echo-coated wall
        // (or the glass wall 318) skips the damp unless the invisible-view
        // latch is on.
        _ => {
            if (tile.wall != 0
                && (show_invisible || (tile.wall != 318 && !world.invisible_wall(x, y))))
                || (y as f64) >= world.world_surface
            {
                0.6 * alpha
            } else {
                alpha
            }
        }
    };
    if s > max_steps - 10 {
        num *= (max_steps - s) as f32 / 10.0;
    }
    num
}

/// `WaterfallManager.AddLight` (`WaterfallManager.cs:1069-1163`): the per-cell
/// glow of a waterfall. Only the lava fall, the disco fall, the gemspark falls
/// (15-21), the shimmer fall (25) and the fountain (26) emit light; every other
/// waterfall type returns black.
fn add_light(kind: i32, mouse_text: u8, disco: [u8; 3]) -> [f32; 3] {
    let mtc = mouse_text as f32;
    match kind {
        1 => {
            let n = (0.55 + (270.0 - mtc) / 900.0) * 0.4;
            [n, n * 0.3, n * 0.1]
        }
        26 => {
            let n = (0.55 + (270.0 - mtc) / 900.0) * 0.6;
            [n, n * 0.3, n * 0.1]
        }
        2 => [
            disco[0] as f32 / 255.0 * 0.2,
            disco[1] as f32 / 255.0 * 0.2,
            disco[2] as f32 / 255.0 * 0.2,
        ],
        15 | 17 => [0.0, 0.0, 0.2],
        16 | 18 => [0.0, 0.2, 0.0],
        19 | 21 => [0.2, 0.0, 0.0],
        20 => [0.2, 0.2, 0.2],
        25 => {
            let n = 0.7 + (270.0 - mtc) / 900.0;
            let n2 = 0.7 + (270.0 - mtc) / 125.0;
            [n * 0.6, n2 * 0.25, n * 0.9]
        }
        _ => [0.0; 3],
    }
}

/// `WaterfallManager.TrySparkling` (`WaterfallManager.cs:1048-1067`): where the
/// fall is lit, a 1-in-20000 draw scaled by the brightest channel over 30 spawns
/// a `Dust` 43 sparkle beside the stream. `Dust.NewDust` re-draws the point
/// inside its 10x8 request box (`Dust.cs:177-178`), so the sparkle lands at a
/// random offset from the request corner, not on it; the dust's velocity is
/// zeroed in the original (`Main.dust[num2].velocity *= 0f`), so only the spawn
/// point matters. It also culls the request box against the view first
/// (`Dust.cs:102-108`), returning WITHOUT the six spawn draws when the box is
/// off-screen; the walk visits cells up to `waterfallDist` past the view, so
/// that early return is where the substituted stream desyncs from vanilla.
fn try_sparkling(
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    direction: i32,
    color: [f32; 4],
    screen: ScreenInfo,
    world: Option<&World>,
    mut pool: Option<&mut crate::particles::DustPool>,
    ctx: Option<&crate::particles::SpawnCtx>,
    out: &mut Vec<SparkleSpawn>,
) {
    let (r, g, b) = (
        color[0] * 255.0,
        color[1] * 255.0,
        color[2] * 255.0,
    );
    if r > 20.0 || b > 20.0 || g > 20.0 {
        let mut num = r;
        if g > num {
            num = g;
        }
        if b > num {
            num = b;
        }
        if (rng.next_range(0, 20000) as f32) < num / 30.0 {
            let box_x = x * 16 - direction * 7;
            let box_y = y * 16 + 6;
            // Production: `Dust.NewDust(new Vector2(x*16-direction*7, y*16+6),
            // 10, 8, 43, 0f, 0f, 254, Color.White, 0.5f)` into the shared
            // `Main.dust` pool (`WaterfallManager.cs:1063`), then
            // `Main.dust[num2].velocity *= 0f` (`:1064`). `new_dust` performs
            // the guards, screen cull, occupancy/pressure scan and default
            // block on the same `Main.rand` stream inline, so the sparkle
            // competes for the shared 6000 slots and the `maxDustToDraw` draw
            // cap like vanilla.
            if let (Some(world), Some(pool), Some(ctx)) = (world, pool.as_deref_mut(), ctx) {
                let idx = pool.new_dust(
                    rng,
                    ctx,
                    world,
                    glam::Vec2::new(box_x as f32, box_y as f32),
                    10,
                    8,
                    43,
                    0.0,
                    0.0,
                    254,
                    crate::particles::Color::WHITE,
                    0.5,
                );
                pool.slot_mut(idx).velocity *= 0.0;
                return;
            }
            // Legacy deterministic `draw` wrapper (no pool): keep the
            // recorded-spawn lane so the seed-only tests stay unchanged.
            let margin = 400i32;
            let rect_x = (screen.position[0] - margin as f32) as i32;
            let rect_y = (screen.position[1] - margin as f32) as i32;
            let rect_w = screen.width as i32 + margin * 2;
            let rect_h = screen.height as i32 + margin * 2;
            // XNA `Rectangle.Intersects` is a strict edge test.
            if !(box_x < rect_x + rect_w
                && rect_x < box_x + 10
                && box_y < rect_y + rect_h
                && rect_y < box_y + 10)
            {
                return;
            }
            // `Dust.NewDust(Position, 10, 8, ...)` re-draws the point inside the
            // requested box: `position.X = Position.X + Next(10 - 4) + 4` and
            // `position.Y = Position.Y + Next(8 - 4) + 4` (`Dust.cs:177-178`), so
            // the sparkle lands in `[+4,+9] x [+4,+7]` from the request corner,
            // not on it. Those two draws ride the same substituted stream as the
            // 1-in-20000 gate above (the determinism invariant).
            let offset_x = rng.next_range(0, 6) + 4;
            let offset_y = rng.next_range(0, 4) + 4;
            // `Dust.NewDust` keeps drawing after the position: the velocity
            // pair (`:179-180`, discarded because TrySparkling zeroes it at
            // `WaterfallManager.cs:1064`), the frame row (`:182`) and the
            // scale (`:197-198`, `Scale` 0.5). Consuming them keeps the
            // substituted stream aligned with the C# draw order.
            let _vel_x = rng.next_range(-20, 21);
            let _vel_y = rng.next_range(-20, 21);
            let frame_y = 10 * rng.next_range(0, 3);
            let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 0.5;
            out.push(SparkleSpawn {
                x: (x * 16 - direction * 7) as f32 + offset_x as f32,
                y: (y * 16 + 6) as f32 + offset_y as f32,
                frame_y: frame_y as u8,
                scale,
            });
        }
    }
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70717-70734`): nactive (active AND not
/// actuated-inactive, `Tile.cs:240-247`), solid, not a solid top, not a half
/// brick or slope.
pub(super) fn solid_tile(t: &Tile) -> bool {
    t.active()
        && !t.inactive()
        && (t.kind as usize) < td::TILE_COUNT
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// Same as [`solid_tile`], but `WaterfallManager.DrawWaterfall` temporarily clears
/// `Main.tileSolid[546]`, so tile 546 does not stop a fall while drawing.
fn solid_tile_draw(t: &Tile) -> bool {
    if t.kind == 546 {
        return false;
    }
    solid_tile(t)
}

fn in_world(world: &World, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < world.width && y < world.height
}

#[allow(clippy::too_many_arguments)]
fn push(
    out: &mut Vec<WaterfallDraw>,
    texture: u8,
    pos: [f32; 2],
    source: [i32; 4],
    color: [f32; 4],
    flip: bool,
) {
    push_layer(
        out,
        super::WATERFALL_LAYER_FALLS,
        texture,
        pos,
        source,
        color,
        flip,
    );
}

/// [`push`] with the quad's `TileBatch` layer (`WaterfallManager.cs:457`'s
/// `Layer_Rain` vs `:734`'s `Layer_Waterfall`): the batch sorts by
/// `(LayerStack, Texture)`, so the rain quads composite under every fall no
/// matter where they sit in the walk.
#[allow(clippy::too_many_arguments)]
fn push_layer(
    out: &mut Vec<WaterfallDraw>,
    layer: u8,
    texture: u8,
    pos: [f32; 2],
    source: [i32; 4],
    color: [f32; 4],
    flip: bool,
) {
    // Only a non-positive WIDTH is discarded. `WaterfallManager` never filters
    // its source rects: `TileBatch.Draw` copies the rect verbatim and gives a
    // non-positive `Destination.W` an inverted quad (`TileBatch.cs:289-290`,
    // `:395-405`). A fully-submerged cell drives the capped heights to zero or
    // negative (`16 - num41 - num42` at `:411`, `16 - num41 - 8` at
    // `:466`/`:478`, with `num41 = tile3.liquid / 16` in 0..=15), and the rain
    // sheet shrinks (`source[3] -= num28`, `:164-165`). The old
    // `source[3] <= 0` early return had no C# counterpart.
    if source[2] <= 0 {
        return;
    }
    out.push(WaterfallDraw {
        layer,
        texture,
        pos,
        source,
        flip,
        color,
        // The walk fills these per step before the cell advances (the
        // `DrawWaterfall` overload's `(x, y, opacity)`); the rain arm never
        // reads them (no vertex-colour path).
        cell: [0, 0],
        opacity: 1.0,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_INACTIVE;

    /// `WorldGen.SolidTile` (`WorldGen.cs:70717-70734`) reads `nactive()`
    /// (`Tile.cs:240-247`: active AND not actuated-off), so an actuated tile
    /// never stops a fall or a spout. (g73's union witness, kept alongside
    /// the mod.rs spout/column replays.)
    #[test]
    fn an_actuated_tile_is_not_solid() {
        let mut t = Tile::default();
        t.kind = 1; // stone
        t.flags |= crate::tile::FLAG_ACTIVE;
        assert!(solid_tile(&t));
        t.flags |= FLAG_INACTIVE;
        assert!(!solid_tile(&t));
    }

    /// `WaterfallManager.StylizeColor` (`WaterfallManager.cs:989-1030`) has no
    /// case 14: the honey fall rides the raw byte multiply at its flat 0.8
    /// opacity. With a 0.5 grey light the output is hand-derivable —
    /// `(int)(0.5 * 255 * 0.8) = 102 -> 0.4`, alpha `(int)(255 * 0.8) = 204`.
    #[test]
    fn stylize_color_leaves_honey_untouched() {
        assert_eq!(
            stylize_color(0.8, 14, [0.5, 0.5, 0.5, 1.0], 0, 0, 0),
            [102.0 / 255.0, 102.0 / 255.0, 102.0 / 255.0, 204.0 / 255.0]
        );
    }

    /// `WaterfallManager.GetAlpha`'s wall gate (`WaterfallManager.cs:1039`):
    /// `wall != 0 && (showInvisible || (wall != 318 && !invisibleWall()))`,
    /// OR'd with the below-`worldSurface` dim — both dim to `0.6 * Alpha`.
    /// (g73's union witness; the latch form feeds `show_invisible` from
    /// `WaterfallManager::set_show_invisible`, the `:1167` head latch.)
    #[test]
    fn get_alpha_wall_gate_matches_the_csharp() {
        let mut w = World::new("test".into(), 40, 40);
        w.world_surface = 20.0;
        let mut t = Tile::default();
        // Above the surface, no wall: full alpha.
        assert_eq!(get_alpha(1.0, 100, 0, 10, 0, &t, &w, 5, false), 1.0);
        // Below the surface: 0.6 regardless of wall.
        assert_eq!(get_alpha(1.0, 100, 0, 20, 0, &t, &w, 5, false), 0.6);
        // A plain wall above the surface dims.
        t.wall = 4;
        assert_eq!(get_alpha(1.0, 100, 0, 10, 0, &t, &w, 5, false), 0.6);
        // Wall 318 (the fake wall) never dims — unless invisible sight is on.
        t.wall = 318;
        assert_eq!(get_alpha(1.0, 100, 0, 10, 0, &t, &w, 5, false), 1.0);
        assert_eq!(get_alpha(1.0, 100, 0, 10, 0, &t, &w, 5, true), 0.6);
        // An Echo-coated wall never dims — unless invisible sight is on.
        t.wall = 4;
        w.set_invisible_wall(5, 10, true);
        assert_eq!(get_alpha(1.0, 100, 0, 10, 0, &t, &w, 5, false), 1.0);
        assert_eq!(get_alpha(1.0, 100, 0, 10, 0, &t, &w, 5, true), 0.6);
        // The typed falls bypass the gate entirely.
        assert_eq!(get_alpha(1.0, 100, 1, 30, 0, &t, &w, 5, false), 1.0);
        assert_eq!(get_alpha(1.0, 100, 14, 30, 0, &t, &w, 5, false), 0.8);
        assert_eq!(get_alpha(1.0, 100, 25, 30, 0, &t, &w, 5, false), 0.75);
        // The last-10-steps fade multiplies after the gate (`:1041-1044`):
        // wall-dimmed 0.6 x the k=99 fade 0.1.
        assert!((get_alpha(1.0, 100, 0, 10, 99, &t, &w, 5, true) - 0.06).abs() < 1e-6);
    }

    /// `TrySparkling` is the only randomness in the waterfall walk: one
    /// 1-in-20000 roll per lit fall per frame, keyed on the frame-derived
    /// seed (`WaterfallManager.cs:1048-1067`). The grant must be a pure
    /// function of (seed, position, direction, light colour) — two managers
    /// on the same frame must grant the exact same spawn point or none.
    #[test]
    fn try_sparkling_grants_deterministically_for_a_seed() {
        // Find a seed the roll grants. The search itself is deterministic:
        // the same seed always produces the same roll, so this finds the same
        // seed on every machine and every run.
        let seed = (0u64..)
            .map(|s| {
                let mut r = UnifiedRandom::new(s as i32);
                (s, r.next_range(0, 20000))
            })
            .find(|(_, roll)| *roll < 8)
            .expect("the 1-in-20000 roll must grant within the sweep")
            .0;
        // A view that contains the `(100, 40)` request box (corner
        // `(1593, 646)`): `Dust.NewDust`'s off-screen cull (`Dust.cs:102-108`)
        // must pass.
        let on_screen = ScreenInfo {
            position: [1000.0, 500.0],
            width: 640.0,
            height: 480.0,
        };
        let mut first = Vec::new();
        try_sparkling(
            &mut UnifiedRandom::new(seed as i32),
            100,
            40,
            1,
            [1.0, 1.0, 1.0, 1.0],
            on_screen,
            None,
            None,
            None,
            &mut first,
        );
        assert_eq!(first.len(), 1);
        // `Dust.NewDust` re-draws the point inside the 10x8 request box:
        // `position.X += Next(10 - 4) + 4`, `position.Y += Next(8 - 4) + 4`
        // (`Dust.cs:177-178`), so the corner `(100*16 - 7, 40*16 + 6)` is
        // offset by [+4,+9] x [+4,+7] on the same stream (c1270 B1).
        let corner_x = (100 * 16 - 7) as f32;
        let corner_y = (40 * 16 + 6) as f32;
        assert!(
            (corner_x + 4.0..=corner_x + 9.0).contains(&first[0].x),
            "sparkle x {} outside the Dust.NewDust box",
            first[0].x
        );
        assert!(
            (corner_y + 4.0..=corner_y + 7.0).contains(&first[0].y),
            "sparkle y {} outside the Dust.NewDust box",
            first[0].y
        );
        // A fresh RNG on the same seed grants the identical spawn.
        let mut second = Vec::new();
        try_sparkling(
            &mut UnifiedRandom::new(seed as i32),
            100,
            40,
            1,
            [1.0, 1.0, 1.0, 1.0],
            on_screen,
            None,
            None,
            None,
            &mut second,
        );
        assert_eq!(first, second);
        // A dark fall never rolls (`r/g/b` gate, `WaterfallManager.cs:1050`).
        let mut dark = Vec::new();
        try_sparkling(
            &mut UnifiedRandom::new(seed as i32),
            100,
            40,
            1,
            [0.05, 0.05, 0.05, 1.0],
            on_screen,
            None,
            None,
            None,
            &mut dark,
        );
        assert!(dark.is_empty());
        // The off-screen cull (`Dust.cs:102-108`): a request box outside the
        // view + 400 px margin draws NOTHING and consumes only the
        // 1-in-20000 gate roll — the six spawn draws (`:177-197`) never run.
        // The view here is `(-400,-400)..(1040,880)`, so `(1593, 646)` misses.
        let mut off_screen_rng = UnifiedRandom::new(seed as i32);
        let mut off = Vec::new();
        try_sparkling(
            &mut off_screen_rng,
            100,
            40,
            1,
            [1.0, 1.0, 1.0, 1.0],
            ScreenInfo {
                position: [0.0, 0.0],
                width: 640.0,
                height: 480.0,
            },
            None,
            None,
            None,
            &mut off,
        );
        assert!(off.is_empty(), "an off-screen sparkle box must be culled");
        let mut expected = UnifiedRandom::new(seed as i32);
        let _ = expected.next_range(0, 20000);
        assert_eq!(
            off_screen_rng.next_range(0, 20000),
            expected.next_range(0, 20000),
            "the cull must consume only the gate roll"
        );
    }

    /// C1099 / C1100: the per-cell raw light (`Lighting.GetColor`,
    /// `WaterfallManager.cs:678`) is evaluated once per cell and reused for
    /// both `TrySparkling` and `StylizeColor` — not twice for k > 50.
    #[test]
    fn a5_c1099_waterfall_light_lookup_is_hoisted_once() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let at = src
            .find("pub(super) fn draw_waterfall")
            .expect("draw_waterfall");
        let end = src[at..]
            .find("\nfn rain_frames")
            .map(|i| at + i)
            .expect("rain_frames follows draw_waterfall");
        let body = &src[at..end];
        let start = body
            .find("let mut num34 = -1i32;")
            .expect("the retile block head");
        let finish = body
            .find("let alpha = get_alpha(")
            .expect("the alpha/stylize call");
        let cell = &body[start..finish];
        assert_eq!(
            cell.matches("light_tint(light, style, num13, num14, time)")
                .count(),
            1,
            "the per-cell light_tint must be computed once (C1099/C1100)"
        );
        let raw = cell
            .find("let raw = light_tint(light, style, num13, num14, time);")
            .expect("the hoisted raw light");
        let sparkle = cell.find("if k > 50 {").expect("the k > 50 block");
        assert!(raw < sparkle, "light_tint sits before the k > 50 block");
    }
}
