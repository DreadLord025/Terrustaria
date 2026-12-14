#!/usr/bin/env python3
"""gen_recipes test suite — S1-L-11 acceptance checks.

Run:  python tools/test_gen_recipes.py   (exit 0 = all pass)

The reverse-recipe rule is re-derived here independently of
`gen_recipes.reverse_pass` (a straight transcription of
`Recipe.CreateReverseWallRecipes` / `CreateReversePlatformRecipes`,
`Recipe.cs:16678-16702` / `:16652-16676`), so a regression in the two-pass
insertion logic or in the C# item-data parse shows up as a mismatch against
the committed `recipes_gen.rs`.
"""

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_recipes  # noqa: E402

# The executed Add* sites of `Recipe.SetupRecipes` (1.4.5.8) — 3 292 rows:
# 2 893 authored rows plus the 21 `Recipe.AddStandardFurnitureSetRecipes(...)`
# calls x 19 pieces = 399 furniture-set rows (G2-1; Pine calls the helper
# twice). The 2 895 base counted two phantom `<`-loop rows (FireworkFountain
# 2738, a second ScorpionCage); the count was 2 480 until S1-L-11d (the tail
# branch dropped the 414 rows between the last expansion mark and the reverse
# tail).
GOLDEN_AUTHORED = 3292
GOLDEN_REVERSE = 311


def fail(msg):
    print("FAIL:", msg)
    sys.exit(1)


def check(cond, msg):
    if not cond:
        fail(msg)


def csharp_reverse_plan(rows, ctx):
    """Straight transcription of the C# derivation: walls first
    (`Recipe.cs:15148`), platforms second (`:15149`); each pass captures the
    table at entry and the flip lands right after its source."""
    plan = []
    cur = list(rows)
    for want_walls in (True, False):
        nxt = []
        for row in cur:
            nxt.append(row)
            if row is None or isinstance(row, tuple):
                continue
            slots = [s for s in row.required if s]
            if len(slots) != 1:
                continue   # `requiredItem[1].type == 0`
            src = slots[0]
            cid = row.create[0]
            if want_walls:
                # `createItem.createWall > 0 && requiredItem[0].createWall == -1`
                hit = ctx.cs_walls.get(cid, -1) > 0 and ctx.cs_walls.get(src[0], -1) == -1
            else:
                # `createItem.createTile >= 0 && TileID.Sets.Platforms[createTile]`
                t = ctx.cs_tiles.get(cid, -1)
                hit = t >= 0 and t in ctx.platforms
            if hit:
                nxt.append(("rev", cid, row.create[1], src[0], src[1], row.tile))
        cur = nxt
    plan = [x[1:] for x in cur if isinstance(x, tuple)]
    return plan


def main():
    ctx = gen_recipes.Ctx()
    check(not ctx.warnings, f"generator warnings: {ctx.warnings[:5]}")

    rows = gen_recipes.validate(gen_recipes.parse_all(ctx), ctx)
    check(len(rows) == GOLDEN_AUTHORED, f"authored rows {len(rows)} != {GOLDEN_AUTHORED}")

    # G2-1 — the parametric furniture-set helper. The C# calls it 21 times
    # (`Recipe.cs:16446-16542`, Pine twice) and its body holds 19
    # `Recipe.AddRecipe();` (`Recipe.cs:16545-16607`); all 399 rows must be in
    # the table, not silently dropped by the old zero-arg-only splice.
    call_sites = len(
        re.findall(r"(?<!static void )(?:Recipe\.)?AddStandardFurnitureSetRecipes\(", ctx.recipe_cs)
    )
    per_set = len(
        re.findall(r"(?:Recipe\.)?AddRecipe\(\);", ctx.helper_defs["AddStandardFurnitureSetRecipes"][1])
    )
    check(call_sites == 21, f"AddStandardFurnitureSetRecipes calls {call_sites} != 21")
    check(per_set == 19, f"per-set recipe count {per_set} != 19")
    check(
        len(rows) == 2893 + call_sites * per_set,
        f"authored rows {len(rows)} != 2893 + {call_sites}x{per_set}",
    )

    by_create = {}
    for row in rows:
        by_create.setdefault(row.create[0], []).append(row)

    def has_recipe(cid, item, stack, tile):
        return any(
            row.required == [[item, stack, None]] and row.tile == tile
            for row in by_create.get(cid, [])
        )

    # Bathtub rows (primaryMaterial x14) across the override arms:
    # Feywood (Living Loom 304), Hallowed (default Sawmill 106),
    # Gothic (Bone Welder 300), Boulder (Heavy Work Bench 283).
    check(has_recipe(5689, 5710, 14, 304), "missing Feywood Bathtub 5689")
    check(has_recipe(5712, 5733, 14, 106), "missing Hallowed Bathtub 5712")
    check(has_recipe(5739, 5922, 14, 300), "missing Gothic Bathtub 5739")
    check(has_recipe(6111, 6132, 14, 283), "missing Boulder Bathtub 6111")
    # Pine calls the helper twice with two primary materials for the same 19
    # result ids (`Recipe.cs:16486-16487`).
    check(has_recipe(5840, 1872, 14, 106), "missing Pine Bathtub from Pine Wood")
    check(has_recipe(5840, 5930, 14, 106), "missing Pine Bathtub from Pine (2nd)")
    # A default (overrideStation = -1) workbench gets NO station; the override
    # sets emit `SetCraftingStation(overrideStation)` for the workbench arm.
    fey_bench = [r for r in by_create.get(5707, []) if r.required == [[5710, 10, None]]]
    check(bool(fey_bench) and fey_bench[0].tile == 304, "Feywood Workbench 5707 station")
    pine_bench = [r for r in by_create.get(5856, []) if r.required == [[1872, 10, None]]]
    check(bool(pine_bench) and pine_bench[0].tile is None, "Pine Workbench 5856 station")
    # The chest's IronBar group binds to the authored 22 slot (`:16582`).
    fey_chest = [r for r in by_create.get(5697, []) if r.required and r.required[0][0] == 5710]
    check(
        bool(fey_chest)
        and fey_chest[0].required[1] == [22, 2, "IRON_BAR"],
        "Feywood Chest 5697 IronBar group",
    )

    # The two gated rows the C# marks (`Recipe.cs:1706`/`:14895`/
    # `:15046`) must be present with their flags.
    gated = {
        "need_torch_gods_favor": [r.create[0] for r in rows if r.flags.get("need_torch_gods_favor")],
        "need_mechdusa": [r.create[0] for r in rows if r.flags.get("need_mechdusa")],
    }
    check(
        gated["need_torch_gods_favor"] == [5573, 5638],
        f"needTorchGodsFavor rows {gated['need_torch_gods_favor']} != [5573, 5638]",
    )
    check(
        gated["need_mechdusa"] == [5334],
        f"needMechdusa rows {gated['need_mechdusa']} != [5334]",
    )

    out = gen_recipes.reverse_rows(rows, ctx)
    reverse_rows = [r for r in out if r.flags.get("reverse")]
    check(len(reverse_rows) == GOLDEN_REVERSE, f"reverse rows {len(reverse_rows)} != {GOLDEN_REVERSE}")

    # The emitted reverse rows must equal the independently transcribed rule.
    plan = csharp_reverse_plan(rows, ctx)
    check(len(plan) == GOLDEN_REVERSE, f"rule-derived reverse {len(plan)} != {GOLDEN_REVERSE}")
    for row, (cid, cstack, item, istack, tile) in zip(reverse_rows, plan):
        check(
            row.create == [item, istack]
            and row.required == [[cid, cstack, None]]
            and row.tile == tile,
            f"reverse row mismatch: emitted {row.create}/{row.required} vs rule {item}x{istack}<-{cid}x{cstack}",
        )

    # Spot checks with the C# citation (a platform and a wall source).
    by_item = {(r.create[0], r.required[0][0]): r for r in reverse_rows}
    # FrozenPlatform (tile 19, a Sets.Platforms member) -> Ice Block.
    check((664, 3908) in by_item, "missing reverse: Ice Block <- 2 FrozenPlatform (tile 19)")
    # LivingLeafWall (createWall 60) -> Wood; the ingredient has no wall.
    check((9, 3584) in by_item, "missing reverse: Wood <- 4 LivingLeafWall (wall 60)")

    # The committed table must match a fresh run (the `--check` contract).
    text = gen_recipes.emit(out, ctx)
    committed = gen_recipes.OUT.read_text(encoding="utf-8")
    check(text == committed, "recipes_gen.rs is out of date - rerun tools/gen_recipes.py")

    print(f"ok: {GOLDEN_AUTHORED} authored + {GOLDEN_REVERSE} reverse rows")


if __name__ == "__main__":
    main()
