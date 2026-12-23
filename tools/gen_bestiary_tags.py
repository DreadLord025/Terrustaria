#!/usr/bin/env python3
"""Generate crates/tr-app/src/bestiary_tags.rs from the decompiled
BestiaryDatabaseNPCsPopulator (Terraria 1.4.6.2) — W4-e23 data half.

Source of truth: decompiled/Terraria/GameContent/Bestiary/BestiaryDatabaseNPCsPopulator.cs
  * CommonTags.SpawnConditions nested classes (Invasions/Events/Biomes/Times/Visuals)
    — the (language key, filter icon frame) pairs of FilterProviderInfoElement.
  * CommonTags.GetCommonInfoElementsForFilters (:239-301) — the filter order.
  * AddNPCBiomeRelationships_Automated (:802-1659) +
    AddNPCBiomeRelationships_Manual (:1661-1940) — the per-entry tag walk,
    AddRange in order + the eleven Info.Remove rows.
  * ModifyEntriesThatNeedIt (:513-662) — the preference-wrapped tags
    (BestiaryPortraitBackgroundProviderPreferenceInfoElement) + search aliases.
Also: decompiled/Terraria/ID/NPCID.cs
  * Sets.TownNPCBestiaryPriority / NormalGoldCritterBestiaryPriority /
    BossBestiaryPriority (:4409-4436) — the sorting-id priority lists.
Also: decompiled/Terraria/GameContent/Bestiary/BestiaryEntry.cs
  * Enemy/TownNPC/Critter factory FlavorText gates (:46-51/:69-76/:92-101).

Run from the repo root:  python tools/gen_bestiary_tags.py [--check]
The output is a cited static table; never hand-edit it.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "decompiled" / "Terraria" / "GameContent" / "Bestiary" / "BestiaryDatabaseNPCsPopulator.cs"
NPCID = ROOT / "decompiled" / "Terraria" / "ID" / "NPCID.cs"
OUT = ROOT / "crates" / "tr-app" / "src" / "bestiary_tags.rs"

text = SRC.read_text(encoding="utf-8")
lines = text.split("\n")


def lineno(pos):
    return text.count("\n", 0, pos) + 1


def matching_brace(s, open_pos):
    """The index of the `}` matching the `{` at `open_pos`."""
    depth = 0
    for i in range(open_pos, len(s)):
        if s[i] == "{":
            depth += 1
        elif s[i] == "}":
            depth -= 1
            if depth == 0:
                return i
    raise AssertionError("unbalanced braces")


# 1.4.6.2 declares the tag fields inside five nested static classes without a
# class prefix:
#   public static SpawnConditionBestiaryInfoElement Goblins =
#       new SpawnConditionBestiaryInfoElement("Bestiary_Invasions.Goblins", 49, ...);
# Slice each nested class body and key the catalog by "Family.Name".
_spawn_start = text.index("public static class SpawnConditions")
_spawn_open = text.index("{", _spawn_start)
_spawn_region = _spawn_open + 1
_spawn_close = matching_brace(text, _spawn_open)
spawn_bodies = []  # (family, abs_body_start, abs_body_end)
for cm in re.finditer(
    r"public static class (\w+)\s*\{", text[_spawn_region:_spawn_close]
):
    open_abs = _spawn_region + cm.end() - 1
    spawn_bodies.append((cm.group(1), open_abs + 1, matching_brace(text, open_abs)))
assert [fam for fam, _, _ in spawn_bodies] == [
    "Invasions",
    "Events",
    "Biomes",
    "Times",
    "Visuals",
], f"spawn condition classes changed: {[b[0] for b in spawn_bodies]}"

# --- the tag catalog: Family.Name -> (key, frame) ---------------------------
# Visuals rows are SpawnConditionDecorativeOverlayInfoElement ctors with NO
# language key / filter frame (SpawnConditionDecorativeOverlayInfoElement.cs:16)
# — they carry key "" / frame 0 and never join the filter list.
tags = {}  # "Biomes.Surface" -> (key, frame, ctor_line)
for fam, a, b in spawn_bodies:
    if fam == "Visuals":
        continue
    body = text[a:b]
    for m in re.finditer(
        r'public static SpawnCondition\w+ (\w+) = new SpawnCondition\w+\("([^"]+)", (\d+)',
        body,
    ):
        name, key, frame = m.groups()
        tags[f"{fam}.{name}"] = (key, int(frame), lineno(a + m.start()))
for fam, a, b in spawn_bodies:
    if fam != "Visuals":
        continue
    body = text[a:b]
    for m in re.finditer(
        r"public static SpawnConditionDecorativeOverlayInfoElement (\w+) = new SpawnConditionDecorativeOverlayInfoElement\(",
        body,
    ):
        tags[f"Visuals.{m.group(1)}"] = ("", 0, lineno(a + m.start()))
assert len(tags) >= 68, f"tag catalog too small: {len(tags)}"

# --- the portrait background providers (W4-e23 remainder) --------------------
# `SpawnConditionBestiaryInfoElement`'s optional backgroundImagePath /
# backgroundColor ctor args (SpawnConditionBestiaryInfoElement.cs:15-20):
# the biome backdrop the info-page portrait draws
# (UIBestiaryNPCEntryPortrait.cs:30-41). Overlay elements
# (SpawnConditionBestiaryOverlayInfoElement /
# SpawnConditionDecorativeOverlayInfoElement) carry an OVERLAY path + optional
# color instead (SpawnConditionBestiaryOverlayInfoElement.cs:17-22,
# SpawnConditionDecorativeOverlayInfoElement.cs:16-20) — they are not
# background providers, so their bg stays None and the overlay columns carry
# the draw (UIBestiaryNPCEntryPortrait.cs:42-55, W4-e23 final phase).
tag_bg = {}  # "Biomes.Surface" -> (path_or_None, color_or_None)
tag_overlay = {}  # full -> (path_or_None, color_or_None)
for fam, a, b in spawn_bodies:
    if fam == "Visuals":
        continue
    body = text[a:b]
    for m in re.finditer(
        r'public static (SpawnCondition\w+) (\w+) = new \1\("([^"]+)", (\d+)'
        r'(?:, "([^"]+)")?'
        r"(?:, (?:new Color\((\d+), (\d+), (\d+)\)|Color\.(\w+)))?",
        body,
    ):
        cls, name, key, frame, path, cr, cg, cb, cname = m.groups()
        full = f"{fam}.{name}"
        color = None
        if cr is not None:
            color = f"[{cr}, {cg}, {cb}, 255]"
        elif cname == "White":
            color = "[255, 255, 255, 255]"
        elif cname is not None:
            raise AssertionError(f"unhandled named color {cname} at {full}")
        # Strip the "Images/" prefix — the atlas sheet names are bare ("MapBG1").
        sheet = path[len("Images/"):] if path else None
        if cls == "SpawnConditionBestiaryInfoElement":
            tag_bg[full] = (sheet, color)
        else:
            tag_bg[full] = (None, None)  # overlay elements: no background image
            tag_overlay[full] = (sheet, color)
# The Visuals decorative overlays (no key/frame ctor args).
for fam, a, b in spawn_bodies:
    if fam != "Visuals":
        continue
    body = text[a:b]
    for m in re.finditer(
        r"public static SpawnConditionDecorativeOverlayInfoElement (\w+) = new SpawnConditionDecorativeOverlayInfoElement\("
        r'"([^"]+)"(?:, (?:new Color\((\d+), (\d+), (\d+)\)|Color\.(\w+)))?\)',
        body,
    ):
        name, path, cr, cg, cb, cname = m.groups()
        color = None
        if cr is not None:
            color = f"[{cr}, {cg}, {cb}, 255]"
        elif cname == "White":
            color = "[255, 255, 255, 255]"
        elif cname is not None:
            raise AssertionError(f"unhandled named color {cname} at Visuals.{name}")
        tag_overlay[f"Visuals.{name}"] = (path[len("Images/"):], color)
assert len(tag_overlay) == 11, f"overlay catalog: {len(tag_overlay)} != 11"

# --- the ctor display flags ---------------------------------------------------
# DisplayTextPriority (FilterProviderInfoElement.cs:20) feeds the biome-flavor
# fallback's >= scan; HideInPortraitInfo (:22) suppresses the Misc info row
# (Blizzard only, BestiaryDatabaseNPCsPopulator.cs:84). DisplayPriority (the OVERLAY classes' own property,
# SpawnConditionBestiaryOverlayInfoElement.cs:13 /
# SpawnConditionDecorativeOverlayInfoElement.cs:14) orders the portrait
# overlays (NPCPortraitInfoElement.cs:82-83's OrderBy, GetSortingValueForElement :99-106). All Visuals rows set 1.
tag_text_prio = {}
tag_hide_info = set()
tag_overlay_prio = {}
tag_order_prio = {}
for fam, a, b in spawn_bodies:
    class_body = text[a:b]
    for m in re.finditer(
        r"public static SpawnCondition\w+ (\w+) = new SpawnCondition\w+\([^\n]*\)\s*\{(.*?)\};",
        class_body, re.S,
    ):
        name, body = m.groups()
        full = f"{fam}.{name}"
        pm = re.search(r"DisplayTextPriority = (-?\d+)", body)
        if pm:
            tag_text_prio[full] = int(pm.group(1))
        if "HideInPortraitInfo = true" in body:
            tag_hide_info.add(full)
        pm = re.search(r"DisplayPriority = (-?[\d.]+)f", body)
        if pm:
            tag_overlay_prio[full] = float(pm.group(1))
        pm = re.search(r"OrderPriority = (-?[\d.]+)f", body)
        if pm:
            tag_order_prio[full] = float(pm.group(1))

# --- the filter order (GetCommonInfoElementsForFilters) ---------------------
m = re.search(r"GetCommonInfoElementsForFilters\(\)\s*\{.*?return new List<IBestiaryInfoElement>\s*\{(.*?)\};", text, re.S)
assert m, "filter list not found"
filter_order = re.findall(r"SpawnConditions\.(\w+)\.(\w+)", m.group(1))
filter_order = [f"{a}.{b}" for a, b in filter_order]
assert len(filter_order) == 57, f"filter count {len(filter_order)} != 57"
filter_list_line = lineno(m.start())

# --- the per-entry tag walk --------------------------------------------------
# The relationship passes span :802-1940 (Automated + Manual; the decorations
# pass :1942-1985 is replayed separately below); ModifyEntriesThatNeedIt
# :513-662 adds preference-wrapped tags. Both are AddRange/AddTags of
# CommonTags rows plus eleven Info.Remove rows. We replay them in SOURCE ORDER
# per entry; the method line spans are found by name, not hard-coded.
events = []  # (phase, line, net_id, op, tag, preferred)
pat_add = re.compile(
    r"(?:this\.)?FindEntryByNPCID\((-?\d+)\)\.Info\.AddRange\(new IBestiaryInfoElement\[\d+\]\s*\{(.*?)\}\)",
    re.S,
)
pat_addtags = re.compile(
    r"(?:this\.)?FindEntryByNPCID\((-?\d+)\)\.AddTags\(new BestiaryPortraitBackgroundProviderPreferenceInfoElement\(CommonTags\.SpawnConditions\.(\w+)\.(\w+)\)\)",
)
pat_addtags_evil = re.compile(
    r"(?:this\.)?FindEntryByNPCID\((-?\d+)\)\.AddTags\(new BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement\(CommonTags\.SpawnConditions\.(\w+)\.(\w+), CommonTags\.SpawnConditions\.(\w+)\.(\w+)\)\)",
)
pat_remove = re.compile(
    r"(?:this\.)?FindEntryByNPCID\((-?\d+)\)\.Info\.Remove\(CommonTags\.SpawnConditions\.(\w+)\.(\w+)\)",
)


def in_ranges(ln, ranges):
    return any(a <= ln <= b for a, b in ranges)


def method_span(name):
    """The (first line, last line) of `private void <name>()` by brace match."""
    m = re.search(rf"private void {name}\(\)\s*\{{", text)
    assert m, f"method not found: {name}"
    close = matching_brace(text, m.end() - 1)
    return lineno(m.start()), lineno(close)


REL_RANGES = [
    method_span("AddNPCBiomeRelationships_Automated"),
    method_span("AddNPCBiomeRelationships_Manual"),
]
MOD_RANGES = [method_span("ModifyEntriesThatNeedIt")]
for m in pat_add.finditer(text):
    ln = lineno(m.start())
    if not in_ranges(ln, REL_RANGES):
        continue
    net = int(m.group(1))
    for a, b in re.findall(r"CommonTags\.SpawnConditions\.(\w+)\.(\w+)", m.group(2)):
        events.append((0, ln, net, "add", f"{a}.{b}", False))
for m in pat_addtags.finditer(text):
    ln = lineno(m.start())
    if not in_ranges(ln, MOD_RANGES):
        continue
    events.append((1, ln, int(m.group(1)), "add", f"{m.group(2)}.{m.group(3)}", True))
# The two world-evil preference wraps (533/529, :546/:548) are a DIFFERENT
# class (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement`)
# — not a spawn-condition tag and not the plain wrap; they are materialized in
# the generated WORLD_EVIL_PREFERENCE table instead of being dropped.
world_evil_wraps = []  # (net, corrupt_tag, crimson_tag, line)
for m in pat_addtags_evil.finditer(text):
    ln = lineno(m.start())
    if not in_ranges(ln, MOD_RANGES):
        continue
    world_evil_wraps.append(
        (int(m.group(1)), f"{m.group(2)}.{m.group(3)}", f"{m.group(4)}.{m.group(5)}", ln)
    )
assert len(world_evil_wraps) == 2, f"world-evil wraps: {world_evil_wraps}"
world_evil_nets = {w_[0] for w_ in world_evil_wraps}
for m in pat_remove.finditer(text):
    ln = lineno(m.start())
    if not in_ranges(ln, REL_RANGES + MOD_RANGES):
        continue
    phase = 1 if in_ranges(ln, MOD_RANGES) else 0
    events.append((phase, ln, int(m.group(1)), "remove", f"{m.group(2)}.{m.group(3)}", False))
# Populate (:456-467) runs the relationship passes BEFORE ModifyEntriesThatNeedIt,
# so the replay order is (phase, source line) — not raw line order.
events.sort(key=lambda e: (e[0], e[1]))

# --- search aliases (ModifyEntriesThatNeedIt :643-661) -----------------------
aliases = []  # (net_id, alias, line)
for m in re.finditer(
    r"(?:this\.)?FindEntryByNPCID\((-?\d+)\)\.AddTags\(new SearchAliasInfoElement\(\"([^\"]+)\"\)\)", text
):
    aliases.append((int(m.group(1)), m.group(2), lineno(m.start())))

# --- the priority lists (NPCID.cs) -------------------------------------------
npcid = NPCID.read_text(encoding="utf-8")


def prio_list(name):
    m = re.search(r"public static List<int> " + name + r" = new List<int>\s*\{(.*?)\};", npcid, re.S)
    assert m, name
    ids = [int(x) for x in re.findall(r"-?\d+", m.group(1))]
    return ids, npcid.count("\n", 0, m.start()) + 1


town, town_ln = prio_list("TownNPCBestiaryPriority")
gold, gold_ln = prio_list("NormalGoldCritterBestiaryPriority")
boss, boss_ln = prio_list("BossBestiaryPriority")

# --- replay per entry ---------------------------------------------------------
# NOTE: the preference wraps (ModifyEntriesThatNeedIt's AddTags of
# BestiaryPortraitBackgroundProviderPreferenceInfoElement) add a DIFFERENT
# object to Info — not the tag singleton. Filters.ByInfoElement's
# `Info.Contains(element)` (Filters.cs:161-164) and GetLowestBiomeGroupIndex's
# `info.IndexOf` (ContentSamples.cs:780) are reference checks, so a wrapped
# tag does NOT count for filter membership / the sorting-id biome index; it
# only feeds the flavor-text preference walk. The `preferred` flag keeps the
# row for that future consumer; membership helpers skip it. `Info.Remove(tag)`
# likewise never removes a wrap.
per_entry = {}  # net -> list[(tag, preferred)]


def apply_events(evs):
    for ln, net, op, tag, pref in ((e[1], e[2], e[3], e[4], e[5]) for e in evs):
        lst = per_entry.setdefault(net, [])
        if op == "add":
            lst.append((tag, pref))
        else:
            # List.Remove removes the FIRST occurrence only (C# semantics),
            # and only a plain (non-wrapped) row can match the tag reference.
            for i, (t, p) in enumerate(lst):
                if t == tag and not p:
                    del lst[i]
                    break


# Populate order (:456-467): relationships (:461-462, phase 0) -> decorations
# (:463) -> ModifyEntriesThatNeedIt (:464, phase 1). The decorations pass
# reads the post-relationship Info, so it runs BETWEEN the two phases.
apply_events([e for e in events if e[0] == 0])

# --- the decorations pass (AddNPCBiomeRelationships_AddDecorations_Automated,
# :1942-1985) -------------------------------------------------------------------
# Populate (:456-467) runs it AFTER the relationships (:461-462) and BEFORE
# ModifyEntriesThatNeedIt (:464). It iterates ContentSamples.NpcsByNetId —
# EVERY sampled net id (-65..696), not only the tagged entries — and the
# membership tests are reference checks on the plain rows (the preference
# wraps land later anyway). The Rain arm CONTINUES (no other visual that
# entry); every other arm is an independent if.
DECORATION_RULES = [
    # (trigger tag, [visual tags], continues)
    ("Events.Rain", None, True),  # Snow ? Visuals.Blizzard : Visuals.Rain
    ("Events.Eclipse", ["Visuals.EclipseSun"], False),
    ("Times.NightTime", ["Visuals.Moon"], False),
    ("Times.DayTime", ["Visuals.Sun"], False),
    ("Invasions.PumpkinMoon", ["Visuals.PumpkinMoon"], False),
    ("Invasions.FrostMoon", ["Visuals.FrostMoon"], False),
    ("Biomes.Meteor", ["Visuals.Moon", "Visuals.Meteor"], False),
]
for net in range(-65, 697):
    plain = {t for t, p in per_entry.get(net, []) if not p}
    for trigger, visuals, cont in DECORATION_RULES:
        if trigger not in plain:
            continue
        lst = per_entry.setdefault(net, [])
        if visuals is None:  # the Rain arm (:1947-1958)
            lst.append(
                ("Visuals.Blizzard" if "Biomes.Snow" in plain else "Visuals.Rain", False)
            )
        else:
            for v in visuals:
                lst.append((v, False))
        if cont:
            break

apply_events([e for e in events if e[0] == 1])

# --- the biome-flavor fallback (TryGivingEntryFlavorTextIfItIsMissing,
# :685-714, run by ModifyEntriesThatNeedIt's ApplyPass at :549 AFTER the
# preference wraps :515-548 and BEFORE the Moon Lord provider :550) -------------
# Entries whose factory added no FlavorTextBestiaryInfoElement (the
# `Language.Exists("Bestiary_FlavorText.npc_<ConstName>")` gate,
# BestiaryEntry.cs:46-52/:71-77/:96-102) get a `Bestiary_BiomeText.biome_<Tail>`
# row from their spawn-condition tags: the FIRST preference-wrapped
# SpawnConditionBestiaryInfoElement wins outright (:695-698 — the world-evil
# wrap is NOT that class, so 533/529 fall through to the scan); else the
# plain tag with the HIGHEST DisplayTextPriority, ties to the LATER row
# (`>=`, :700-704). The scan sees ONLY SpawnConditionBestiaryInfoElement
# rows — the overlay elements (Events.Rain/Blizzard/Sandstorm) are the
# OTHER class and never feed the flavor. The per-NPC key's existence is a
# Language read (the en-US JSON `Bestiary_FlavorText` section — the runtime
# `lang::exists` reads the same table); the biome key itself is recorded
# unconditionally (the C# adds the element without an Exists check, :712).
NPC_CONST = {}
for m in re.finditer(r"public const short (\w+) = (-?\d+);", npcid):
    NPC_CONST[int(m.group(2))] = m.group(1)
LANG = ROOT / "decompiled" / "Terraria.Localization.Content.en-US.Game.json"
lang_text = LANG.read_text(encoding="utf-8-sig")
i = lang_text.index('"Bestiary_FlavorText"')
# The flavor block is the LAST Bestiary_* section — the next top-level
# section key closes it (the CreativePowers block follows).
m = re.search(r'^\t"(\w+)": \{', lang_text[i:], re.M)
flavor_section = lang_text[i:i + m.start()] if m else lang_text[i:]
flavor_fallback = {}  # net -> biome language key
for net in sorted(per_entry):
    const = NPC_CONST.get(net)
    if const is None or f'"npc_{const}"' in flavor_section:
        continue  # the factory row exists (or the id has no name row at all)
    chosen = None
    best = None
    for t, p in per_entry[net]:
        if t not in tags or not tags[t][0]:
            continue  # the Visuals rows carry no key — not spawn conditions
        if p:
            # Only the plain preference wrap class matches :695; the two
            # world-evil rows (533/529) are the OTHER class — skipped there.
            if net in world_evil_nets:
                continue
            chosen = t
            break
        if t in tag_overlay:
            continue  # SpawnConditionBestiaryOverlayInfoElement — not :700's class
        prio = tag_text_prio.get(t, 0)
        if best is None or prio >= best:
            chosen = t
            best = prio
    if chosen is not None:
        key = tags[chosen][0]
        tail = key[key.index(".") + 1:]
        flavor_fallback[net] = f"Bestiary_BiomeText.biome_{tail}"

# tag id assignment: filter order first (the C# GetLowestBiomeGroupIndex reads
# the common-filter list), then any remaining catalog tags in ctor order.
tag_names = list(filter_order)
for t in sorted(tags, key=lambda t: tags[t][2]):
    if t not in tag_names:
        tag_names.append(t)
tag_id = {t: i for i, t in enumerate(tag_names)}

# --- emit ---------------------------------------------------------------------
out = []
w = out.append
w("//! GENERATED by tools/gen_bestiary_tags.py — do not hand-edit.")
w("//!")
w("//! The bestiary spawn-condition tag data (W4-e23, the filters/sort data")
w("//! half): `CommonTags.SpawnConditions`' (language key, filter icon frame)")
w("//! catalog, the `GetCommonInfoElementsForFilters` filter order, the")
w("//! per-entry tag walk (`AddNPCBiomeRelationships_Automated`/`_Manual` +")
w("//! `ModifyEntriesThatNeedIt`'s preference wraps and `Info.Remove` rows")
w("//! replayed in source order), the search aliases and the three")
w("//! `NPCID.Sets.*BestiaryPriority` lists the sorting-id order reads")
w("//! (`ContentSamples.BestiaryHelper.GetSortedBestiaryEntriesList`,")
w("//! `ContentSamples.cs:751-759`).")
w("//!")
w("//! Source: BestiaryDatabaseNPCsPopulator.cs + NPCID.cs (Terraria 1.4.6.2).")
w("")
w("/// One `SpawnCondition*` tag (`FilterProviderInfoElement.cs:24-29`): the")
w("/// language key + the `Icon_Tags_Shadow` frame index (`frame % 16`,")
w("/// `frame / 16` on the 16x5 sheet), plus the portrait background")
w("/// provider's image sheet + tint (`SpawnConditionBestiaryInfoElement.cs:15-20`")
w("/// — the optional `backgroundImagePath`/`backgroundColor` ctor args) or")
w("/// the overlay provider's image + tint")
w("/// (`SpawnConditionBestiaryOverlayInfoElement.cs:17-22` /")
w("/// `SpawnConditionDecorativeOverlayInfoElement.cs:16-20`). The Visuals")
w("/// rows carry no key/frame (\"\"/0 — decorative only). W4-e23 remainder 3")
w("/// + the final-phase overlays.")
w("#[derive(Clone, Copy, Debug, PartialEq)]")
w("pub struct TagDef {")
w("    pub key: &'static str,")
w("    pub frame: u32,")
w("    /// `GetBackgroundImage`'s sheet name (the `Images/` prefix stripped),")
w("    /// `None` when the tag draws no backdrop.")
w("    pub bg: Option<&'static str>,")
w("    /// `GetBackgroundColor`'s tint, `None` = `Color.White`.")
w("    pub bg_color: Option<[u8; 4]>,")
w("    /// `GetBackgroundOverlayImage`'s sheet name, `None` = no overlay.")
w("    pub overlay: Option<&'static str>,")
w("    /// `GetBackgroundOverlayColor`, `None` = the portrait's")
w("    /// `Color.Lerp(White, portraitColor, 0.5)` fallback")
w("    /// (`UIBestiaryNPCEntryPortrait.cs:53`).")
w("    pub overlay_color: Option<[u8; 4]>,")
w("    /// `DisplayTextPriority` (`FilterProviderInfoElement.cs:20`) — the")
w("    /// biome-flavor fallback's `>=` scan (`:700-704`).")
w("    pub text_priority: i32,")
w("    /// `HideInPortraitInfo` (`FilterProviderInfoElement.cs:22`, `:57-60`)")
w("    /// — the Misc info row is suppressed (Blizzard only,")
w("    /// `BestiaryDatabaseNPCsPopulator.cs:84`).")
w("    pub hide_in_portrait_info: bool,")
w("    /// The overlay class's `DisplayPriority`")
w("    /// (`SpawnConditionBestiaryOverlayInfoElement.cs:13` /")
w("    /// `SpawnConditionDecorativeOverlayInfoElement.cs:14`) — the portrait")
w("    /// overlay sort key (`NPCPortraitInfoElement.cs:82-83`, `:99-106`).")
w("    pub display_priority: f32,")
w("    /// `OrderPriority` (`IBestiaryPrioritizedElement`) — the Misc info")
w("    /// rows' descending order (`UIBestiaryEntryInfoPage.cs:142`/`:165-172`).")
w("    pub order_priority: f32,")
w("}")
w("")
w(f"/// The tag catalog in id order. Ids 0..{len(filter_order)-1} are the")
w(f"/// `GetCommonInfoElementsForFilters` list (`:{filter_list_line}`), the")
w("/// order `GetLowestBiomeGroupIndex` scans (`ContentSamples.cs:761-772`);")
w("/// the remaining ids are catalog tags outside the filter list (Oasis,")
w("/// SlimeRain, Blizzard, the eight Visuals), ctor order.")
w("pub const TAGS: &[TagDef] = &[")
for t in tag_names:
    key, frame, ln = tags[t]
    bg, bg_color = tag_bg.get(t, (None, None))
    ov, ov_color = tag_overlay.get(t, (None, None))
    bg_lit = f'Some("{bg}")' if bg else "None"
    color_lit = f"Some({bg_color})" if bg_color else "None"
    ov_lit = f'Some("{ov}")' if ov else "None"
    ov_color_lit = f"Some({ov_color})" if ov_color else "None"
    tp = tag_text_prio.get(t, 0)
    hide = "true" if t in tag_hide_info else "false"
    dp = tag_overlay_prio.get(t, 0.0)
    op = tag_order_prio.get(t, 0.0)
    w(f'    TagDef {{ key: "{key}", frame: {frame}, bg: {bg_lit}, bg_color: {color_lit}, overlay: {ov_lit}, overlay_color: {ov_color_lit}, text_priority: {tp}, hide_in_portrait_info: {hide}, display_priority: {dp}, order_priority: {op} }}, // {t} (:{ln})')
w("];")
w("")
w(f"/// The filter-list length — `RegisterFilters` (`BestiaryDatabaseNPCsPopulator.cs:493-503`)")
w(f"/// carries the three named filters (ByUnlockState/ByBoss/ByRareCreature, `:495-497`)")
w(f"/// plus these {len(filter_order)} tag filters (`:498-502`).")
w(f"pub const COMMON_FILTER_COUNT: usize = {len(filter_order)};")
w("")
w("/// One entry's tag: the tag id + whether the populator wrapped it in a")
w("/// `BestiaryPortraitBackgroundProviderPreferenceInfoElement`")
w("/// (`ModifyEntriesThatNeedIt:515-548` — the preferred background wins the")
w("/// portrait pick, `UIBestiaryEntryButton.cs:104-129`). The two world-evil")
w("/// wraps (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement`,")
w("/// `:546`/`:548`) are kept in `WORLD_EVIL_PREFERENCE` instead.")
w("#[derive(Clone, Copy, Debug, PartialEq, Eq)]")
w("pub struct EntryTag {")
w("    pub tag: u32,")
w("    pub preferred: bool,")
w("}")
w("")
w("/// The per-entry tag lists, net-id ascending — the relationship passes'")
w("/// AddRange/AddTags replayed in Populate order (relationships ->")
w("/// decorations -> modify) with the eleven `Info.Remove` rows applied")
w("/// (first-occurrence removal, C# `List.Remove`). The decorations pass")
w("/// (`AddNPCBiomeRelationships_AddDecorations_Automated:1942-1985`) appends")
w("/// the Visuals overlay rows. Entries without tags carry no row.")
w("///")
w("/// NOTE: the full-vanilla replay also carries rows for the Hide=true ids C#")
w("/// never registers (`GetExclusions`, `:784-800`): their `FindEntryByNPCID`")
w("/// writes go to the shared, cleared `_trashEntry` (`BestiaryDatabase.cs:52-60`).")
w("/// `entry_tags` gates those ids out (`&[]`).")
w("pub static ENTRY_TAGS: &[(i32, &[EntryTag])] = &[")


def et(tag, pref):
    return f"EntryTag {{ tag: {tag_id[tag]}, preferred: {'true' if pref else 'false'} }}"


for net in sorted(per_entry):
    lst = per_entry[net]
    if not lst:
        continue
    row = ", ".join(et(t, p) for t, p in lst)
    w(f"    ({net}, &[{row}]),")
w("];")
w("")
w("/// `SearchAliasInfoElement` rows (`ModifyEntriesThatNeedIt:643-661`):")
w("/// the raw alias string searches match once the entry is known")
w("/// (`SearchAliasInfoElement.cs:14-21`).")
w("pub static SEARCH_ALIASES: &[(i32, &str)] = &[")
for net, alias, ln in sorted(aliases, key=lambda a: (a[0], a[2])):
    w(f'    ({net}, "{alias}"), // :{ln}')
w("];")
w("")
w("/// The world-evil preference wraps (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement`,")
w("/// `ModifyEntriesThatNeedIt:546`/`:548`): `(net id, corrupt tag id, crimson tag id)`.")
w("/// `Matches`/`GetPreferredProvider` pick the corrupt arm when `!WorldGen.crimson`,")
w("/// the crimson one otherwise (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.cs:22-37`).")
w("pub static WORLD_EVIL_PREFERENCE: &[(i32, u32, u32)] = &[")
for net, corrupt, crimson, ln in sorted(world_evil_wraps):
    w(f"    ({net}, {tag_id[corrupt]}, {tag_id[crimson]}), // :{ln}")
w("];")
w("")
w("/// `TryGivingEntryFlavorTextIfItIsMissing` (`:685-714`, run at `:549`):")
w("/// the entries whose factory found no `Bestiary_FlavorText.npc_<Const>`")
w("/// row get a `Bestiary_BiomeText.biome_<Tail>` flavor element from their")
w("/// spawn-condition tags — the first preference-wrapped tag wins (`:695-698`,")
w("/// the world-evil wrap class excepted), else the plain tag with the")
w("/// highest `DisplayTextPriority` (`>=`, ties to the later row, `:700-704`).")
w("/// The element is added WITHOUT an Exists check (`:712`) — the runtime")
w("/// `Language.GetText` shows the key itself when the row is missing.")
w("///")
w("/// NOTE: C# `ApplyPass` (`:549`) visits only the registered `_entries`, and")
w("/// every one of the 546 roster entries already carries a")
w("/// `Bestiary_FlavorText.npc_<Const>` row (`:687-690` returns early), so this")
w("/// scan is dead for visible entries. The rows below are the hidden")
w("/// (never-registered) ids only; `flavor_fallback_key` returns `None` outside")
w("/// `bestiary_roster::ENTRIES`.")
w("pub static FLAVOR_FALLBACK: &[(i32, &str)] = &[")
for net in sorted(flavor_fallback):
    w(f'    ({net}, "{flavor_fallback[net]}"),')
w("];")
w("")
w("/// The entry's biome-flavor fallback key (`FLAVOR_FALLBACK`), `None` when")
w("/// the factory's per-NPC row exists, no spawn-condition tag matched, or the")
w("/// id is not a registered bestiary entry (C# `ApplyPass` only walks `_entries`).")
w("pub fn flavor_fallback_key(net_id: i32) -> Option<&'static str> {")
w("    if crate::bestiary_roster::ENTRIES")
w("        .binary_search_by_key(&net_id, |e| e.net_id)")
w("        .is_err()")
w("    {")
w("        return None;")
w("    }")
w("    FLAVOR_FALLBACK")
w("        .binary_search_by_key(&net_id, |&(id, _)| id)")
w("        .map(|i| FLAVOR_FALLBACK[i].1)")
w("        .ok()")
w("}")
w("")
PRIORITY_CS_NAME = {
    "TOWN_NPC_BESTIARY_PRIORITY": "TownNPCBestiaryPriority",
    "NORMAL_GOLD_CRITTER_BESTIARY_PRIORITY": "NormalGoldCritterBestiaryPriority",
    "BOSS_BESTIARY_PRIORITY": "BossBestiaryPriority",
}
for name, ids, ln in [
    ("TOWN_NPC_BESTIARY_PRIORITY", town, town_ln),
    ("NORMAL_GOLD_CRITTER_BESTIARY_PRIORITY", gold, gold_ln),
    ("BOSS_BESTIARY_PRIORITY", boss, boss_ln),
]:
    w(f"/// `NPCID.Sets.{PRIORITY_CS_NAME[name]}` (`NPCID.cs:{ln}`) —")
    w("/// the sorting-id priority list; `IndexOf` gives the rank, -1 maps to")
    w("/// `int.MaxValue` for the town/critter lists (`ContentSamples.cs:788-806`)")
    w("/// but stays -1 for the boss list (`:808-811`).")
    w(f"pub const {name}: &[i32] = &[")
    for i in range(0, len(ids), 10):
        w("    " + ", ".join(str(x) for x in ids[i : i + 10]) + ",")
    w("];")
    w("")
w("/// The entry's tag list (empty when the populator adds none). Ids outside")
w("/// the registered `bestiary_roster::ENTRIES` set (the `Hide` rows C# never")
w("/// registers) return empty: `FindEntryByNPCID` gives them the shared,")
w("/// cleared `_trashEntry` (`BestiaryDatabase.cs:52-60`).")
w("pub fn entry_tags(net_id: i32) -> &'static [EntryTag] {")
w("    if crate::bestiary_roster::ENTRIES")
w("        .binary_search_by_key(&net_id, |e| e.net_id)")
w("        .is_err()")
w("    {")
w("        return &[];")
w("    }")
w("    ENTRY_TAGS")
w("        .binary_search_by_key(&net_id, |&(id, _)| id)")
w("        .map(|i| ENTRY_TAGS[i].1)")
w("        .unwrap_or(&[])")
w("}")
w("")
w("/// `GetLowestBiomeGroupIndex` (`ContentSamples.cs:761-772`): scan the")
w("/// common-filter list BACKWARD, return the first index whose tag the")
w("/// entry carries; `int.MaxValue` when none matches. Only ids below")
w("/// `COMMON_FILTER_COUNT` count (the non-filter catalog tags never match);")
w("/// preference-wrapped rows never match (the wrap is a different object,")
w("/// `info.IndexOf` is a reference check).")
w("pub fn lowest_biome_group_index(net_id: i32) -> i32 {")
w("    let tags = entry_tags(net_id);")
w("    for i in (0..COMMON_FILTER_COUNT).rev() {")
w("        if tags.iter().any(|t| t.tag == i as u32 && !t.preferred) {")
w("            return i as i32;")
w("        }")
w("    }")
w("    i32::MAX")
w("}")
w("")
w("/// `Filters.ByInfoElement.FitsFilter` (`Filters.cs:161-164`): the entry's")
w("/// Info contains the tag singleton — preference wraps do not count.")
w("pub fn has_tag(net_id: i32, tag: u32) -> bool {")
w("    entry_tags(net_id)")
w("        .iter()")
w("        .any(|t| t.tag == tag && !t.preferred)")
w("}")
w("")
w("/// The `IndexOf`-or-`int.MaxValue` rank of the town/critter priority")
w("/// lists (`ContentSamples.cs:788-806`).")
w("fn priority_or_max(list: &[i32], net_id: i32) -> i32 {")
w("    list.iter()")
w("        .position(|&x| x == net_id)")
w("        .map(|i| i as i32)")
w("        .unwrap_or(i32::MAX)")
w("}")
w("")
w("/// `GetBestiaryTownPriority` (`ContentSamples.cs:788-796`).")
w("pub fn town_priority(net_id: i32) -> i32 {")
w("    priority_or_max(TOWN_NPC_BESTIARY_PRIORITY, net_id)")
w("}")
w("")
w("/// `GetBestiaryNormalGoldCritterPriority` (`ContentSamples.cs:798-806`).")
w("pub fn gold_critter_priority(net_id: i32) -> i32 {")
w("    priority_or_max(NORMAL_GOLD_CRITTER_BESTIARY_PRIORITY, net_id)")
w("}")
w("")
w("/// `GetBestiaryBossPriority` (`ContentSamples.cs:808-811`): the raw")
w("/// `IndexOf` — non-bosses return -1 and therefore sort before the listed")
w("/// bosses (0..61) in the ascending `orderby`; do not remap to `int.MaxValue`.")
w("pub fn boss_priority(net_id: i32) -> i32 {")
w("    BOSS_BESTIARY_PRIORITY")
w("        .iter()")
w("        .position(|&x| x == net_id)")
w("        .map(|i| i as i32)")
w("        .unwrap_or(-1)")
w("}")
w("")
w("/// The entry's search aliases (empty when none).")
w("pub fn search_aliases(net_id: i32) -> impl Iterator<Item = &'static str> {")
w("    SEARCH_ALIASES")
w("        .iter()")
w("        .filter(move |&&(id, _)| id == net_id)")
w("        .map(|&(_, a)| a)")
w("}")
w("")

rendered = "\n".join(out) + "\n"
if "--check" in sys.argv:
    old = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
    if old.replace("\r\n", "\n") != rendered:
        sys.exit(f"{OUT} drifted — regenerate with tools/gen_bestiary_tags.py")
    print("bestiary_tags.rs is up to date")
else:
    OUT.write_text(rendered, encoding="utf-8", newline="\n")
    print(f"wrote {OUT}: {len(tag_names)} tags, {len(per_entry)} tagged entries, {len(aliases)} aliases")
