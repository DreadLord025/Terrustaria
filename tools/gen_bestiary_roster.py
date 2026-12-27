#!/usr/bin/env python3
"""Generate the vanilla 546-entry bestiary roster from the decompiled C#.

The C# builds `BestiaryDatabase.Entries` as:

  * `AddEmptyEntries_CrittersAndEnemies_Automated` (BestiaryDatabaseNPCsPopulator
    .cs:765-782): every `ContentSamples.NpcsByNetId` net id that is not in
    `NPCID.Sets.NPCBestiaryDrawOffset[..].Hide` and not `isLikeATownNPC`,
    registered as `BestiaryEntry.Enemy` or `BestiaryEntry.Critter`; plus
  * `AddTownNPCs_Manual` (:716-758): the 40 town rows.

`ContentSamples.NpcBestiarySortingId` (CreateBestiarySortingIds,
ContentSamples.cs:1069-1078) numbers those exact entries (minus the Hide rows)
from 1; the generated `bestiary_sorting_ids.rs` is the authoritative net-id
list of the same set (546 ids).  This generator emits one `BestiaryEntryDef`
per id, in net-id order (the lookup order of `bestiary_sorting_ids.rs`; the C#
`database.Entries` itself lists the automated rows in `ContentSamples.NpcsByNetId`
order and the manual town rows at the end), with:

  * `credit_id` — `ContentSamples.NpcBestiaryCreditIdsByNpcNetIds[net]`
    (NPCID.Search.GetName + the ModifyNPCIds remaps), recomputed for EVERY
    row from `parse_credits` — the previous rows' strings are not trusted
    (F1: the 26 remaps, incl. the Scarecrow 306-314 fold onto 305);
  * `kind`/`variant` — the port's kind: kept rows keep their current mapping,
    the 96 missing rows map NPCID const name -> `NpcKind::<name>` (the
    `Slime` variant rows -1/-10 ride `SlimeVariant::Slimeling`/`Jungle`);
  * `quick_unlock` — `BestiaryEntry.Enemy`'s boss rule: `nPC.boss ||
    NPCID.Sets.ShouldBeCountedAsBossForBestiary[type]`;
  * `name` — `Lang.GetNPCName` = the en-US `NPCName.<const>` row.

The star table `VANILLA_STARS` is `ContentSamples.NpcBestiaryRarityStars`
(FillNpcRarities: the override rows + the formula over the Classic
`SetDefaults` sample) and is the census the `w4_c37_the_star_census` test
pins.

Run from the repo root:
    python tools/gen_bestiary_roster.py [--check]

`--check` only verifies the committed output is current (exit 1 on drift).
"""
import json
import re
import sys
import runpy
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEC = ROOT / "decompiled" / "Terraria"
BESTIARY = ROOT / "crates" / "tr-app" / "src" / "bestiary.rs"
SORTING = ROOT / "crates" / "tr-app" / "src" / "bestiary_sorting_ids.rs"
OUT = ROOT / "crates" / "tr-app" / "src" / "bestiary_roster.rs"
NPCID_CS = DEC / "ID" / "NPCID.cs"
CS = DEC / "ID" / "ContentSamples.cs"
NPCS_JSON = ROOT / "decompiled" / "Terraria.Localization.Content.en-US.NPCs.json"
NPC_RS = ROOT / "crates" / "tr-app" / "src" / "npc.rs"

SLIME_CONST = {
    "BLUE_SLIME": 1,
    "SLIMELING": -1,
    "JUNGLE_SLIME": -10,
    "GREEN_SLIME": -3,
    "PINKY": -4,
    "BABY_SLIME": -5,
    "BLACK_SLIME": -6,
    "PURPLE_SLIME": -7,
    "RED_SLIME": -8,
    "YELLOW_SLIME": -9,
}


def brace_block(s, start):
    """Return (body_start, body_end, after) for the `{` block starting at/near start."""
    i = s.index("{", start)
    d = 0
    j = i
    while j < len(s):
        if s[j] == "{":
            d += 1
        elif s[j] == "}":
            d -= 1
            if d == 0:
                return i + 1, j, j + 1
        j += 1
    raise ValueError("unbalanced braces")


def parse_entries(src):
    """Parse the current ENTRIES rows: net_id -> dict."""
    m = re.search(r"pub const ENTRIES[^=]*=\s*&\[", src)
    if not m:
        m = re.search(r"pub const ENTRIES[^=]*=\s*\[", src)
    if not m:
        return None
    arr_start = src.index("[", m.end() - 1)
    # bracket matching (nested arrays)
    d = 0
    j = arr_start
    while j < len(src):
        if src[j] == "[":
            d += 1
        elif src[j] == "]":
            d -= 1
            if d == 0:
                break
        j += 1
    block = src[arr_start + 1 : j]
    rows = {}
    pos = 0
    while True:
        k = block.find("BestiaryEntryDef", pos)
        if k < 0:
            break
        b = block.index("{", k)
        _, e, after = brace_block(block, b)
        body = block[b + 1 : e]
        pos = after
        nm = re.search(r"net_id:\s*(crate::loot_db::(\w+)|(-?\d+))", body)
        if not nm:
            continue
        net = SLIME_CONST[nm.group(2)] if nm.group(2) else int(nm.group(3))
        credit = re.search(r'credit_id:\s*"([^"]*)"', body).group(1)
        name = re.search(r'name:\s*"([^"]*)"', body).group(1)
        kind = re.search(r"kind:\s*NpcKind::(\w+)", body).group(1)
        vm = re.search(r"variant:\s*(None|Some\(SlimeVariant::(\w+)\))", body)
        variant = None if vm.group(1) == "None" else vm.group(2)
        quick = re.search(r"quick_unlock:\s*(true|false)", body).group(1) == "true"
        rows[net] = {
            "net_id": net,
            "credit_id": credit,
            "kind": kind,
            "variant": variant,
            "quick_unlock": quick,
            "name": name,
        }
    return rows


def parse_sorting():
    s = SORTING.read_text(encoding="utf-8")
    return [int(a) for a, _ in re.findall(r"\((-?\d+),\s*(-?\d+)\)", s)]


def parse_npcid():
    s = NPCID_CS.read_text(encoding="utf-8")
    consts = {}
    for m in re.finditer(r"public const short (\w+) = (-?\d+);", s):
        consts[int(m.group(2))] = m.group(1)
    return consts


def parse_credits(consts):
    """ContentSamples.ModifyNPCIds: credit id per net id."""
    credit = dict(consts)
    s = CS.read_text(encoding="utf-8")
    # A10-0084 / ContentSamples.cs:1007-1011: `short key = 499; for (int i = 498;
    # i <= 506; i++) arr[i] = arr[key];` folds a whole range onto one credit id.
    # Expand it to the literal assignments the loop below already understands.
    s = re.sub(
        r"short\s+key\s*=\s*(-?\d+);\s*"
        r"for\s*\(\s*int\s+i\s*=\s*(-?\d+);\s*i\s*<=\s*(-?\d+);\s*i\+\+\s*\)\s*\{\s*"
        r"npcBestiaryCreditIdsByNpcNetIds\[i\]\s*=\s*"
        r"npcBestiaryCreditIdsByNpcNetIds\[key\];\s*\}",
        lambda m: "".join(
            f"npcBestiaryCreditIdsByNpcNetIds[{i}] = npcBestiaryCreditIdsByNpcNetIds[{m.group(1)}]; "
            for i in range(int(m.group(2)), int(m.group(3)) + 1)
        ),
        s,
    )
    for m in re.finditer(
        r"npcBestiaryCreditIdsByNpcNetIds\[(-?\d+)\]\s*=\s*"
        r"npcBestiaryCreditIdsByNpcNetIds\[(-?\d+)\];",
        s,
    ):
        dst, src = int(m.group(1)), int(m.group(2))
        if src in credit:
            credit[dst] = credit[src]
    # Never silently drop an assignment shape the parser does not know.
    for m in re.finditer(r"npcBestiaryCreditIdsByNpcNetIds\[[^\]]+\]\s*=(?!=)[^;]+;", s):
        assert re.fullmatch(
            r"npcBestiaryCreditIdsByNpcNetIds\[-?\d+\]\s*=\s*"
            r"npcBestiaryCreditIdsByNpcNetIds\[-?\d+\];",
            m.group(0),
        ), f"unparsed ModifyNPCIds assignment: {m.group(0)}"
    return credit


def parse_npc_names():
    """The flat `NPCName` object: const name -> en-US display name."""
    text = NPCS_JSON.read_text(encoding="utf-8")
    i = text.index('"NPCName"')
    b = text.index("{", i)
    _, e, _ = brace_block(text, b)
    block = text[b + 1 : e]
    names = {}
    for m in re.finditer(r'"([^"]+)"\s*:\s*"([^"]*)"', block):
        names[m.group(1)] = m.group(2)
    # 1.4.6.2 stores some rows as Lang cross-references (`{$NPCName.X}`).
    for _ in range(4):
        changed = False
        for k, v in names.items():
            m = re.fullmatch(r"\{\$NPCName\.([^}]+)\}", v)
            if m and m.group(1) in names:
                names[k] = names[m.group(1)]
                changed = True
        if not changed:
            break
    return names


def parse_kinds():
    s = NPC_RS.read_text(encoding="utf-8")
    i = s.index("pub enum NpcKind {")
    b, e, _ = brace_block(s, i)
    body = s[b:e]
    kinds = set(re.findall(r"(?m)^\s*([A-Z][A-Za-z0-9_]*)\s*(?:,|$)", body))
    # Group / indented variants live on their own lines only.
    return kinds


def main():
    sorting = parse_sorting()
    want = set(sorting)
    assert len(want) == 546, f"the sorting table is {len(want)} ids, not 546"

    current = parse_entries(BESTIARY.read_text(encoding="utf-8"))
    if current is None:
        # Re-run after the switch to `pub use`: parse the generated module.
        current = parse_entries(OUT.read_text(encoding="utf-8"))
    assert current is not None, "no ENTRIES array to read"
    cur = set(current)
    missing = sorted(want - cur)
    extra = sorted(cur - want)
    print(f"current {len(cur)} / want {len(want)}; missing {len(missing)}, extra {len(extra)}")

    consts = parse_npcid()
    credits = parse_credits(consts)
    names = parse_npc_names()
    kinds = parse_kinds()

    # The C# FillNpcRarities sample + star formula (reuses the sorting
    # generator, run in --check mode so it never rewrites the table).
    argv = sys.argv
    sys.argv = ["gen_bestiary_sorting_ids.py", "--check"]
    try:
        g = runpy.run_path(str(ROOT / "tools" / "gen_bestiary_sorting_ids.py"))
    finally:
        sys.argv = argv
    set_pos = g["set_defaults_positive"]
    set_neg = g["set_defaults_negative"]
    stars_fn = g["stars"]
    BOSS_SET = {517, 422, 507, 493, 13, 664}  # ShouldBeCountedAsBossForBestiary

    def sample_stats(net):
        return set_neg(net) if net < 0 else set_pos(net)

    def kind_for(net):
        if net == -1:
            return "Slime", "Slimeling"
        if net == -10:
            return "Slime", "Jungle"
        name = consts[net]
        assert name in kinds, f"net {net}: NpcKind::{name} is not in the enum"
        return name, None

    def new_row(net):
        st = sample_stats(net)
        kind, variant = kind_for(net)
        quick = bool(st["boss"]) or net in BOSS_SET
        cname = consts[net]
        credit = credits.get(net, cname)
        name = names.get(cname, cname)
        return {
            "net_id": net,
            "credit_id": credit,
            "kind": kind,
            "variant": variant,
            "quick_unlock": quick,
            "name": name,
        }

    rows = []
    for net in sorting:
        # F1 — the C# credit map is authoritative for every row. Existing
        # rows are kept for their port-side kind/variant mapping, but the
        # credit id is always recomputed: the old generator inherited a row's
        # stale string verbatim, so the 26 `ModifyNPCIds` remaps (and the
        # Scarecrow 306-314 -> 305 fold) never reached the table.
        row = dict(current.get(net) or new_row(net))
        row["credit_id"] = credits.get(net, consts[net])
        assert row["credit_id"] == credits.get(row["net_id"], consts[row["net_id"]])
        rows.append(row)

    star_rows = []
    for row in rows:
        st = sample_stats(row["net_id"])
        star_rows.append((row["net_id"], stars_fn(row["net_id"], st)))

    # --- emit bestiary_roster.rs ------------------------------------------------
    out = []
    w = out.append
    w("//! GENERATED by tools/gen_bestiary_roster.py — do not hand-edit.")
    w("//!")
    w("//! The vanilla `BestiaryDatabase.Entries` set (Terraria 1.4.6.2):")
    w("//! `AddEmptyEntries_CrittersAndEnemies_Automated`")
    w("//! (`BestiaryDatabaseNPCsPopulator.cs:765-782`) plus `AddTownNPCs_Manual`")
    w("//! (`:716-758`), i.e. every non-`Hide` NPC (`NPCID.Sets.NPCBestiaryDrawOffset`)")
    w("//! = the 546 net ids `ContentSamples.NpcBestiarySortingId` numbers from 1.")
    w("//! C# `Entries` is the automated rows (`ContentSamples.NpcsByNetId` order) then")
    w("//! the manual town rows; this table is sorted by net id for lookup.")
    w("//! The grid's default `ByBestiarySortingId` order is `bestiary_sorting_ids.rs`.")
    w("")
    w("use crate::bestiary::BestiaryEntryDef;")
    w("use crate::npc::{NpcKind, SlimeVariant};")
    w("")
    w("/// One `BestiaryEntryDef` per vanilla bestiary entry (the 546 `database.Entries`")
    w("/// rows), in net-id ascending lookup order.")
    w("pub const ENTRIES: &[BestiaryEntryDef] = &[")
    for row in rows:
        var = "None" if row["variant"] is None else f"Some(SlimeVariant::{row['variant']})"
        w(
            f'    BestiaryEntryDef {{ credit_id: "{row["credit_id"]}", net_id: {row["net_id"]}, '
            f'kind: NpcKind::{row["kind"]}, variant: {var}, '
            f'quick_unlock: {"true" if row["quick_unlock"] else "false"}, '
            f'name: "{row["name"]}" }},'
        )
    w("];")
    w("")
    w("/// `ContentSamples.NpcBestiaryRarityStars[netId]` over the same 546 rows")
    w("/// (`FillNpcRarities`: the override table then the formula), in roster order.")
    w("#[allow(dead_code)] // the W4-c37 census test is the only reader")
    w("pub const VANILLA_STARS: &[(i32, i32)] = &[")
    for net, stars in star_rows:
        w(f"    ({net}, {stars}),")
    w("];")
    w("")
    w("/// `ContentSamples.NpcBestiaryCreditIdsByNpcNetIds[netId]` over the same")
    w("/// 546 rows (`ModifyNPCIds` remaps applied), in roster order. The W4-c37")
    w("/// census test pins every `ENTRIES[i].credit_id` to this table.")
    w("#[allow(dead_code)] // the W4-c37 census test is the only reader")
    w("pub const VANILLA_CREDITS: &[(i32, &str)] = &[")
    for row in rows:
        w(f'    ({row["net_id"]}, "{row["credit_id"]}"),')
    w("];")
    w("")
    rendered = "\n".join(out) + "\n"

    # --- rewrite bestiary.rs: ENTRIES -> pub use -------------------------------
    src = BESTIARY.read_text(encoding="utf-8")
    if "pub use crate::bestiary_roster::ENTRIES;" in src:
        new_src = src
    else:
        m = re.search(r"/// The `BestiaryDatabase\.Entries` order[^\n]*\n(?:[^\n]*\n)*?pub const ENTRIES.*?\n\];", src, re.S)
        if not m:
            m = re.search(r"pub const ENTRIES.*?\n\];", src, re.S)
        assert m, "could not locate the ENTRIES block in bestiary.rs"
        replacement = (
            "/// The `BestiaryDatabase.Entries` catalog — the vanilla 546 rows\n"
            "/// (`AddEmptyEntries_CrittersAndEnemies_Automated` + `AddTownNPCs_Manual`,\n"
            "/// `NPCID.Sets.NPCBestiaryDrawOffset.Hide` removed). GENERATED by\n"
            "/// `tools/gen_bestiary_roster.py`; the grid's C# display order is\n"
            "/// [`crate::bestiary_sorting_ids::SORTING_IDS`].\n"
            "pub use crate::bestiary_roster::ENTRIES;"
        )
        new_src = src[: m.start()] + replacement + src[m.end() :]
    # --- rewrite the census test ------------------------------------------------
    fname = "fn w4_c37_the_star_census() {"
    fi = new_src.index(fname)
    b = new_src.index("{", fi)
    _, e, after = brace_block(new_src, b)
    census = """fn w4_c37_the_star_census() {
        // The C# star table (`ContentSamples.NpcBestiaryRarityStars`,
        // `FillNpcRarities`) over the vanilla 546 rows, in the same net-id
        // roster order. The generated rows also pin the `database.Entries`
        // set itself: every sorting id has exactly one entry and vice versa.
        let sorting = crate::bestiary_sorting_ids::SORTING_IDS;
        let stars = crate::bestiary_roster::VANILLA_STARS;
        let credits = crate::bestiary_roster::VANILLA_CREDITS;
        assert_eq!(ENTRIES.len(), 546, "the vanilla database.Entries size");
        assert_eq!(sorting.len(), ENTRIES.len());
        assert_eq!(stars.len(), ENTRIES.len());
        assert_eq!(credits.len(), ENTRIES.len());
        for (i, e) in ENTRIES.iter().enumerate() {
            let (net, sid) = sorting[i];
            assert_eq!(e.net_id, net, "C# roster order");
            assert_eq!(crate::bestiary_filter::sorting_id(e.net_id), sid);
            // F1 — `ContentSamples.NpcBestiaryCreditIdsByNpcNetIds[net]`
            // (`ContentSamples.cs:846-873` + `ModifyNPCIds` `:963-1081`).
            // The old generator kept the prior row's credit verbatim, so 26
            // nets (incl. Scarecrow 306-314 -> 305) diverged.
            let (cnet, credit) = credits[i];
            assert_eq!(cnet, net, "credit table order");
            assert_eq!(e.credit_id, credit, "{} credit id", e.net_id);
            let (snet, star) = stars[i];
            assert_eq!(snet, net, "star table order");
            assert_eq!(
                crate::bestiary_data::rarity_stars(e),
                star,
                "{} stars",
                e.credit_id
            );
        }
    }"""
    new_src = new_src[:fi] + census + new_src[after:]

    if "--check" in sys.argv:
        drift = []
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != rendered:
            drift.append(str(OUT))
        if new_src != src:
            drift.append(str(BESTIARY))
        if drift:
            sys.exit("drifted — regenerate with tools/gen_bestiary_roster.py: " + ", ".join(drift))
        print("bestiary roster is up to date")
        return

    OUT.write_text(rendered, encoding="utf-8", newline="\n")
    BESTIARY.write_text(new_src, encoding="utf-8", newline="\n")
    print(f"wrote {OUT.relative_to(ROOT)}: {len(rows)} entries")
    print(f"removed {len(extra)} Hide=true rows: {extra}")
    print(f"added {len(missing)} rows: {missing}")


if __name__ == "__main__":
    main()
