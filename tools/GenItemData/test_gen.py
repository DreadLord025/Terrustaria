#!/usr/bin/env python3
"""GenItemData test suite — DW-1.1..DW-1.4 acceptance checks.

Run:  python tools/GenItemData/test_gen.py   (exit 0 = all pass)

Every pinned value carries its C# citation; the fixtures are parsed from the
real decompiled sources through the same pipeline the generator uses.
"""

import hashlib
import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen  # noqa: E402

ALL_VARIANTS = []
TMP = Path(tempfile.mkdtemp(prefix="genitemdata-test-"))
OUT = TMP / "itemdata.rs"


def build_once():
    rows, variants = gen.run_pipeline(OUT)
    global ALL_VARIANTS
    ALL_VARIANTS = variants
    return rows


def fail(msg):
    print("FAIL:", msg)
    sys.exit(1)


def check(cond, msg):
    if not cond:
        fail(msg)


# ---------------------------------------------------------------------------
# DW-1.1 — idempotent regen (run twice, byte-identical output)
# ---------------------------------------------------------------------------
def test_dw_1_1_idempotent_regen():
    build_once()
    sha1 = hashlib.sha256(OUT.read_bytes()).hexdigest()
    build_once()
    sha2 = hashlib.sha256(OUT.read_bytes()).hexdigest()
    check(sha1 == sha2, "regen changed the output (DW-1.1): %s != %s" % (sha1, sha2))
    print("ok DW-1.1 idempotent regen: sha", sha1[:16])


# ---------------------------------------------------------------------------
# DW-1.2 — spot sample across the five ranges, hand-verified vs Item.cs
# ---------------------------------------------------------------------------
def test_dw_1_2_spot_sample():
    rows = build_once()

    def row(i):
        return rows[i]

    # Dirt (id 2) — case 2 block, Item.cs:1399-1407: consumable, autoReuse,
    # createTile 0, 12x12, useStyle 1, 15/10; ResetStats damage -1 (:41201).
    r = row(2)
    check((r["useTime"], r["useAnimation"], r["useStyle"]) == (10, 15, 1), "dirt timings")
    check(r["autoReuse"] is True and r["consumable"] is True, "dirt reuse/consume")
    check(r["createTile"] == 0 and (r["width"], r["height"]) == (12, 12), "dirt tile/size")
    check(r["damage"] == -1 and r["value"] == 0, "dirt damage/value")
    check(r["maxStack"] == 9999, "dirt CommonMaxStack (Item.cs:82, :41207)")

    # Torch (id 8) — holdStyle 1 (the epilogue food rule does NOT apply; the
    # case body sets holdStyle), tile 4, value 50.
    r = row(8)
    check(r["holdStyle"] == 1, "torch holdStyle (case 8)")
    check(r["createTile"] == 4 and r["value"] == 50, "torch tile/value")

    # Wooden door (id 25) — Item.cs:1630-1638: the one placement without
    # autoReuse, value 200, consumable, 14x28, tile 10.
    r = row(25)
    check(r["autoReuse"] is False, "door no autoReuse (Item.cs:1630-1638)")
    check(r["value"] == 200 and r["consumable"] is True, "door value/consume")
    check(r["createTile"] == 10 and (r["width"], r["height"]) == (14, 28), "door tile/size")

    # Shuriken (id 42) — Item.cs:1790-1803: shoot 3, damage 10, style 1, 15/15,
    # no autoReuse, ranged class flag.
    r = row(42)
    check(r["shoot"] == 3 and r["damage"] == 10, "shuriken shoot/damage (Item.cs:1790+)")
    check((r["useTime"], r["useAnimation"], r["useStyle"]) == (15, 15, 1), "shuriken timings")
    check(r["autoReuse"] is False, "shuriken no autoReuse")
    check(r["ranged"] is True and r["melee"] is False, "shuriken class flags")

    # Flower of Fire (id 112) — Item.cs:2481-2503: damage 48, mana 9, kb 5.5,
    # rare 3, value hellPrice = sellPrice(0,2,50) = (50*100+2*10000)*5 = 125000
    # (sellPrice's *5 factor, Item.cs:41613-41616).
    r = row(112)
    check(r["damage"] == 48 and r["mana"] == 9, "flower-of-fire damage/mana")
    check(r["knockBack"] == 5.5 and r["rare"] == 3, "flower-of-fire kb/rare")
    check(r["value"] == 125000, "flower-of-fire hellPrice 125000")
    check(r["magic"] is True, "flower-of-fire class flag (noMelee is a named skip)")

    # Wooden/iron bow (id 99) — SD1 case 99: style 5, useAmmo Arrow (=40),
    # shoot 1, damage 8, no autoReuse.
    r = row(99)
    check(r["useStyle"] == 5 and r["useAmmo"] == 40, "bow style/ammo (case 99)")
    check(r["shoot"] == 1 and r["autoReuse"] is False, "bow shoot/reuse")

    # Cobalt drill (id 385) — Item.cs:5108-5124: useTime 13, useAnimation 25,
    # pick 110; the drill epilogue ×0.6 min 1 (Item.cs:41089-41102) → 7/15.
    r = row(385)
    check((r["useTime"], r["useAnimation"]) == (7, 15), "drill ×0.6 rule (13→7, 25→15)")
    check(r["pick"] == 110, "drill pick power")

    # Golf ball dyed red (id 4251, SD5) — projectile 748, rare 2, value 10000.
    r = row(4251)
    check(r["shoot"] == 748 and r["rare"] == 2 and r["value"] == 10000, "golf ball row")

    # Redirect 1803-1807 → 1533+id-1803 (Item.cs:41107-41110): the row adopts
    # the target's data wholesale.
    for k in range(1803, 1808):
        a, b = rows[k], rows[1533 + k - 1803]
        check(a == b, "redirect %d == %d" % (k, 1533 + k - 1803))

    # Deprecated → air (Item.cs:41112-41115): 2772 is in Sets.Deprecated
    # (ItemID.cs:1098) — its row is the stock reset, not the case body.
    r = row(2772)
    stock = gen.stock_row()
    stock["name"] = "None"  # TurnToAir ⇒ SetDefaults(0): id 0's name rides along
    stock["stack"] = 0      # and the dispatcher's type==0 stack rule (Item.cs:40875-40878)
    check(r == stock, "deprecated 2772 zeroed (TurnToAir)")

    print("ok DW-1.2 spot sample (9 ids + redirect + deprecated)")


def test_dw_1_2_variants():
    rows = build_once()
    # The captured variant deltas: type 112 Stronger (Item.cs:2495-2502) —
    # rare 6, value 500000, damage 85, 12/12; 25 in-case rows total.
    vs = ALL_VARIANTS
    overrides = [o for o in vs if o[0] == 112 and o[1] == "Stronger" and o[3] == "delta"]
    check(len(overrides) == 1, "112 has exactly one Stronger delta, got %d" % len(overrides))
    ops = dict((f, v) for (_op, f, v) in overrides[0][2])
    check(ops.get("rare") == 6 and ops.get("value") == 500000, "112 stronger rare/value")
    check(ops.get("damage") == 85, "112 stronger damage")
    check(ops.get("useAnimation") == 12 and ops.get("useTime") == 12, "112 stronger timings")
    n_checks = len([o for o in vs if o[3] in ("delta", "restore")])
    check(n_checks == 25, "25 in-case Variant checks (22 delta + 3 restore), got %d" % n_checks)
    print("ok DW-1.2 variant deltas (112 Stronger + 25 total)")


# ---------------------------------------------------------------------------
# DW-1.3 — fail-loud on an unknown statement form
# ---------------------------------------------------------------------------
def test_dw_1_3_unknown_form_fails_loud():
    try:
        gen.parse_stmts(["\t\t\ttotallyUnknownCall(1, 2, 3);"], 0, 1, "Item.cs")
    except SystemExit as e:
        msg = str(e)
        check("Item.cs" in msg and ("unsupported statement" in msg or "unsupported method call" in msg),
              "fail-loud message names source and reason: %r" % msg)
        print("ok DW-1.3 unknown form fails loud:", msg.strip()[:70])
        return
    fail("unknown statement did not fail (DW-1.3)")


# ---------------------------------------------------------------------------
# DW-1.4 — whitelist form coverage from real sources + epilogue rules
# ---------------------------------------------------------------------------
def _collect_calls(st, out):
    """Recursively gather helper-call names from parsed statement tuples
    (case bodies live in dicts — casemap/default of 'switch' nodes)."""
    if isinstance(st, dict):
        for v in st.values():
            _collect_calls(v, out)
        return
    if isinstance(st, list):
        for sub in st:
            _collect_calls(sub, out)
        return
    if not isinstance(st, tuple):
        return
    if st[0] == "call":
        out.add(st[2])
    for part in st:
        _collect_calls(part, out)


def test_dye_and_legacy_size_tables():
    """The 1.4.6.2 DyeInitializer replay and the pinned 1.4.5.8 sizes."""
    armor, hair = gen.parse_dye_shader_ids()
    check(armor.get(1969) == 85, "Team Dye 1969 armor shader 85 (DyeInitializer.cs:92)")
    check([hair.get(i) for i in range(1977, 1987)] == list(range(1, 11)),
          "hair dyes 1977-1986 = 1..10 (DyeInitializer.cs:153-395)")
    check(hair.get(2863) == 11 and hair.get(3259) == 12,
          "legacy hair dyes 2863=11, 3259=12")
    sizes = gen.parse_legacy_sizes()
    check(sizes.get(1125) == (12, 12), "legacy 1.4.5.8 size 1125 = 12x12")
    check(sizes.get(1178) == (24, 18), "legacy 1.4.5.8 size 1178 = 24x18")
    check(sizes.get(1935) == (18, 18), "legacy 1.4.5.8 size 1935 = 18x18")
    print("ok dye shader maps (1969=85, 1977-1986=1..10) + legacy sizes")


def test_dw_1_4_form_coverage():
    item_lines = gen.read_lines(gen.DEC / "Item.cs")

    # Every helper the C# bodies call is ported in HELPER_TABLE.
    called = set()
    for sig in ["private void SetDefaults%d(int type)" % k for k in range(1, 6)] + \
               ["private void SetFoodDefaults(int type)"]:
        lo, hi = gen.find_method_span(item_lines, sig, "Item.cs")
        for st in gen.parse_stmts(item_lines, lo + 1, hi - 1, "Item.cs"):
            _collect_calls(st, called)
    missing = called - set(gen.HELPER_TABLE)
    check(not missing, "helpers called by C# but not ported: %s" % sorted(missing))
    unused = set(gen.HELPER_TABLE) - called
    if unused:
        print("note: ported helpers never called by SD bodies:", sorted(unused))

    # All 86 IsFood ids have SetFoodDefaults cases (ItemID.cs Sets.IsFood).
    itemid_text = "\n".join(gen.read_lines(gen.DEC / "ID/ItemID.cs"))
    food = gen.parse_bool_set(itemid_text, "Sets.IsFood", "ItemID.cs")
    check(len(food) == 86, "IsFood set size 86, got %d" % len(food))
    rows = build_once()
    dep = gen.parse_bool_set(itemid_text, "Sets.Deprecated", "ItemID.cs")
    for i in food:
        if i in dep:
            continue  # TurnToAir zeroes deprecated foods (Item.cs:41112-41115)
        check(rows[i]["useStyle"] in (2, 9), "food %d got DefaultToFood style" % i)
        check(rows[i]["holdStyle"] == 1, "food %d holdStyle 1 (Item.cs:41103-41106)" % i)

    # Bait rare ladder (Item.cs:41028-41042): bait >= 50 → rare 3, >= 30 → 2,
    # >= 15 → 1 — holds for every row whose case set a bait value.
    ladder_ok = all(
        (r["bait"] < 15) or (r["rare"] == (3 if r["bait"] >= 50 else 2 if r["bait"] >= 30 else 1))
        for r in rows)
    check(ladder_ok, "bait rare ladder violated")

    # projHook zeroing (Item.cs:41083-41088): every hook item zeroes use
    # style/time/animation. Hook items are derived from Projectile aiStyle 7
    # (Main.cs:6612-6624); rows must be self-consistent with that set.
    hooks = {i for i in range(gen.ITEM_COUNT)
             if rows[i]["useStyle"] == 0 and rows[i]["useTime"] == 0
             and rows[i]["useAnimation"] == 0 and rows[i]["shoot"] > 0}
    check(len(hooks) > 0, "projHook zeroing produced no rows")
    for i in sorted(hooks)[:5]:
        print("   hook item %d zeroed (shoot %d)" % (i, rows[i]["shoot"]))

    # netDefaults negative table present (Item.cs:1206-1362): -1 → 3521.
    neg = dict(build_once() and _negative_table())
    check(neg.get(-1) == 3521, "netDefaults -1 → 3521, got %r" % neg.get(-1))
    check(len(neg) == 48, "48 negative ids, got %d" % len(neg))

    # OnCreated (Item.cs:41126-41132): 5437 → 5358.
    text = OUT.read_text(encoding="utf-8")
    check("(5437, 5358)" in text, "ON_CREATED carries 5437 → 5358")

    print("ok DW-1.4 form coverage (helpers, food 86, bait ladder, hooks, netDefaults, OnCreated)")


def _negative_table():
    text = OUT.read_text(encoding="utf-8")
    block = text.split("NEGATIVE_DEFAULTS", 1)[1].split("];", 1)[0]
    pairs = []
    for a, b in gen.re.findall(r"\((-?\d+), (\d+)\)", block):
        pairs.append((int(a), int(b)))
    return dict(pairs)


# ---------------------------------------------------------------------------
# DW-1.5 — the committed table is current (the S1-F-17 freeze)
# ---------------------------------------------------------------------------
def test_dw_1_5_committed_table_is_current():
    """A fresh pipeline run must reproduce the committed `itemdata.rs` exactly.

    This is the generator round-trip that freezes the 6 196-row table (S1-F-17):
    if the decompiled `Item.cs` changes, the generator output changes and this
    fails; if someone hand-edits `itemdata.rs`, it fails too. `gen.check` is the
    same comparison the `--check` mode runs, so the test exercises the shipping
    path rather than a private copy of the logic.
    """
    committed = gen.OUT
    check(committed.exists(), "committed itemdata.rs is missing: %s" % committed)
    before = committed.read_text(encoding="utf-8")
    rc = gen.check(committed)
    check(rc == 0, "gen.check reported drift (rc=%d)" % rc)
    after = committed.read_text(encoding="utf-8")
    check(before == after, "gen.check rewrote the committed file (must be read-only)")
    print("ok DW-1.5 committed itemdata.rs is current (%d bytes)" % len(before))


# ---------------------------------------------------------------------------
# Audit 4 pins: IsAMaterial is requiredItem-only (Recipe.cs:15205-15239; a
# crafted result never becomes a material); dye/hair_dye come from replaying
# DyeInitializer.Load 1.4.6.2 (bare Load*() calls); projHook items 3020-3023
# end 0/0/0 through the dispatcher epilogue (Item.cs:41083-41088;
# Projectile.cs:5653-5677 aiStyle 7 -> Main.cs:6907 projHook).
# ---------------------------------------------------------------------------
def test_audit4_material_dye_hooks():
    rows = build_once()
    # A10-0018: these ids are crafted walls / platforms; the reverse-recipe
    # passes (Recipe.cs:16648-16694, called at :15148-15149) turn them into
    # requiredItem[0] of a synthetic recipe (:16657/:16681, marked at :15224),
    # so they ARE materials. The pre-fix pins here had missed those passes.
    for i in (2432, 2433, 2691, 2696, 2698, 2744, 3238, 3273, 3340, 3341,
              3342, 3343, 3344, 3345, 3346, 3348, 3472, 3584):
        check(rows[i]["material"] is True,
              "id %d is a reverse wall/platform recipe ingredient -> IsAMaterial true" % i)
    check(rows[2]["material"] is True, "id 2 is a requiredItem -> material true")
    check(rows[2864]["dye"] == 86 and rows[2863]["hairDye"] == 11, "dye 2864/2863")
    check(rows[3190]["dye"] == 84 and rows[3526]["dye"] == 116, "dye 3190/3526")
    check(rows[3259]["hairDye"] == 12, "hairDye 3259")
    check(rows[1969]["dye"] == 85 and rows[1007]["dye"] == 1, "dye 1969/1007")
    for i in (3020, 3021, 3022, 3023):
        check(rows[i]["useStyle"] == 0 and rows[i]["useTime"] == 0
              and rows[i]["useAnimation"] == 0,
              "hook %d zeroed by epilogue (Item.cs:41083-41088)" % i)
    # p01432: 3665 is not a wall/platform (no reverse recipe) and appears only
    # as the createItem of the 3665..3704 TextureCopyLoad loop
    # (Recipe.cs:6524-6532), whose ingredient is TextureCopyLoad[i] (keys
    # 3665..3704, never 3665) -> IsAMaterial false (Recipe.cs:15205-15239).
    check(rows[3665]["material"] is False,
          "id 3665 is never a requiredItem -> IsAMaterial false")
    check(rows[3347]["material"] is True, "id 3347 Desert Fossil is a requiredItem")
    # SetFoodDefaults tail (Item.cs:40602-40612): 3195 rare (int)(11/4f)=2,
    # 3532 rare (int)(18/4f)=4 (the audit compared only DefaultToFood/SetShopValues).
    check(rows[3195]["rare"] == 2 and rows[3532]["rare"] == 4,
          "food rare from SetFoodDefaults tail")
    # 3464 Stardust Drill: SetDefaults3(2774) gives 4/25/3, then the drill
    # epilogue scales to (int)(4*0.6)=2, (int)(25*0.6)=15, tileBoost 3-1=2
    # (IsDrill 3464, ItemID.cs:254; Item.cs:41089-41102).
    check((rows[3464]["useTime"], rows[3464]["useAnimation"],
           rows[3464]["tileBoost"]) == (2, 15, 2), "3464 drill epilogue")
    for i in (3572, 3623):
        check((rows[i]["useStyle"], rows[i]["useTime"], rows[i]["useAnimation"])
              == (0, 0, 0), "hook %d zeroed by epilogue (proj 646/652 aiStyle 7)" % i)
    print("ok audit4 material/dye/hook pins")


def test_a10_0018_reverse_recipe_materials():
    """CreateReverseWallRecipes / CreateReversePlatformRecipes (Recipe.cs:16648-16694,
    called at :15148-15149) make the crafted wall/platform the requiredItem[0] of
    a synthetic reverse recipe (:16657/:16681), so UpdateWhichItemsAreMaterials
    (:15224) marks it IsAMaterial (A10-0018)."""
    rows = build_once()
    # walls (Dirt Wall 30, Wood Wall 93, Gray Brick Wall 130, Copper Plating Wall
    # 2432, Crystal Block Wall 3238, Lunar Brick Wall 3472, Ebonstone Echo 4486,
    # Shimmer Fall Wall 5494) and platforms (Wood Platform 94, Blue Brick
    # Platform 1384, Cactus Platform 2744, Stone Platform 4416)
    for i in (30, 93, 94, 130, 1384, 2432, 2744, 3238, 3472, 4416, 4486, 5494):
        check(rows[i]["material"] is True,
              "id %d reverse-recipe wall/platform must be material" % i)
    # already ingredients before the fix
    check(rows[26]["material"] is True and rows[392]["material"] is True,
          "26 Stone Wall / 392 Glass Wall material")
    # explicit `material = false` overrides survive: coins 71-74
    # (Item.cs:2098/2117/2136/2154), Mech bosses 544/556/557 (:6802/:6906/:6917)
    for i in (71, 72, 73, 74, 544, 556, 557):
        check(rows[i]["material"] is False, "id %d explicit material=false override" % i)
    # 1042 recipe-ingredient ids + 308 reverse wall/platform ids = 1350
    n_true = sum(1 for r in rows if r["material"])
    check(n_true == 1350, "expected 1350 material ids (1042 + 308), got %d" % n_true)
    # a crafted result that is not a wall/platform gets no reverse recipe
    check(rows[3665]["material"] is False, "id 3665 Fake Chest stays non-material")
    print("ok A10-0018 reverse wall/platform recipe materials (1350 ids)")


def test_a10_0079_item_names_from_localization():
    """`ItemDef.name` is the en-US `ItemName.*` row (A10-0079; Lang.cs:481-501,
    Item.cs:331), with NAME_OVERRIDES/display_split only as the missing-key fallback."""
    rows = build_once()
    text = gen.ITEMS_LOC_JSON.read_text(encoding="utf-8-sig")
    item_names = gen.json.loads(gen.re.sub(r",(\s*[}\]])", r"\1", text))["ItemName"]
    consts = gen.parse_id_consts(gen.ITEMID_CS, "ItemID")
    by_value = {}
    for const_name, value in consts.items():
        if 0 <= value < gen.ITEM_COUNT:
            by_value.setdefault(value, const_name)
    names = [by_value[i] for i in range(gen.ITEM_COUNT)]
    itemid_text = "\n".join(gen.read_lines(gen.ITEMID_CS))
    deprecated = gen.parse_bool_set(itemid_text, "Sets.Deprecated", "ItemID.cs")
    redirect = {226: 227}
    redirect.update({1803 + k: 1533 + k for k in range(5)})
    localized = 0
    for i in range(gen.ITEM_COUNT):
        src = 0 if i in deprecated else redirect.get(i, i)
        ident = names[src]
        loc = item_names.get(ident)
        if loc:
            loc = gen.re.sub(r"\{\$ItemName\.(\w+)\}",
                             lambda m: item_names.get(m.group(1), m.group(0)),
                             loc).strip()
        if loc:
            want = loc
            localized += 1
        else:
            want = gen.NAME_OVERRIDES.get(i, gen.display_split(ident))
        check(rows[i]["name"] == want,
              "id %d name %r != %r (ItemName.%s)" % (i, rows[i]["name"], want, ident))
    check(localized == 6162, "expected 6162 localized rows, got %d" % localized)
    # the finding's broken-connector sample
    for i, want in [(3069, "Wand of Sparking"), (1019, "Red and Black Dye"),
                    (1326, "Rod of Discord"), (1248, "Eye of the Golem"),
                    (1993, "Firefly in a Bottle"), (1571, "Scourge of the Corruptor"),
                    (4622, "Smoothie of Darkness"),
                    (1422, "Something Evil is Watching You"),
                    (968, "Marshmallow on a Stick"), (987, "Blizzard in a Bottle")]:
        check(rows[i]["name"] == want, "id %d -> %r, want %r" % (i, rows[i]["name"], want))
    print("ok A10-0079 ItemDef.name from localization (%d ids + samples)" % localized)


def main():
    test_dw_1_1_idempotent_regen()
    test_dw_1_2_spot_sample()
    test_dw_1_2_variants()
    test_dw_1_3_unknown_form_fails_loud()
    test_dye_and_legacy_size_tables()
    test_dw_1_4_form_coverage()
    test_audit4_material_dye_hooks()
    test_a10_0018_reverse_recipe_materials()
    test_a10_0079_item_names_from_localization()
    test_dw_1_5_committed_table_is_current()
    shutil.rmtree(TMP, ignore_errors=True)
    print("ALL GEN TESTS PASSED")


if __name__ == "__main__":
    main()
