"""Generate `crates/tr-app/src/itemdata.rs` from the decompiled Terraria sources.

The vanilla item defaults are `Item.SetDefaults` (dispatcher `Item.cs:40853-41116`),
`ResetStats` (`Item.cs:41134-41241`, the stock defaults), the five case tables
`SetDefaults1-5`, `SetFoodDefaults` (`Item.cs:40251`) and the
`DefaultTo*`/`SetShopValues` helpers (`Item.cs:23306-40852`), the dispatcher
epilogue (`Item.cs:40903-41116`), `netDefaults` (`Item.cs:1206-1362`),
`OnCreated` (`Item.cs:41126-41132`) and
`ItemVariants` (`GameContent/Items/ItemVariants.cs:110-147`). They are extracted
mechanically here so the Rust port can never drift from the decompiled source.
`itemdata.rs` is generated: never hand-edit it, re-run this script instead
(`python tools/GenItemData/gen.py` from the repo root); a second run must produce
an empty diff. `python tools/GenItemData/gen.py --check` verifies the committed
table is current (exits 1 on drift, S1-F-17).

Supported statement forms (the parser fails loudly on anything it does not know,
naming `Item.cs:<line>`, so a source change cannot be silently dropped):

  * `this.FIELD = RHS;`                          field assignment
      RHS: int / float (`5f`, `0.9f`) / bool literal
           `Item.sellPrice(p, g, s, c)` / `Item.buyPrice(...)`   (`Item.cs:41608-41616`)
           `this.<namedPrice>` (price unit constants, `Item.cs:58-64`)
           `this.OTHER_FIELD` (copy of the row's current value)
           `ItemID.X` / `AmmoID.X` / `ProjectileID.X` / `BuffID.X` /
             `TileID.X` / `WallID.X` id constants
           arithmetic over `type`, locals and the above, with C# casts
             `(int)/(ushort)/(short)/(byte)/(sbyte)` (`(int)` = trunc toward 0)
           `(int)((double)this.F * k)`                           relative multiply
           `(cond).ToInt()`                                      1/0
           chained `(this.F = RHS)`
  * `this.FIELD += / -= / *= / /= N;`, `this.FIELD++;`, `this.FIELD--;`
  * `this.DefaultTo*(args)` / `this.SetShopValues(...)` /
      `this.SetWeaponValues(...)` / `this.MakeUsableWithChlorophyteExtractinator()`
      — helper calls, ported below from their C# bodies
  * `this.SetDefaultsN(arg);`                    nested case-table run (no reset)
  * `int NAME = EXPR;` / `NAME = EXPR;`          locals (literals, `type`, loop vars)
  * `if (COND) { ... } else if (...) { ... } else { ... }`
      COND: comparisons (`== != < > <= >=`) over `type` / `this.FIELD` / locals,
      combined with `&&` / `||`; epilogue-specific conditions are dispatched
      through SPECIAL_CONDS by exact source text
  * `switch (type) { case N: ... case M: ... break; default: ... }`
      (nested switches allowed; several labels may share one body)
  * `break;` / `return;` / `goto case N;`
  * `if (this.Variant ==|!= ItemVariants.XVariant) { assignments }`
      recorded as `VARIANT_OVERRIDES` rows instead of applied (base rows are the
      no-variant state; `!=` bodies bake into the base row plus a restore row)

Skipped statements (fields not represented in `ItemDef`) are whitelisted
explicitly with a reason — see THIS_SKIP_FIELDS / SKIP_CALLS below.

External tables read: `ID/ItemID.cs` (names, `IsFood`/`IsDrill`/`IsChainsaw`/
`Deprecated`/`TextureCopyLoad` sets), `ID/AmmoID.cs`, `ID/ProjectileID.cs`,
`ID/BuffID.cs`, `ID/TileID.cs` (`Platforms`), `ID/WallID.cs`,
`GameContent/Items/ItemVariants.cs`, `Recipe.cs` (`SetupRecipeGroups` +
`SetupRecipes`, the runtime source of `ItemID.Sets.IsAMaterial`,
Recipe.cs:15205-15239), `Projectile.cs` (`aiStyle = 7` ⇒ `Main.projHook`,
Main.cs:6612-6624).
"""

from pathlib import Path
import json
import math
import re
import struct
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent.parent
DEC = ROOT / "decompiled" / "Terraria"
OUT = ROOT / "crates" / "tr-app" / "src" / "itemdata.rs"
# en-US `ItemName.*` rows (`Lang.GetItemNameValue`, Lang.cs:220-223).
ITEMS_LOC_JSON = ROOT / "decompiled" / "Terraria.Localization.Content.en-US.Items.json"

ITEM_CS = DEC / "Item.cs"
ITEMID_CS = DEC / "ID" / "ItemID.cs"
SOUNDID_CS = DEC / "ID" / "SoundID.cs"
SOUNDID_OUT = ROOT / "crates" / "tr-app" / "src" / "soundid.rs"
AMMOID_CS = DEC / "ID" / "AmmoID.cs"
PROJECTILEID_CS = DEC / "ID" / "ProjectileID.cs"
BUFFID_CS = DEC / "ID" / "BuffID.cs"
TILEID_CS = DEC / "ID" / "TileID.cs"
WALLID_CS = DEC / "ID" / "WallID.cs"
RARITY_CS = DEC / "Enums" / "ItemRarityColor.cs"


def parse_rarity_enum():
    """`AmberMinus11 = -11,` → {name: value} (decompiled/Terraria/Enums/ItemRarityColor.cs)."""
    consts = {}
    for i, line in enumerate(read_lines(RARITY_CS)):
        m = re.match(r"\t([A-Za-z0-9_]+) = (-?\d+),", line)
        if m:
            consts[m.group(1)] = int(m.group(2))
    if not consts:
        fail(str(RARITY_CS), 1, "no ItemRarityColor values found")
    return consts


def parse_item_names():
    """`ItemName.<ItemID const>` → display name (A10-0079).

    `Lang.GetItemNameValue(type)` (`Lang.cs:220-223`) answers
    `_itemNameCache[type]`, filled by `Lang.FillNameCacheArray` (`Lang.cs:481-501`)
    from `"ItemName." + field.Name`. The en-US dump carries trailing commas (C#
    serializer), so strip those before stdlib `json.loads`. `{$ItemName.X}`
    substitutions resolve to the referenced row of the same table; rows whose
    value is empty are dropped so emit falls back to NAME_OVERRIDES/display_split.
    """
    text = ITEMS_LOC_JSON.read_text(encoding="utf-8-sig")
    data = json.loads(re.sub(r",(\s*[}\]])", r"\1", text)).get("ItemName", {})
    if not data:
        fail(str(ITEMS_LOC_JSON), 1, "no ItemName rows found")

    def resolve(value):
        return re.sub(r"\{\$ItemName\.(\w+)\}",
                      lambda m: data.get(m.group(1), m.group(0)), value).strip()

    out = {}
    for key, value in data.items():
        resolved = resolve(value)
        if resolved:
            out[key] = resolved
    return out
PROJECTILE_CS = DEC / "Projectile.cs"
RECIPE_CS = DEC / "Recipe.cs"
ITEMVARIANTS_CS = DEC / "GameContent" / "Items" / "ItemVariants.cs"
DYE_INIT_CS = DEC / "Initializers" / "DyeInitializer.cs"

ITEM_COUNT = 6196  # ItemID.cs:13936 — re-verified in main()


def fail(src, line, msg):
    raise SystemExit("GenItemData: %s:%d: %s" % (src, line, msg))


def read_lines(path):
    return path.read_text(encoding="utf-8").replace("\r\n", "\n").split("\n")


# ---------------------------------------------------------------------------
# Source tables
# ---------------------------------------------------------------------------

def parse_id_consts(path, cls):
    """`public const <int|short|ushort|byte> NAME = VALUE;` → {name: value}.

    AmmoID.cs declares plain static ints (`public static int Arrow = 40;`) — that
    form is parsed too, as is the older `AmmoID.Arrow = 40;` static-ctor form.
    """
    consts = {}
    pat = re.compile(r"public const (?:int|short|ushort|byte|sbyte) (\w+) = (-?\d+);")
    for i, line in enumerate(read_lines(path)):
        m = pat.match(line.strip())
        if m:
            consts[m.group(1)] = int(m.group(2))
    if not consts:
        # `public static int Arrow = 40;` (1.4.6.2 AmmoID.cs layout)
        pat1b = re.compile(r"public static (?:int|short|ushort|byte|sbyte) (\w+) = (-?\d+);")
        for i, line in enumerate(read_lines(path)):
            m = pat1b.match(line.strip())
            if m:
                consts[m.group(1)] = int(m.group(2))
    if not consts:
        pat2 = re.compile(r"%s\.(\w+) = (\d+);" % re.escape(cls))
        for i, line in enumerate(read_lines(path)):
            m = pat2.match(line.strip())
            if m:
                consts[m.group(1)] = int(m.group(2))
    if not consts:
        fail(str(path), 1, "no const ids found for " + cls)
    return consts


def parse_bool_set(itemid_text, expr, src):
    """`Sets.NAME = Sets.Factory.CreateBoolSet(a, b, ...);` → set of ids.

    1.4.6.2 writes the sets inside the `Sets` class, so the qualifier is a bare
    `Factory.CreateBoolSet(...)` and the field is `public static bool[] NAME =`.
    """
    name = expr.split(".")[-1]
    m = re.search(r"\b" + re.escape(name) + r"\s*=\s*(?:Sets\.)?Factory\.CreateBoolSet\(([^)]*)\);",
                  itemid_text)
    if not m:
        fail(src, 1, "cannot find bool set " + expr)
    return {int(x) for x in m.group(1).split(",") if x.strip()}


def parse_int_set_map(itemid_text, expr, src):
    """`Sets.NAME = Sets.Factory.CreateIntSet(default, k1, v1, ...);` -> {key: value} (values >= 0)."""
    name = expr.split(".")[-1]
    m = re.search(r"\b" + re.escape(name) + r"\s*=\s*(?:Sets\.)?Factory\.CreateIntSet\(\s*(-?\d+)\s*,"
                  r"([^)]*)\);", itemid_text)
    if not m:
        fail(src, 1, "cannot find int set " + expr)
    nums = [int(x) for x in m.group(2).split(",") if x.strip()]
    if len(nums) % 2:
        fail(src, 1, "odd entry count in int set " + expr)
    return {k: v for (k, v) in zip(nums[0::2], nums[1::2]) if v >= 0}


def parse_int_set_values(itemid_text, expr, src):
    """`Sets.NAME = Sets.Factory.CreateIntSet(default, k1, v1, ...);` → values ≥ 0."""
    return list(parse_int_set_map(itemid_text, expr, src).values())


# ---------------------------------------------------------------------------
# SoundID style table (ID/SoundID.cs) — the `LegacySoundStyle` fields the
# item-use wave resolves `Item.UseSound` through (S1-E-21 wave A).
# ---------------------------------------------------------------------------

def parse_soundid():
    """Parse the `SoundID` `LegacySoundStyle` field initializers into an ordered list.

    Returns (styles, by_name) where styles is a list of dicts in source order
    and by_name maps the field name to its index. Each style dict carries:
      name, sound_id, style, variations, volume, pitch_variance, sound_type
      (0 Sound / 1 Ambient / 2 Music), trackable (base asset name or None).

    The forms (all field initializers, SoundID.cs:162-1178):
      new LegacySoundStyle(id, style)               base, 1 variation
      ... .WithVolume(v) / .WithVolumePerceived(v) / .WithPitchVariance(v)
      CreateTrackable(name[, variations][, type|defaults][, max])
      Other.WithVolume(v)                           copy with a volume override
    `SoundStyleDefaults` and the int/float count fields are not styles.
    """
    lines = read_lines(SOUNDID_CS)
    start = next((i for i, l in enumerate(lines)
                  if "public static readonly LegacySoundStyle" in l), None)
    if start is None:
        fail("SoundID.cs", 1, "no LegacySoundStyle field initializers")
    # The style block ends at the helper methods that follow it; the row regex
    # below cannot match a method body, but bounding the scan keeps that explicit.
    end = next((i for i, l in enumerate(lines)
                if "public static void FillAccessMap()" in l), len(lines))

    styles = []
    by_name = {}
    trackable_count = 0
    defaults = {}  # SoundStyleDefaults name -> (volume, pitch_variance)

    def num(tok):
        tok = tok.strip().rstrip("f")
        if "/" in tok:
            a, b = tok.split("/")
            return float(a.strip().rstrip("f")) / float(b.strip().rstrip("f"))
        return float(tok)

    def f32(x):
        # C# `float` operand: round to IEEE single precision.
        return struct.unpack("<f", struct.pack("<f", x))[0]

    def apply_mods(st, rhs):
        # chained .WithVolume / .WithVolumePerceived / .WithPitchVariance
        for m in re.finditer(r"\.(WithVolume|WithVolumePerceived|WithPitchVariance)\(([^)]*)\)", rhs):
            kind, arg = m.group(1), num(m.group(2))
            if kind == "WithVolume":
                st["volume"] = arg
            elif kind == "WithVolumePerceived":
                # `LegacySoundStyle.cs:70-75`: `float num = 1.6609f;
                # float volume2 = (float)Math.Pow(volume, num);` — both float32
                # operands widen to double for the pow, then the result is cast
                # once to float32 (plain f64 `**` is 1 ULP off for 2/3 and 0.65).
                st["volume"] = f32(math.pow(f32(arg), f32(1.6609)))
            else:
                st["pitch_variance"] = arg
        return st

    # The `SoundStyleDefaults` fields sit above the style block
    # (`private static readonly SoundStyleDefaults ItemDefaults = ...`, :20).
    for i in range(start):
        dm = re.match(r"\s*(?:private|public|internal) static readonly SoundStyleDefaults "
                      r"(\w+) = new SoundStyleDefaults\(([^,]+),\s*([^,)]+)", lines[i])
        if dm:
            defaults[dm.group(1)] = (num(dm.group(2)), num(dm.group(3)))

    for i in range(start, end):
        m = re.match(r"\s*public static readonly LegacySoundStyle (\w+) = (.+);$", lines[i])
        if not m:
            continue
        name, rhs = m.group(1), m.group(2).strip()
        st = {"name": name, "sound_id": 0, "style": 0, "variations": 1,
              "volume": 1.0, "pitch_variance": 0.0, "sound_type": 0,
              "trackable": None, "max_instances": 0}
        lm = re.match(r"new LegacySoundStyle\((\d+),\s*(\d+)\)", rhs)
        if lm:
            st["sound_id"] = int(lm.group(1))
            st["style"] = int(lm.group(2))
            apply_mods(st, rhs)
        elif rhs.startswith("CreateTrackable("):
            # the matching close paren of CreateTrackable( — mods follow it
            depth = 0
            close = None
            for k in range(len("CreateTrackable"), len(rhs)):
                if rhs[k] == "(":
                    depth += 1
                elif rhs[k] == ")":
                    depth -= 1
                    if depth == 0:
                        close = k
                        break
            if close is None:
                fail("SoundID.cs", i + 1, "unbalanced CreateTrackable call")
            inner = rhs[len("CreateTrackable("):close]
            # split top-level args (the name is a quoted string)
            args = [a.strip() for a in re.split(r",(?=(?:[^\"]*\"[^\"]*\")*[^\"]*$)", inner)]
            asset = args[0].strip('"')
            variations = 1
            sound_type = 0
            seen_int = False
            for a in args[1:]:
                if re.fullmatch(r"\d+", a):
                    # the first bare int is `variations`; a later one is
                    # `maxInstances` (`CreateTrackable(string name, int
                    # variations, SoundType type = SoundType.Sound, int
                    # maxInstances = 0)`, SoundID.cs:1210-1229).
                    if not seen_int:
                        variations = int(a)
                        seen_int = True
                    else:
                        st["max_instances"] = int(a)
                elif a.startswith("SoundType."):
                    sound_type = {"SoundType.Sound": 0, "SoundType.Ambient": 1,
                                  "SoundType.Music": 2}.get(a)
                    if sound_type is None:
                        fail("SoundID.cs", i + 1, "unknown sound type " + a)
                else:
                    key = a[len("SoundID."):] if a.startswith("SoundID.") else a
                    if key not in defaults:
                        fail("SoundID.cs", i + 1, "unknown sound defaults " + a)
                    st["volume"], st["pitch_variance"] = defaults[key]
            st["sound_id"] = 42
            st["style"] = trackable_count
            st["variations"] = variations
            st["sound_type"] = sound_type
            st["trackable"] = asset
            # `CreateTrackable` adds `name` once for 1 variation, else
            # `name_0..name_{variations-1}` (SoundID.cs:1218-1228).
            trackable_count += variations
            apply_mods(st, rhs)
        else:
            cm = re.match(r"(?:SoundID\.)?(\w+)\.WithVolume", rhs)
            if not cm:
                fail("SoundID.cs", i + 1, "unhandled style form: " + rhs)
            src_name = cm.group(1)
            if src_name not in by_name:
                fail("SoundID.cs", i + 1, "copy references unknown style " + src_name)
            st = dict(styles[by_name[src_name]])
            st["name"] = name
            apply_mods(st, rhs)
        by_name[name] = len(styles)
        styles.append(st)
    if len(styles) < 400:
        fail("SoundID.cs", start + 1, "expected ~500 styles, got %d" % len(styles))
    return styles, by_name


# The parsed SoundID table, loaded once per pipeline run (set in _main_inner).
_SOUND_STYLES = None
_SOUND_BY_NAME = None


def resolve_use_sound(rhs, ctx, src, line):
    """`this.UseSound = <rhs>` → a SOUND_STYLES index, or None for `null`.

    The only RHS forms in Item.cs are `null` and `SoundID.<Name>` (verified by
    a source scan). Anything else is a hard failure so a new form cannot drift
    silently.
    """
    rhs = rhs.strip()
    if rhs == "null":
        return None
    m = re.fullmatch(r"SoundID\.(\w+)", rhs)
    if not m:
        fail(src, line, "unhandled UseSound RHS: " + rhs)
    name = m.group(1)
    if name not in _SOUND_BY_NAME:
        fail(src, line, "unknown SoundID style " + name)
    return _SOUND_BY_NAME[name]


PLAYER_COLOR_KEYS = {
    "shirtColor": "Shirt",
    "pantsColor": "Pants",
    "hairColor": "Hair",
    "skinColor": "Skin",
}


def resolve_item_color(rhs, ctx, src, line):
    """`this.color = <rhs>` -> `[r, g, b, a]`, `None` (Color.Transparent) or a
    player-colour source (`ctx.player_color`).

    The only RHS forms in Item.cs (verified by a source scan): `new Color(r, g,
    b, a)` (`:1600/1614/2028/4164/4204/4546/9438/23336/24285/33220`), `default`
    (ResetStats `:41195`) and `Main.player[Main.myPlayer].{shirt,pants,hair,
    skin}Color` (`:4008/4014/4020/34619/34843/35638`). Anything else fails loud.
    """
    rhs = rhs.strip()
    if rhs == "default":
        return None
    m = re.fullmatch(r"new\s+Color\(\s*([^)]*)\)", rhs)
    if m:
        raw = [a.strip() for a in m.group(1).split(",") if a.strip()]
        if len(raw) != 4 or not all(re.fullmatch(r"\d+", a) for a in raw):
            fail(src, line, "unsupported Color ctor args: " + rhs)
        ch = [int(a) for a in raw]
        if any(not 0 <= v <= 255 for v in ch):
            fail(src, line, "Color channel out of range: " + rhs)
        return ch
    m = re.fullmatch(r"Main\.player\[Main\.myPlayer\]\.(\w+)", rhs)
    if m and m.group(1) in PLAYER_COLOR_KEYS:
        ctx.player_color = PLAYER_COLOR_KEYS[m.group(1)]
        return None
    fail(src, line, "unhandled color RHS: " + rhs)


def price_value(kind, args, src, line):
    """Port of `Item.sellPrice`/`Item.buyPrice` (Item.cs:41608-41616).

    buyPrice(p, g, s, c) = c + s*100 + g*10000 + p*1000000; sellPrice × 5.
    Trailing arguments default to 0.
    """
    args = list(args) + [0] * (4 - len(args))
    if len(args) > 4:
        fail(src, line, "price call with more than 4 args")
    p, g, s, c = args
    base = c + s * 100 + g * 10000 + p * 1000000
    return base * 5 if kind == "sell" else base


def parse_named_prices(item_lines):
    """`private readonly int NAME = sellPrice(...);` (Item.cs:68-80) → values."""
    prices = {}
    pat = re.compile(r"private readonly int (\w+) = (?:Item\.)?(sell|buy)Price\(([\d,\s]*)\);")
    for i, line in enumerate(item_lines[:200]):
        m = pat.match(line.strip())
        if m:
            args = [int(x) for x in m.group(3).split(",") if x.strip()]
            prices[m.group(1)] = price_value(m.group(2), args, "Item.cs", i + 1)
    if not prices:
        fail("Item.cs", 1, "no named price fields found")
    return prices


# ---------------------------------------------------------------------------
# C# statement parsing (line-based, brace-matched)
#
# Statement tuples:
#   ('assign', line, field, rhs)          this.F = rhs
#   ('compound', line, field, op, rhs)    this.F op= rhs  /  ++ / --
#   ('call', line, name, args, named)     helper call
#   ('sdcall', line, method, arg)         this.SetDefaultsN(arg)
#   ('local', line, name, rhs)            int name = rhs
#   ('localassign', line, name, rhs)      name = rhs
#   ('if', line, cond, body, else_body)
#   ('switch', line, casemap, default)
#   ('break', line) | ('return', line) | ('goto', line, target)
#   ('skip', line, what, why)
# ---------------------------------------------------------------------------

ASSIGN_RE = re.compile(r"(?:this\.)?(\w+)\s*=\s*(.+)$")
COMPOUND_RE = re.compile(r"(?:this\.)?(\w+)\s*(\+=|-=|\*=|/=)\s*(.+)$")
INCDEC_RE = re.compile(r"(?:this\.)?(\w+)\s*(\+\+|--)$")
LOCAL_RE = re.compile(r"(?:int|short|ushort|byte|sbyte|float)\s+(\w+)\s*=\s*(.+)$")
LOCAL_ASSIGN_RE = re.compile(r"(\w+)\s*=\s*(.+)$")
CALL_RE = re.compile(r"(?:this\.)?(\w+)\((.*)$")


def parse_call_args(argstr):
    """Split a C# argument list into positional strings + {name: value} named args."""
    args, named, depth, cur = [], {}, 0, ""
    for ch in argstr:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch == "," and depth == 0:
            args.append(cur.strip())
            cur = ""
        else:
            cur += ch
    tail = cur.strip()
    if tail.endswith(");"):
        tail = tail[:-2]
    elif tail.endswith(")"):
        tail = tail[:-1]
    if tail:
        args.append(tail)
    positional = []
    for a in args:
        m = re.match(r"(\w+)\s*:\s*(.+)$", a)
        if m:
            named[m.group(1)] = m.group(2)
        else:
            positional.append(a)
    return positional, named


THIS_SKIP_FIELDS = {
    # field: reason (value not represented in ItemDef).
    #
    # Empty since audit 4 c5922/c5923: `Item.color` is now the `ItemDef::color`
    # column (`new Color(r, g, b, a)` / `default`, plus the generated
    # `PLAYER_COLOR` table for the live player-colour rows). Every field
    # written by the parsed ranges is a real `ItemDef` column (G3-1..G3-4,
    # G3-10). `check_assignable` below still makes the parser *fail loudly* on
    # any `this.F =` write that is neither provisioned nor listed here (G3-5).
}

SKIP_CALLS = {
    "RebuildTooltip": "tooltip rebuild — no tooltip data in ItemDef",
    # Item.cs:41109 — the 1803-1807 redirect runs generator-side
    # (`_cond_redirect` copies the final row of 1533+type-1803); the C# call
    # itself must not execute in the interpreter.
    "SetDefaults": "runtime re-default — redirect handled generator-side",
    # Item.cs:41114 — Deprecated ids become air; `_cond_deprecated` zeroes the
    # row generator-side, so the runtime call must not execute in the interpreter.
    "TurnToAir": "deprecated→air — zeroed generator-side",
}


def block_end(lines, i, src):
    """Given lines[i] opens a `{` block (possibly on an earlier line), return the
    index just past its matching `}`."""
    depth = 0
    opened = False
    j = i
    while j < len(lines):
        for ch in lines[j]:
            if ch == "{":
                depth += 1
                opened = True
            elif ch == "}":
                depth -= 1
        if opened and depth == 0:
            return j + 1
        j += 1
    fail(src, i + 1, "unbalanced braces")


def find_method_span(lines, signature, src):
    """Lines [start, end) of the method whose header matches `signature`."""
    for i, line in enumerate(lines):
        if re.match(r"\s*" + re.escape(signature), line):
            depth = 0
            started = False
            for j in range(i, len(lines)):
                depth += lines[j].count("{") - lines[j].count("}")
                if "{" in lines[j]:
                    started = True
                if started and depth == 0:
                    return i, j + 1
            fail(src, i + 1, "unbalanced braces after " + signature)
    fail(src, 1, "method not found: " + signature)


def parse_stmt_at(lines, i, src):
    """Parse one statement starting at lines[i]; returns (stmt or None, next_i).

    Pseudocode (parse one C# statement):
        skip blank / comment lines
        if the line opens a block `{` alone → parse its contents as a group
        classify by prefix:
            `break;` / `return;` / `goto case N;`  → leaf statements
            `case N:` / `default:` → error (switch parser owns labels)
            `switch (`  → match the braces, then walk case labels; consecutive
                          labels share the following body; `default:` collects
                          its own body; bodies parse recursively
            `if (` → take the condition (source text between the outer parens),
                     match the body block, then an optional `else if` chain
                     (recursive) or `else { ... }`
            `int/short/... NAME = RHS;` → local declaration
            `NAME = RHS;` (bare) → local assignment
            `this.SetDefaultsN(arg);` → nested case-table call
            `this.NAME(...)` → helper call / skip-listed call / unknown → fail
            `this.F = rhs` / compound / ++/-- → field writes (skip-listed fields
                          become ('skip', ...) with their reason)
            anything else → fail loud naming the line
    """
    while i < len(lines):
        s = lines[i].strip()
        if not s or s.startswith("//"):
            i += 1
            continue
        break
    else:
        return None, i
    line = i + 1
    src_name = src

    if s == "break;":
        return ("break", line), i + 1
    if s == "return;":
        return ("return", line), i + 1
    if s.startswith("goto case "):
        return ("goto", line, int(s[len("goto case "):].rstrip(";"))), i + 1
    if s.startswith("case ") or s == "default:":
        fail(src_name, line, "case label outside switch parser: " + s)
    if s.startswith("switch ("):
        return parse_switch(lines, i, src_name)
    if s.startswith("if (") or s.startswith("} else"):
        return parse_if(lines, i, src_name)
    if s == "{":
        end = block_end(lines, i, src_name)
        return ("group", line, parse_stmts(lines, i + 1, end - 1, src_name)), end
    if s.endswith(";"):
        body = s[:-1]
        m = LOCAL_RE.match(body)
        if m:
            return ("local", line, m.group(1), m.group(2)), i + 1
        m = re.match(r"SetDefaults([1-5])\((.+)\)$", body)
        if m:
            return ("sdcall", line, "SetDefaults" + m.group(1), m.group(2)), i + 1
        m = COMPOUND_RE.match(body)
        if m:
            field, op, rhs = m.group(1), m.group(2), m.group(3)
            if field in THIS_SKIP_FIELDS:
                return ("skip", line, "compound " + field, THIS_SKIP_FIELDS[field]), i + 1
            if field not in ITEM_FIELD_NAMES:
                return ("localcompound", line, field, op, rhs), i + 1
            check_assignable(field, src_name, line)
            return ("compound", line, field, op, rhs), i + 1
        m = INCDEC_RE.match(body)
        if m:
            field, op = m.group(1), m.group(2)
            if field in THIS_SKIP_FIELDS:
                return ("skip", line, "incdec " + field, THIS_SKIP_FIELDS[field]), i + 1
            plus = "+=" if op == "++" else "-="
            if field not in ITEM_FIELD_NAMES:
                return ("localcompound", line, field, plus, "1"), i + 1
            check_assignable(field, src_name, line)
            return ("compound", line, field, plus, "1"), i + 1
        m = ASSIGN_RE.match(body)
        if m:
            field, rhs = m.group(1), m.group(2)
            if field == "type" and not body.startswith("this."):
                # bare `type = N;` re-points the switch parameter (see exec).
                return ("localassign", line, field, rhs), i + 1
            if field in ITEM_FIELD_NAMES:
                if field in THIS_SKIP_FIELDS:
                    return ("skip", line, "assign " + field, THIS_SKIP_FIELDS[field]), i + 1
                check_assignable(field, src_name, line)
                return ("assign", line, field, rhs), i + 1
            # not an Item field: an assignment to a local declared earlier
            return ("localassign", line, field, rhs), i + 1
        m = CALL_RE.match(body)
        if m:
            name, argstr = m.group(1), m.group(2)
            if name in SKIP_CALLS:
                return ("skip", line, "call " + name, SKIP_CALLS[name]), i + 1
            if name in HELPER_TABLE:
                args, named = parse_call_args(argstr)
                return ("call", line, name, args, named), i + 1
            fail(src_name, line, "unsupported method call: " + body[:100])
        fail(src_name, line, "unsupported this-statement: " + body[:100])
    fail(src_name, line, "unsupported statement: " + s[:100])


def parse_stmts(lines, lo, hi, src):
    """Parse the statement sequence lines[lo:hi] into tuples (recursive)."""
    out = []
    i = lo
    while i < hi:
        stmt, nxt = parse_stmt_at(lines, i, src)
        if stmt is not None:
            out.append(stmt)
            if nxt <= i:
                fail(src, i + 1, "parser made no progress")
        i = max(nxt, i + 1)
    return out


def parse_switch(lines, i, src):
    """`switch (type) { ... }` → (('switch', line, casemap, default), end_index)."""
    header = lines[i].strip()
    if header not in ("switch (type)", "switch (this.type)"):
        fail(src, i + 1, "unsupported switch subject: " + header)
    end = block_end(lines, i, src)
    casemap = {}
    default = []
    labels = []
    j = i + 1
    if j < end and lines[j].strip() == "{":
        j += 1  # the switch's own opening brace — exactly one
    else:
        fail(src, i + 1, "switch body does not open with a brace")
    body_start = None
    while j < end - 1:
        s = lines[j].strip()
        line = j + 1
        if not s or s.startswith("//"):
            j += 1
            continue
        m = re.match(r"case (-?\d+):$", s)
        is_label = bool(m) or s == "default:"
        if is_label:
            if body_start is not None:
                # flush the previous label group's body
                body = parse_stmts(lines, body_start, j, src)
                for lab in labels:
                    if lab == "default":
                        default.extend(body)
                    else:
                        casemap[lab] = body
                labels = []
                body_start = None
            labels.append(int(m.group(1)) if m else "default")
            j += 1
            continue
        if body_start is None:
            # `case X:` may open an explicit scope block (`case 1994..2001:`,
            # Item.cs:21338) — consume it whole as the label group's body.
            if s == "{":
                scope_end = block_end(lines, j, src)
                body = parse_stmts(lines, j + 1, scope_end - 1, src)
                for lab in labels:
                    if lab == "default":
                        default.extend(body)
                    else:
                        casemap[lab] = body
                labels = []
                j = scope_end
                continue
            body_start = j
        # skip to the next label or the end, one statement at a time
        stmt, nxt = parse_stmt_at(lines, j, src)
        j = nxt
    if body_start is not None:
        body = parse_stmts(lines, body_start, end - 1, src)
        for lab in labels:
            if lab == "default":
                default.extend(body)
            else:
                casemap[lab] = body
        labels = []
    if labels:
        fail(src, i + 1, "switch labels with no body")
    return ("switch", i + 1, casemap, default), end


def parse_if(lines, i, src):
    """`if (COND) {...} [else if (...) ... | else {...}]` → (stmt, next_index)."""
    s = lines[i].strip()
    line = i + 1
    cond = _extract_if_cond(lines, i, src)
    j = i
    while not lines[j].strip().endswith("{"):
        j += 1
        if j - i > 3:
            fail(src, line, "cannot locate if body")
    end = block_end(lines, j, src)
    body = parse_stmts(lines, j + 1, end - 1, src)
    else_body = []
    k = end
    if k < len(lines):
        nxt = lines[k].strip()
        if nxt.startswith("else if ("):
            inner, k2 = parse_if(lines, k, src)
            else_body = [inner]
            end = k2
        elif nxt.startswith("else"):
            if not nxt.endswith("{"):
                if nxt != "else":
                    fail(src, k + 1, "unsupported else form: " + nxt[:60])
                k2 = k + 1
                while not lines[k2].strip().endswith("{"):
                    k2 += 1
            else:
                k2 = k
            end2 = block_end(lines, k2, src)
            else_body = parse_stmts(lines, k2 + 1, end2 - 1, src)
            end = end2
    return ("if", line, cond, body, else_body), end


def _extract_if_cond(lines, i, src):
    """Source text between the outer parens of `if (...)` (may span lines)."""
    joined = ""
    j = i
    while j < len(lines) and j - i <= 3:
        joined += lines[j].strip()
        if joined.endswith("{"):
            joined = joined[:-1].rstrip()
        m = re.search(r"if \((.*)\)$", joined)
        if m:
            return m.group(1)
        j += 1
    fail(src, i + 1, "cannot extract if condition: " + joined[:80])


# ---------------------------------------------------------------------------
# Expression evaluation (recursive descent over the whitelisted grammar)
# ---------------------------------------------------------------------------

TOKEN_RE = re.compile(r"""
    (?P<ws>\s+)
  | (?P<toint>\.ToInt\(\))
  | (?P<float>-?\d+\.\d+f|-?\d+f|-?\d+\.\d+)
  | (?P<int>-?\d+)
  | (?P<name>[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)
  | (?P<op><=|>=|==|!=|&&|\|\||[-+*/()<>!,?:])
""", re.VERBOSE)


def tokenize(expr, src, line):
    toks = []
    pos = 0
    while pos < len(expr):
        m = TOKEN_RE.match(expr, pos)
        if not m:
            fail(src, line, "cannot tokenize expression: " + expr[pos:pos + 40])
        pos = m.end()
        if m.lastgroup != "ws":
            toks.append((m.lastgroup, m.group()))
    return toks


class ExprParser:
    """Grammar (whitelist), C# precedence:

    expr    := or
    or      := and ('||' and)*
    and     := cmp ('&&' cmp)*
    cmp     := add (('=='|'!='|'<'|'>'|'<='|'>=') add)?      → bool
    add     := term (('+'|'-') term)*
    term    := factor (('*'|'/') factor)*                    int/int truncates (C#)
    factor  := '-' factor | atom
    atom    := int | float | true | false | name | price-call
             | '(' expr ')' ['.ToInt()'] | cast
    cast    := '(' (int|ushort|short|byte|sbyte|double) ')' factor
    """

    def __init__(self, toks, env, src, line):
        self.toks = toks
        self.i = 0
        self.env = env
        self.src = src
        self.line = line

    def peek(self, ahead=0):
        j = self.i + ahead
        return self.toks[j] if j < len(self.toks) else (None, None)

    def take(self):
        tok = self.toks[self.i]
        self.i += 1
        return tok

    def expect(self, val):
        kind, got = self.take()
        if got != val:
            fail(self.src, self.line, "expected %r, got %r" % (val, got))

    def parse(self):
        v = self.ternary()
        if self.i != len(self.toks):
            fail(self.src, self.line, "trailing tokens: %s" % (self.toks[self.i:],))
        return v

    def expr_paren(self):
        # full expression inside parentheses — no trailing-token check (the
        # caller consumes the closing `)`)
        return self.ternary()

    def ternary(self):
        # C# `cond ? a : b` (lowest precedence; SetFoodDefaults tail,
        # Item.cs:40609)
        v = self.or_expr()
        if self.peek()[1] == "?":
            self.take()
            a = self.ternary()
            self.expect(":")
            b = self.ternary()
            return a if v else b
        return v

    def or_expr(self):
        v = self.and_expr()
        while self.peek()[1] == "||":
            self.take()
            r = self.and_expr()
            v = v or r
        return v

    def and_expr(self):
        v = self.cmp_expr()
        while self.peek()[1] == "&&":
            self.take()
            r = self.cmp_expr()
            v = v and r
        return v

    def cmp_expr(self):
        v = self.add_expr()
        if self.peek()[1] in ("==", "!=", "<", ">", "<=", ">="):
            op = self.take()[1]
            r = self.add_expr()
            return {"==": v == r, "!=": v != r, "<": v < r, ">": v > r,
                    "<=": v <= r, ">=": v >= r}[op]
        return v

    def add_expr(self):
        v = self.term()
        while self.peek()[1] in ("+", "-"):
            op = self.take()[1]
            r = self.term()
            v = v + r if op == "+" else v - r
        return v

    def term(self):
        v = self.factor()
        while self.peek()[1] in ("*", "/"):
            op = self.take()[1]
            r = self.factor()
            if op == "*":
                v = v * r
            else:
                if isinstance(v, bool) or isinstance(r, bool):
                    fail(self.src, self.line, "arithmetic on bool operand")
                if isinstance(v, int) and isinstance(r, int):
                    v = int(v / r)  # C# int division truncates toward zero
                else:
                    v = v / r
        return v

    def factor(self):
        if self.peek()[1] == "-":
            self.take()
            return -self.factor()
        return self.atom()

    def atom(self):
        kind, val = self.peek()
        if val is None:
            fail(self.src, self.line, "unexpected end of expression")
        if kind == "int":
            self.take()
            return int(val)
        if kind == "float":
            self.take()
            return float(val[:-1] if val.endswith("f") else val)
        if val == "(":
            self.take()
            if self.peek()[1] in ("int", "ushort", "short", "byte", "sbyte", "double", "float") and \
                    self.peek(1)[1] == ")":
                cast = self.take()[1]
                self.expect(")")
                return apply_cast(cast, self.factor(), self.src, self.line)
            v = self.expr_paren()
            self.expect(")")
            if self.peek()[0] == "toint":
                self.take()
                return 1 if v else 0
            return v
        if kind == "name":
            return self.name_atom()
        fail(self.src, self.line, "unexpected token %r" % (val,))

    def name_atom(self):
        name = self.take()[1]
        env = self.env
        if name == "true":
            return True
        if name == "false":
            return False
        if name in ("Item.sellPrice", "Item.buyPrice", "sellPrice", "buyPrice"):
            self.expect("(")
            args = self.call_args()
            self.expect(")")
            kind = "sell" if name.endswith("sellPrice") else "buy"
            if any(not isinstance(a, int) for a in args):
                fail(self.src, self.line, "non-int argument in price call")
            return price_value(kind, args, self.src, self.line)
        if name in ("GameShaders.Armor.GetShaderIdFromItemId",
                    "GameShaders.Hair.GetShaderIdFromItemId"):
            self.expect("(")
            args = self.call_args()
            self.expect(")")
            if len(args) != 1:
                fail(self.src, self.line, "shader-id lookup takes one arg")
            if name.endswith("Armor.GetShaderIdFromItemId"):
                return env["tables"]["dye_ids"].get(args[0], 0)
            return env["tables"]["hairdye_ids"].get(args[0], -1)
        if name == "type":
            return env["type"]
        if name.startswith("this."):
            field = name[len("this."):]
            if field in env["prices"]:
                return env["prices"][field]
            if field in env["row"]:
                return env["row"][field]
            fail(self.src, self.line, "unknown field reference this." + field)
        for prefix, table in (("ItemID.", env["ids"]["ItemID"]),
                              ("AmmoID.", env["ids"]["AmmoID"]),
                              ("ProjectileID.", env["ids"]["ProjectileID"]),
                              ("BuffID.", env["ids"]["BuffID"]),
                              ("TileID.", env["ids"]["TileID"]),
                              ("WallID.", env["ids"]["WallID"]),
                              ("ItemRarityColor.", env["ids"]["ItemRarityColor"])):
            if name.startswith(prefix):
                const = name[len(prefix):]
                if const not in table:
                    fail(self.src, self.line, "unknown %s constant %s" % (prefix, const))
                return table[const]
        if name in env["locals"]:
            return env["locals"][name]
        if name in env["loopvars"]:
            return env["loopvars"][name]
        # Bare member reference (`bait > 0`, `useTime < 1`) — the 1.4.6.2
        # decompilation drops the `this.` qualifier. Locals/loop vars above
        # shadow the fields, matching C#.
        if name in env["prices"]:
            return env["prices"][name]
        if name in env["row"]:
            return env["row"][name]
        fail(self.src, self.line, "unknown identifier in expression: " + name)

    def call_args(self):
        args = []
        if self.peek()[1] == ")":
            return args
        while True:
            args.append(self.add_expr())
            if self.peek()[1] == ",":
                self.take()
                continue
            break
        return args


def apply_cast(cast, v, src, line):
    if cast == "double":
        return float(v)
    if cast == "float":
        return float(v)  # f32 rounding differences are irrelevant at these magnitudes
    if cast == "int":
        return int(v)  # C# (int) truncates toward zero
    if cast == "ushort":
        if not 0 <= int(v) <= 0xFFFF:
            fail(src, line, "ushort cast out of range: %s" % v)
        return int(v)
    if cast == "short":
        if not -0x8000 <= int(v) <= 0x7FFF:
            fail(src, line, "short cast out of range: %s" % v)
        return int(v)
    if cast == "byte":
        if not 0 <= int(v) <= 255:
            fail(src, line, "byte cast out of range: %s" % v)
        return int(v)
    if cast == "sbyte":
        if not -128 <= int(v) <= 127:
            fail(src, line, "sbyte cast out of range: %s" % v)
        return int(v)
    fail(src, line, "unsupported cast " + cast)


def eval_expr(expr, env, src, line):
    return ExprParser(tokenize(expr, src, line), env, src, line).parse()


COND_SPLIT_RE = re.compile(r"\s*(\|\||&&)\s*")


def eval_cond(cond, env, src, line):
    """Evaluate a whitelisted boolean condition (comparisons joined by && / ||)."""
    return bool(ExprParser(tokenize(cond, src, line), env, src, line).parse())


VARIANT_COND_RE = re.compile(r"(?:this\.)?Variant\s*(==|!=)\s*ItemVariants\.(\w+)Variant$")


# ---------------------------------------------------------------------------
# Execution
# ---------------------------------------------------------------------------

class Ctx:
    """Interpreter context for one item id."""

    def __init__(self, ids, prices, tables):
        self.ids = ids
        self.prices = prices
        self.tables = tables  # projhook / is_food / is_drill / is_chainsaw / deprecated
        self.row = {}
        self.locals = {}
        self.loopvars = {}
        self.returned = False
        self.brk = False
        self.variant_rows = []       # (id, variant, [(op, field, value)], kind, line)
        self.deviation_sites = []    # (id, line, what)
        self.redirect_to = None
        self.deprecated_hit = False
        self.material_written = False  # the case body assigned `material` itself
        self.write_log = []            # fields written, in order (variant check)
        self.seed_overrides = []       # (id, field, factor, line) from infectedSeed
        self.player_color = None       # live player-colour source for Item.color, if any

    def env(self, type_value):
        return {"ids": self.ids, "prices": self.prices, "row": self.row,
                "locals": self.locals, "loopvars": self.loopvars,
                "tables": self.tables,
                "type": type_value}


def exec_stmts(stmts, ctx, type_value, src, casemap=None, in_switch=False):
    for st in stmts:
        if ctx.returned:
            return
        if ctx.brk:
            # A `break` from an inner body exits the enclosing statement list
            # too — C# `if (type < 3315 || type > 3317) { break; } goto case
            # 3262;` (Item.cs:30037-30041) never reaches its goto; without this
            # the guard-broken id fell through into the goto's case body (the
            # yoyo template over every unmatched id of the switch).
            return
        kind = st[0]
        line = st[1]
        if kind == "break":
            if not in_switch:
                fail(src, line, "break outside switch")
            ctx.brk = True
            return
        if kind == "return":
            ctx.returned = True
            return
        if kind == "group":
            exec_stmts(st[2], ctx, type_value, src, casemap, in_switch)
            if ctx.brk:
                return
        elif kind == "assign":
            _, _, field, rhs = st
            env = ctx.env(type_value)
            if field == "UseSound":
                # `this.UseSound = SoundID.X;` / `= null;` — resolved to a
                # SOUND_STYLES index (or None), not an int expression.
                ctx.row["UseSound"] = resolve_use_sound(rhs, ctx, src, line)
                ctx.write_log.append("UseSound")
                continue
            if field == "color":
                # `this.color = new Color(r, g, b, a)` / `= default` (ResetStats
                # `Item.cs:41195`) / live player colour (`Main.player[...]`). The
                # live colours are not constants: row color stays None and the id
                # rides the emitted PLAYER_COLOR table.
                ctx.row["color"] = resolve_item_color(rhs, ctx, src, line)
                ctx.write_log.append("color")
                continue
            # chained assignment `a = (b = RHS)`: the innermost field takes the
            # value first, then the outer ones (same value)
            fields = [field]
            while True:
                m = re.match(r"^\((?:this\.)?(\w+) = (.+)\)$", rhs)
                if not m:
                    break
                fields.append(m.group(1))
                rhs = m.group(2)
            value = eval_expr(rhs, env, src, line)
            for f in reversed(fields):
                ctx.row[f] = value
                ctx.write_log.append(f)
                if f == "material":
                    ctx.material_written = True
        elif kind == "compound":
            _, _, field, op, rhs = st
            env = ctx.env(type_value)
            if field not in ctx.row:
                fail(src, line, "compound op on unset field " + field)
            delta = eval_expr(rhs, env, src, line)
            ctx.row[field] = apply_compound(op, ctx.row[field], delta, src, line)
            ctx.write_log.append(field)
        elif kind == "localcompound":
            _, _, name, op, rhs = st
            env = ctx.env(type_value)
            if name not in ctx.locals:
                fail(src, line, "compound op on unset local " + name)
            delta = eval_expr(rhs, env, src, line)
            ctx.locals[name] = apply_compound(op, ctx.locals[name], delta, src, line)
        elif kind == "call":
            _, _, name, args, named = st
            env = ctx.env(type_value)
            HELPER_TABLE[name](ctx, type_value, args, named, src, line, env)
        elif kind == "sdcall":
            _, _, method, arg = st
            env = ctx.env(type_value)
            target = eval_expr(arg, env, src, line)
            # `method` is the parsed-region NAME ("SetDefaults3"); the parsed
            # block list rides on ctx.methods so the inheritance runs the real
            # body (Item.cs:31271-style `SetDefaults1(1)` inheritances).
            # W4-g35: the nested call's `return;` exits the NESTED method only
            # (C# `this.SetDefaults3(2774); type = 2779; this.shoot = 430;`
            # keeps running the caller, Item.cs:26576-26581) — save/restore
            # the flag so the post-call overrides are not dropped.
            saved_returned = ctx.returned
            # The nested method's switches dispatch on its ARGUMENT (the C#
            # `type` parameter), not the caller's current row type — track it
            # so the switch handler below reads the right subject.
            saved_subject = getattr(ctx, "switch_subject", None)
            ctx.switch_subject = target
            run_method(ctx.methods[method], target, ctx, src)
            ctx.switch_subject = saved_subject
            ctx.returned = saved_returned
        elif kind == "local":
            _, _, name, rhs = st
            env = ctx.env(type_value)
            ctx.locals[name] = eval_expr(rhs, env, src, line)
        elif kind == "localassign":
            _, _, name, rhs = st
            env = ctx.env(type_value)
            if name == "type":
                # `type = 52;` inside case 52 (Item.cs:2004) — self-assignment
                # of the switch parameter; a true re-point
                # (`this.SetDefaults3(2774); type = 2779;`, Item.cs:26577-78)
                # re-points the parameter for the caller's remaining
                # statements — W4-g35 tracks it on the row so later switches
                # dispatch on the NEW value (the C# local shadows nothing
                # else; `this.type` was written by the nested call's own
                # `ResetStats(type)` head).
                v = eval_expr(rhs, env, src, line)
                ctx.row["type"] = v
                # The re-point also updates THIS method's switch subject (the
                # C# parameter) — without it the caller's later switches keep
                # dispatching on the pre-call value. `continue`, NOT `return`:
                # the case body's remaining statements (the 2779 shoot/
                # glowMask overrides, Item.cs:26579-26580) still run.
                if getattr(ctx, "switch_subject", None) is not None:
                    ctx.switch_subject = v
                continue
            if name not in ctx.locals:
                fail(src, line, "assignment to unknown local " + name)
            ctx.locals[name] = eval_expr(rhs, env, src, line)
        elif kind == "if":
            _, _, cond, body, else_body = st
            vm = VARIANT_COND_RE.match(cond)
            if vm:
                handle_variant_branch(ctx, st, type_value, src, vm)
                continue
            special = SPECIAL_CONDS.get(cond)
            if special is not None:
                special(ctx, type_value, body, src, line)
                continue
            taken = eval_cond(cond, ctx.env(type_value), src, line)
            branch = body if taken else else_body
            if branch:
                exec_stmts(branch, ctx, type_value, src, casemap, in_switch)
                # a `break` here belongs to an enclosing switch — it propagates
        elif kind == "switch":
            _, _, cmap, default = st
            # W4-g35: the switch subject is the CURRENT `type` parameter —
            # inside a nested `this.SetDefaults3(2774)` call it is the
            # sdcall's argument (ctx.switch_subject), at the top level the
            # row's own type (which a bare `type = N;` re-point updates).
            # Using the outer type_value here re-ran the CALLER's case inside
            # the nested method (the 2779 shoot/glowMask overrides were
            # overwritten by the recursive 2774-template dispatch).
            subject = getattr(ctx, "switch_subject", None)
            if subject is None:
                subject = ctx.row.get("type", type_value)
            body = cmap.get(subject)
            if body is None:
                body = default
            if body:
                exec_stmts(body, ctx, subject, src, cmap, in_switch=True)
            if ctx.brk:
                ctx.brk = False
        elif kind == "goto":
            _, _, target = st
            if casemap is None or target not in casemap:
                fail(src, line, "goto case %s outside its switch" % target)
            exec_stmts(casemap[target], ctx, type_value, src, casemap, in_switch=True)
            return  # the goto replaces the remaining statements of this body
        elif kind == "skip":
            pass
        else:
            fail(src, line, "unsupported statement kind " + kind)


def apply_compound(op, cur, delta, src, line):
    if op == "+=":
        return cur + delta
    if op == "-=":
        return cur - delta
    if op == "*=":
        return cur * delta
    if op == "/=":
        if isinstance(cur, int) and isinstance(delta, int):
            return int(cur / delta)  # C# int division truncates toward zero
        return cur / delta
    fail(src, line, "unknown compound op " + op)


def handle_variant_branch(ctx, st, type_value, src, vm):
    """Record `if (this.Variant ==/!= XVariant) {...}` as VARIANT_OVERRIDES data.

    `==` branches: the base row keeps the no-variant state; the branch body's
    assignments are evaluated against the row snapshot and recorded as absolute
    `Set` ops (a relative `(int)(this.F * k)` resolves against the snapshot —
    valid because the post-run check forbids later writes to branch fields).

    `!=` branches: the body DOES apply to the no-variant state (baked into the
    base row by normal execution), and a restore row records the pre-branch
    values so `apply(id, X)` reproduces the skipped state exactly.
    """
    _, line, cond, body, else_body = st
    if else_body:
        fail(src, line, "Variant branch with else")
    negate = vm.group(1) == "!="
    variant = vm.group(2)
    if variant not in ("Stronger", "Weaker", "Rebalanced", "Enabled", "DisabledBossSummon"):
        fail(src, line, "unknown variant " + variant)
    for s in body:
        if s[0] != "assign":
            fail(src, line, "non-assignment inside Variant branch: %s" % (s[:2],))
    touched = [s[2] for s in body]
    before = {f: ctx.row.get(f) for f in touched}
    if negate:
        exec_stmts(body, ctx, type_value, src)  # base state includes the branch
        ops = [("Set", f, "__MATERIAL__" if f == "material" else before[f])
               for f in touched]
        ctx.variant_rows.append((ctx.row["type"], variant, ops, "restore", line,
                                 len(ctx.write_log)))
    else:
        snap = dict(ctx.row)
        env = ctx.env(type_value)
        env = dict(env, row=snap)
        ops = []
        for s in body:
            _, l2, field, rhs = s
            if field == "material":
                fail(src, l2, "material write inside a Variant == branch")
            ops.append(("Set", field, eval_expr(rhs, env, src, l2)))
        ctx.variant_rows.append((ctx.row["type"], variant, ops, "delta", line,
                                 len(ctx.write_log)))


# Special epilogue/interpreter conditions, dispatched by exact source text.
def _cond_redirect(ctx, type_value, body, src, line):
    # Item.cs:41107-41110 - full SetDefaults(1533 + type - 1803); resolved
    # generator-side by copying the already-final row of that id. SPECIAL_CONDS
    # dispatches by source text without evaluating, so the range gate repeats
    # here; the body's runtime call is a named parse-level skip.
    if 1803 <= type_value <= 1807:
        ctx.redirect_to = 1533 + type_value - 1803


def _cond_projhook(ctx, type_value, body, src, line):
    if ctx.row.get("shoot", 0) in ctx.tables["projhook"]:
        exec_stmts(body, ctx, type_value, src)


def _cond_drill(ctx, type_value, body, src, line):
    t = ctx.row["type"]
    if t in ctx.tables["is_drill"] or t in ctx.tables["is_chainsaw"] or t == 1262:
        exec_stmts(body, ctx, type_value, src)


def _cond_isfood(ctx, type_value, body, src, line):
    if ctx.row["type"] in ctx.tables["is_food"]:
        exec_stmts(body, ctx, type_value, src)


def _cond_deprecated(ctx, type_value, body, src, line):
    t = ctx.row["type"]
    if 0 < t < ITEM_COUNT and t in ctx.tables["deprecated"]:
        ctx.deprecated_hit = True  # TurnToAir ⇒ SetDefaults(0), Item.cs:41112-41115


def _cond_infected(ctx, type_value, body, src, line):
    # `if (Main.infectedSeed) { this.shootSpeed *= 2.2f; }` (Item.cs:2051-2054).
    # The table is world-independent, so the factor is emitted as a runtime
    # seed override (`INFECTED_SEED_SHOOT_SPEED`) instead of baked into the
    # base row — this retires the old G3-7 DEVIATION. Only the multiplicative
    # form the source writes is accepted; anything else fails loudly.
    for s in body:
        if s[0] != "compound" or s[3] != "*=":
            fail(src, s[1], "Main.infectedSeed body is not a `*=` compound")
        _, l2, field, _op, rhs = s
        mult = eval_expr(rhs, ctx.env(type_value), src, l2)
        if field != "shootSpeed":
            fail(src, l2, "Main.infectedSeed override on unsupported field " + field)
        ctx.seed_overrides.append((ctx.row["type"], field, float(mult), l2))


SPECIAL_CONDS = {
    "type >= 1803 && type <= 1807": _cond_redirect,
    "Main.projHook[shoot]": _cond_projhook,
    "ItemID.Sets.IsDrill[type] || ItemID.Sets.IsChainsaw[type] || type == 1262": _cond_drill,
    "ItemID.Sets.IsFood[type]": _cond_isfood,
    "type > 0 && type < ItemID.Count && ItemID.Sets.Deprecated[type]": _cond_deprecated,
    "Main.infectedSeed": _cond_infected,
    # 1.4.5.8 form (the `this.`-qualified source) — kept so either decompilation
    # layout dispatches to the same handler.
    "this.type >= 1803 && this.type <= 1807": _cond_redirect,
    "Main.projHook[this.shoot]": _cond_projhook,
    "ItemID.Sets.IsDrill[this.type] || ItemID.Sets.IsChainsaw[this.type] || this.type == 1262": _cond_drill,
    "ItemID.Sets.IsFood[this.type]": _cond_isfood,
    "this.type > 0 && this.type < ItemID.Count && ItemID.Sets.Deprecated[this.type]": _cond_deprecated,
}


# ---------------------------------------------------------------------------
# Helper ports (each cites its C# body; skipped fields keep the reasons above)
# ---------------------------------------------------------------------------

def _arg(args, named, key, i, default, env, src, line):
    if key in named:
        return eval_expr(named[key], env, src, line)
    if i < len(args):
        return eval_expr(args[i], env, src, line)
    if default is not None:
        return default
    fail(src, line, "missing argument %d for helper" % i)


def _set_sound(ctx, name):
    """Set `UseSound` to the SOUND_STYLES index of `SoundID.<name>` (or None)."""
    ctx.row["UseSound"] = None if name is None else _SOUND_BY_NAME[name]


def h_SetShopValues(ctx, type_value, args, named, src, line, env):
    """`SetShopValues(ItemRarityColor rarity, int coinValue)` — Item.cs:40787-40791."""
    ctx.row["rare"] = eval_expr(args[0], env, src, line)
    ctx.row["value"] = eval_expr(args[1], env, src, line)


def h_DefaultToFood(ctx, type_value, args, named, src, line, env):
    """`DefaultToFood(int foodbuff, int foodbuffduration, bool useGulpSound = false,
    int animationTime = 17)` (Item.cs:40747-40772; UseSound Item3/Item2)."""
    gulp = bool(_arg(args, named, "useGulpSound", 2, False, env, src, line))
    anim = _arg(args, named, "animationTime", 3, 17, env, src, line)
    _set_sound(ctx, "Item3" if gulp else "Item2")
    ctx.row["useStyle"] = 9 if gulp else 2
    ctx.row["useTurn"] = True
    ctx.row["useTime"] = anim
    ctx.row["useAnimation"] = anim
    ctx.row["consumable"] = True
    ctx.row["buffType"] = eval_expr(args[0], env, src, line)
    ctx.row["buffTime"] = eval_expr(args[1], env, src, line)
    ctx.row["rare"] = 1
    ctx.row["value"] = price_value("buy", [0, 0, 20], src, line)


def h_DefaultToHealingPotion(ctx, type_value, args, named, src, line, env):
    """`DefaultToHealingPotion(int healingAmount, int animationTime = 17)`
    (Item.cs:40774-40785)."""
    anim = _arg(args, named, "animationTime", 1, 17, env, src, line)
    _set_sound(ctx, "Item3")
    ctx.row["useStyle"] = 9
    ctx.row["useTurn"] = True
    ctx.row["useTime"] = anim
    ctx.row["useAnimation"] = anim
    ctx.row["consumable"] = True
    ctx.row["rare"] = 1
    ctx.row["value"] = price_value("buy", [0, 0, 20], src, line)
    ctx.row["potion"] = True
    ctx.row["healLife"] = eval_expr(args[0], env, src, line)


def h_DefaultToHeadgear(ctx, type_value, args, named, src, line, env):
    """1.4.6.2: `DefaultToHeadgear(int helmetArtID)` (Item.cs:40793-40796). The
    1.4.5.8 form was `(newwidth, newheight, headSlot)`; that shape is still
    accepted so the 1.4.5.8-shaped table stays reproducible."""
    if len(args) >= 3 or "newwidth" in named:
        ctx.row["width"] = _arg(args, named, "newwidth", 0, None, env, src, line)
        ctx.row["height"] = _arg(args, named, "newheight", 1, None, env, src, line)
        ctx.row["headSlot"] = eval_expr(args[2], env, src, line)
    else:
        ctx.row["headSlot"] = eval_expr(args[0], env, src, line)


def h_DefaultToBody(ctx, type_value, args, named, src, line, env):
    """1.4.6.2: `DefaultToBody(int bodySlotID)` (Item.cs:40798-40801); 1.4.5.8
    form `(newwidth, newheight, bodySlot)`."""
    if len(args) >= 3 or "newwidth" in named:
        ctx.row["width"] = _arg(args, named, "newwidth", 0, None, env, src, line)
        ctx.row["height"] = _arg(args, named, "newheight", 1, None, env, src, line)
        ctx.row["bodySlot"] = eval_expr(args[2], env, src, line)
    else:
        ctx.row["bodySlot"] = eval_expr(args[0], env, src, line)


def h_DefaultToLegs(ctx, type_value, args, named, src, line, env):
    """1.4.6.2: `DefaultToLegs(int legSlotID)` (Item.cs:40803-40806); 1.4.5.8
    form `(newwidth, newheight, legSlot)`."""
    if len(args) >= 3 or "newwidth" in named:
        ctx.row["width"] = _arg(args, named, "newwidth", 0, None, env, src, line)
        ctx.row["height"] = _arg(args, named, "newheight", 1, None, env, src, line)
        ctx.row["legSlot"] = eval_expr(args[2], env, src, line)
    else:
        ctx.row["legSlot"] = eval_expr(args[0], env, src, line)


def h_DefaultToAccessory(ctx, type_value, args, named, src, line, env):
    """Item.cs:40808-40811."""
    ctx.row["accessory"] = True


def h_DefaultToInfoAccessory(ctx, type_value, args, named, src, line, env):
    """Item.cs:40813-40817."""
    h_DefaultToAccessory(ctx, type_value, args, named, src, line, env)
    ctx.row["hasVanityEffects"] = True


def h_DefaultToGuitar(ctx, type_value, args, named, src, line, env):
    """Item.cs:40819-40825."""
    ctx.row["autoReuse"] = True
    ctx.row["holdStyle"] = 5
    ctx.row["useStyle"] = 12
    ctx.row["useTime"] = 12
    ctx.row["useAnimation"] = 12


def h_DefaultToMusicBox(ctx, type_value, args, named, src, line, env):
    """Item.cs:40827-40842."""
    ctx.row["useStyle"] = 1
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True
    ctx.row["createTile"] = 139
    ctx.row["placeStyle"] = eval_expr(args[0], env, src, line)
    ctx.row["rare"] = 4
    ctx.row["value"] = 100000
    ctx.row["accessory"] = True
    ctx.row["hasVanityEffects"] = True
    ctx.row["vanity"] = True


def h_DefaultToQuestFish(ctx, type_value, args, named, src, line, env):
    """Item.cs:23306-23310."""
    ctx.row["questItem"] = True
    ctx.row["rare"] = -11


def h_DefaultToGolfBall(ctx, type_value, args, named, src, line, env):
    """Item.cs:30026-30040."""
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    _set_sound(ctx, "Item1")
    ctx.row["useStyle"] = 1
    ctx.row["shootSpeed"] = 12.0
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 15
    ctx.row["noUseGraphic"] = True   # :30034
    ctx.row["noMelee"] = True        # :30035
    ctx.row["value"] = 0
    ctx.row["accessory"] = True
    h_SetShopValues(ctx, type_value, ["ItemRarityColor.Green2", "Item.buyPrice(0, 1)"],
                    {}, src, line, env)
    ctx.row["hasVanityEffects"] = True


def h_DefaultToBanner(ctx, type_value, args, named, src, line, env):
    """Item.cs:39988-39992."""
    h_SetShopValues(ctx, type_value, ["ItemRarityColor.Blue1", "1000"], {}, src, line, env)
    h_DefaultToPlaceableTile(ctx, type_value, ["(ushort)91", args[0] if args else "0"],
                             {}, src, line, env)


def h_DefaultToMonolith(ctx, type_value, args, named, src, line, env):
    """Item.cs:39994-39999."""
    h_DefaultToPlaceableTile(ctx, type_value, [args[0]], {"tileStyleToPlace": args[1]}
                             if len(args) > 1 else {}, src, line, env)
    ctx.row["accessory"] = True
    ctx.row["vanity"] = True


def h_DefaultToBomb(ctx, type_value, args, named, src, line, env):
    """Item.cs:40001-40012."""
    ctx.row["useStyle"] = 1
    ctx.row["shootSpeed"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    _set_sound(ctx, "Item1")
    ctx.row["consumable"] = True
    ctx.row["useAnimation"] = 40
    ctx.row["useTime"] = 40
    ctx.row["noUseGraphic"] = True   # :40010
    ctx.row["noMelee"] = True        # :40011


def h_DefaultToVoiceOverrideAccessory(ctx, type_value, args, named, src, line, env):
    """Item.cs:40014-40024 (UseSound = null)."""
    _set_sound(ctx, None)
    ctx.row["useStyle"] = 4
    ctx.row["useTurn"] = False
    ctx.row["useAnimation"] = 17
    ctx.row["useTime"] = 17
    ctx.row["accessory"] = True
    ctx.row["vanity"] = True
    ctx.row["voiceSlot"] = eval_expr(args[0], env, src, line)   # :40023


def h_DefaultToSolution(ctx, type_value, args, named, src, line, env):
    """Item.cs:40026-40033."""
    ctx.row["shoot"] = eval_expr(args[0], env, src, line) - 145
    ctx.row["ammo"] = env["ids"]["AmmoID"]["Solution"]
    ctx.row["value"] = price_value("buy", [0, 0, 15], src, line)
    ctx.row["rare"] = 3
    ctx.row["consumable"] = True


def h_DefaultToWhip(ctx, type_value, args, named, src, line, env):
    """Item.cs:40035-40049."""
    anim = _arg(args, named, "animationTotalTime", 4, 30, env, src, line)
    ctx.row["autoReuse"] = False
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = anim
    ctx.row["useTime"] = anim
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    _set_sound(ctx, "Item152")
    ctx.row["noMelee"] = True        # :40043
    ctx.row["summon"] = True
    ctx.row["noUseGraphic"] = True   # :40045
    ctx.row["damage"] = eval_expr(args[1], env, src, line)
    ctx.row["knockBack"] = eval_expr(args[2], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[3], env, src, line)


def h_DefaultToKite(ctx, type_value, args, named, src, line, env):
    """Item.cs:40051-40059."""
    h_DefaultToThrownWeapon(ctx, type_value, [args[0], "15", "8f"], {}, src, line, env)
    ctx.row["consumable"] = False
    ctx.row["ranged"] = False
    ctx.row["noUseGraphic"] = True   # :40056
    h_SetShopValues(ctx, type_value, ["ItemRarityColor.Blue1", "Item.buyPrice(0, 2)"], {},
                    src, line, env)
    ctx.row["createTile"] = 723


def h_DefaultToVanitypet(ctx, type_value, args, named, src, line, env):
    """Item.cs:40157-40169."""
    ctx.row["damage"] = 0
    _set_sound(ctx, "Item2")
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = 20
    ctx.row["useTime"] = 20
    ctx.row["rare"] = 3
    ctx.row["noMelee"] = True        # :40165
    ctx.row["value"] = price_value("sell", [0, 2], src, line)
    ctx.row["buffType"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)


def h_DefaultToSeaShell(ctx, type_value, args, named, src, line, env):
    """Item.cs:40185-40215 — includes the `switch (this.type)` placeStyle/value table."""
    ctx.row["useStyle"] = 1
    ctx.row["autoReuse"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["consumable"] = True
    ctx.row["createTile"] = 324
    t = ctx.row["type"]
    if t == 4071:
        ctx.row["placeStyle"] = 12
        ctx.row["value"] = price_value("sell", [0, 1], src, line)
    elif t == 4073:
        ctx.row["placeStyle"] = 9
        ctx.row["value"] = price_value("sell", [0, 0, 20], src, line)
    elif t == 4072:
        ctx.row["placeStyle"] = 6
        ctx.row["value"] = price_value("sell", [0, 0, 20], src, line)
    elif t == 2626:
        ctx.row["placeStyle"] = 3
        ctx.row["value"] = price_value("sell", [0, 0, 10], src, line)
    else:
        ctx.row["value"] = price_value("sell", [0, 0, 5], src, line)


def h_DefaultToCapturedCritter(ctx, type_value, args, named, src, line, env):
    """Item.cs:40217-40228."""
    ctx.row["useStyle"] = 1
    ctx.row["autoReuse"] = True
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["consumable"] = True
    ctx.row["noUseGraphic"] = True   # :40225
    ctx.row["makeNPC"] = eval_expr(args[0], env, src, line)
    ctx.row["createTile"] = 724


def h_DefaultToStaff(ctx, type_value, args, named, src, line, env):
    """Item.cs:40230-40235 (UseSound Item43)."""
    h_DefaultToMagicWeapon(ctx, type_value, [args[0], args[2], args[1], "true"], {},
                           src, line, env)
    ctx.row["mana"] = eval_expr(args[3], env, src, line)
    _set_sound(ctx, "Item43")


def h_DefaultToSpear(ctx, type_value, args, named, src, line, env):
    """Item.cs:40237-40249."""
    anim = eval_expr(args[2], env, src, line)
    ctx.row["useStyle"] = 5
    ctx.row["useAnimation"] = 31
    ctx.row["useTime"] = 31
    ctx.row["shootSpeed"] = eval_expr(args[1], env, src, line)
    _set_sound(ctx, "Item1")
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["noMelee"] = True        # :40245
    ctx.row["noUseGraphic"] = True   # :40246
    ctx.row["melee"] = True
    ctx.row["useAnimation"] = anim
    ctx.row["useTime"] = anim


def h_DefaultToMinecart(ctx, type_value, args, named, src, line, env):
    """Item.cs:40615-40618."""
    ctx.row["mountType"] = eval_expr(args[0], env, src, line)


def h_DefaultToPlaceableWall(ctx, type_value, args, named, src, line, env):
    """Item.cs:40620-40629."""
    ctx.row["useStyle"] = 1
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 7
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True
    ctx.row["createWall"] = eval_expr(args[0], env, src, line)


def h_SetWeaponValues(ctx, type_value, args, named, src, line, env):
    """Item.cs:40631-40636."""
    ctx.row["damage"] = eval_expr(args[0], env, src, line)
    ctx.row["knockBack"] = eval_expr(args[1], env, src, line)
    ctx.row["crit"] = _arg(args, named, "bonusCritChance", 2, 0, env, src, line)


def h_DefaultToBow(ctx, type_value, args, named, src, line, env):
    """Item.cs:40638-40642 (UseSound Item5)."""
    auto = bool(_arg(args, named, "hasAutoReuse", 2, False, env, src, line))
    h_DefaultToRangedWeapon(ctx, type_value,
                            ["1", "AmmoID.Arrow", args[0], args[1], "true" if auto else "false"],
                            {}, src, line, env)
    _set_sound(ctx, "Item5")


def h_DefaultToMagicWeapon(ctx, type_value, args, named, src, line, env):
    """Item.cs:40644-40654."""
    auto = bool(_arg(args, named, "hasAutoReuse", 3, False, env, src, line))
    ctx.row["autoReuse"] = auto
    ctx.row["useStyle"] = 5
    ctx.row["useAnimation"] = eval_expr(args[1], env, src, line)
    ctx.row["useTime"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[2], env, src, line)
    ctx.row["noMelee"] = True        # :40652
    ctx.row["magic"] = True


def h_DefaultToRangedWeapon(ctx, type_value, args, named, src, line, env):
    """Item.cs:40656-40667."""
    auto = bool(_arg(args, named, "hasAutoReuse", 4, False, env, src, line))
    ctx.row["autoReuse"] = auto
    ctx.row["useStyle"] = 5
    ctx.row["useAnimation"] = eval_expr(args[2], env, src, line)
    ctx.row["useTime"] = eval_expr(args[2], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["useAmmo"] = eval_expr(args[1], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[3], env, src, line)
    ctx.row["noMelee"] = True        # :40665
    ctx.row["ranged"] = True


def h_DefaultToThrownWeapon(ctx, type_value, args, named, src, line, env):
    """Item.cs:40669-40680."""
    auto = bool(_arg(args, named, "hasAutoReuse", 3, False, env, src, line))
    ctx.row["autoReuse"] = auto
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = eval_expr(args[1], env, src, line)
    ctx.row["useTime"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[2], env, src, line)
    ctx.row["noMelee"] = True        # :40677
    ctx.row["ranged"] = True
    ctx.row["consumable"] = True


def h_DefaultToTorch(ctx, type_value, args, named, src, line, env):
    """Item.cs:40682-40696."""
    allow_water = bool(_arg(args, named, "allowWaterPlacement", 1, False,
                            env, src, line))
    ctx.row["flame"] = True          # :40684
    ctx.row["noWet"] = not allow_water  # :40685 `noWet = !allowWaterPlacement`
    ctx.row["holdStyle"] = 1
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True
    ctx.row["createTile"] = 4
    ctx.row["placeStyle"] = eval_expr(args[0], env, src, line)
    ctx.row["value"] = 60
    ctx.row["useStyle"] = 1
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10


def h_DefaultToPlaceableTile(ctx, type_value, args, named, src, line, env):
    """Item.cs:40698-40713 (the int overload delegates to the ushort one)."""
    ctx.row["createTile"] = eval_expr(args[0], env, src, line)
    ctx.row["placeStyle"] = _arg(args, named, "tileStyleToPlace", 1, 0, env, src, line)
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["useTurn"] = True
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True


def h_MakeUsableWithChlorophyteExtractinator(ctx, type_value, args, named, src, line, env):
    """Item.cs:40715-40723."""
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["chlorophyteExtractinatorConsumable"] = True
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True


def h_DefaultToGolfClub(ctx, type_value, args, named, src, line, env):
    """`DefaultToGolfClub()` (Item.cs:40725-40735; UseSound = null)."""
    _set_sound(ctx, None)
    ctx.row["channel"] = True
    ctx.row["useStyle"] = 8
    ctx.row["holdStyle"] = 4
    ctx.row["shootSpeed"] = 6.0
    ctx.row["shoot"] = 722
    ctx.row["useAnimation"] = 12
    ctx.row["useTime"] = 12
    ctx.row["noMelee"] = True        # :40734


def h_DefaultToLawnMower(ctx, type_value, args, named, src, line, env):
    """`DefaultToLawnMower()` (Item.cs:40737-40745, UseSound Item23)."""
    ctx.row["holdStyle"] = 1
    ctx.row["useStyle"] = 11
    ctx.row["useAnimation"] = 30
    ctx.row["useTime"] = 10
    _set_sound(ctx, "Item23")
    ctx.row["autoReuse"] = True


HELPER_TABLE = {
    "SetShopValues": h_SetShopValues,
    "DefaultToFood": h_DefaultToFood,
    "DefaultToHealingPotion": h_DefaultToHealingPotion,
    "DefaultToHeadgear": h_DefaultToHeadgear,
    "DefaultToBody": h_DefaultToBody,
    "DefaultToLegs": h_DefaultToLegs,
    "DefaultToAccessory": h_DefaultToAccessory,
    "DefaultToInfoAccessory": h_DefaultToInfoAccessory,
    "DefaultToGuitar": h_DefaultToGuitar,
    "DefaultToMusicBox": h_DefaultToMusicBox,
    "DefaultToQuestFish": h_DefaultToQuestFish,
    "DefaultToGolfBall": h_DefaultToGolfBall,
    "DefaultToBanner": h_DefaultToBanner,
    "DefaultToMonolith": h_DefaultToMonolith,
    "DefaultToBomb": h_DefaultToBomb,
    "DefaultToVoiceOverrideAccessory": h_DefaultToVoiceOverrideAccessory,
    "DefaultToSolution": h_DefaultToSolution,
    "DefaultToWhip": h_DefaultToWhip,
    "DefaultToKite": h_DefaultToKite,
    "DefaultToVanitypet": h_DefaultToVanitypet,
    "DefaultToSeaShell": h_DefaultToSeaShell,
    "DefaultToCapturedCritter": h_DefaultToCapturedCritter,
    "DefaultToStaff": h_DefaultToStaff,
    "DefaultToSpear": h_DefaultToSpear,
    "DefaultToMinecart": h_DefaultToMinecart,
    "DefaultToPlaceableWall": h_DefaultToPlaceableWall,
    "SetWeaponValues": h_SetWeaponValues,
    "DefaultToBow": h_DefaultToBow,
    "DefaultToMagicWeapon": h_DefaultToMagicWeapon,
    "DefaultToRangedWeapon": h_DefaultToRangedWeapon,
    "DefaultToThrownWeapon": h_DefaultToThrownWeapon,
    "DefaultToTorch": h_DefaultToTorch,
    "DefaultToPlaceableTile": h_DefaultToPlaceableTile,
    "MakeUsableWithChlorophyteExtractinator": h_MakeUsableWithChlorophyteExtractinator,
    "DefaultToGolfClub": h_DefaultToGolfClub,
    "DefaultToLawnMower": h_DefaultToLawnMower,
}


# ---------------------------------------------------------------------------
# Pinned legacy 1.4.5.8 tables (a12-083)
# ---------------------------------------------------------------------------
# `Item.width`/`Item.height` are 1.4.5.8 `Item` fields; the 1.4.6.2 `Item`
# has no such members (zero `width =` writes in `Item.cs`), so the sizes
# cannot be parsed from the current decompilation. The port targets 1.4.5.8
# and keeps them as the held-draw fallback (`world_sim/editing.rs`), so the
# complete 1.4.5.8 table is pinned here: the generator reproduces the committed
# rows byte-for-byte (`gen.py --check` green). Format:
# `"w,h=id|id-a-b;..."` (id ranges inclusive).
LEGACY_1458_SIZES = "8,8=97,234,278,283,515,546,1179,1302,1310,1335,1342,1349-1352,1783,1785,3009-3011,3108,3567,4915;8,10=9,94,619-621,631-634,832,911,913,932-933,1129,1384-1389,1418,1457,1702,1725,1727,1729,1796,1818,1828,2503-2504,2518,2549,2566,2581,2627-2630,2744,2822,3144-3146,3360-3361,3903-3908,3945,3957,4159,4180,4201,4222,4311,4416-4417,4460,4580,4922,5162,5183,5204,5292,5544,5562,5615,5703,5726,5751,5770,5791,5812,5833,5852,5872,5912,5946,5989,6012,6035,6058,6081,6103,6125;8,18=105,148,713,1405-1407,2045-2054,2153-2155,2236,2523,2542,2556,2571,2648-2651,2818,3117,3171-3173,3890,3936,3962,4150,4171,4192,4213,4303,4571,5153,5174,5195,5322,5553,5606,5694,5717,5743,5760,5781,5802,5823,5844,5862,5883,5902,5936,5959,5979,6002,6025,6048,6071,6094,6115;8,20=69;8,28=167,2896,3547,5594-5595;10,10=71,161,1130,4743,6152-6154;10,12=8,23,72,427-433,523,583-585,780-784,974,1245,1333,2274,3004,3045,3111,3114,4383-4388,4484-4485,5293,5353,5392-5394;10,14=73,177-182,999;10,20=323-324;10,24=337-342,789-791,845-847,1451-1456,1464-1469,1615-1701,2082-2091,2129-2134,2225,2533,2547,2563,2578,2643-2647,2819,2897-2994,3135-3137,3390-3452,3593-3594,3780,3789-3793,3837-3846,3892,3942,3969,4156,4177,4198,4219,4308,4541-4546,4577,4602,4687-4688,4965-4977,5159,5180,5201,5352,5497-5498,5559,5612,5651,5672-5673,5700,5723,5748,5767,5788,5809,5830,5849,5869,5889,5909,5943,5966,5986,6009,6032,6055,6078,6100,6122;10,26=2799;10,28=40-41,47,51,265,516,545,988,1235,1261,1334,1341,3003,3568,5348;10,32=4791-4796,4828,4981,5130;12,12=2-3,11-14,26,30,56,58,61,85,93,116,129-135,137-147,169-170,172-174,176,184,192,214,250,261,276,282,286,330,364-366,370,392,408-409,412-421,424,479-480,498,511-512,529,538-543,577,580-582,586-587,591-601,604-618,622-624,662-664,699-702,717-722,745-747,750-752,762-770,775,824-825,833-836,852-853,880,883-884,927-929,931,937,947,965-969,1101-1106,1124-1127,1146-1151,1246,1263,1267-1272,1337-1338,1344,1378-1383,1447-1448,1589-1594,1614,1723,1726,1728,1730,1734-1735,1774,1867-1868,1872-1905,1948-1957,1970-1976,1992,1994-2004,2006-2019,2119-2123,2156-2160,2162-2170,2173-2175,2178-2187,2190-2198,2203-2207,2210-2213,2260-2264,2271,2333-2339,2432-2441,2490,2505-2508,2607,2673-2698,2701,2740-2741,2751-2755,2787-2794,2860-2861,2868,2889-2895,2996,2999-3000,3002,3046-3050,3066-3067,3070-3078,3081-3083,3085-3089,3093,3100-3101,3112-3113,3191-3194,3203-3208,3214,3234,3238,3254-3257,3271-3277,3338-3348,3369,3380,3453-3455,3460-3461,3472,3563-3566,3573-3576,3584,3664,3707,3723-3724,3751-3753,3760-3762,3813-3817,3822,3952,3954,3956,3979-3987,4040,4052-4053,4068-4070,4076,4089,4140,4143,4233-4236,4260-4261,4274-4275,4279-4280,4345,4363,4373-4375,4395,4424,4464-4465,4480,4482,4486-4540,4548,4565,4647,4667,4689-4694,4761,4776,4831-4845,4847,4849,4879,4961,5135,5212,5216-5217,5291,5299-5300,5307,5311-5313,5328,5350,5357,5363,5365-5380,5396-5397,5399,5409-5416,5418,5420,5422,5424,5426,5428,5430,5432,5434,5436,5445-5450,5494,5545-5546,5569-5572,5623,5643,5711,5734,5919,5921,5923,5925,5927,5931,5954,5997,6020,6043,6066,6089,6110,6133,6142;12,14=74,154,307-318,522,1332,2357-2358;12,18=530-531,535-536;12,20=38,236,254-255,981,1339,1345-1348,1432;12,28=39,44,99,136,494,507-508,655,658,661,725,796,923,1390-1395,1431,1808,1859,1869,1993,2005,2032-2043,2145-2148,2226,2515,2530,2546,2564,2579,2641-2642,2747,2820,2888,3138-3140,3480,3486,3492,3498,3504,3510,3516,3891,3943,3970,4157,4178,4199,4220,4309,4578,4695-4700,5160,5181,5202,5282,5560,5613,5701,5724,5749,5768,5789,5810,5831,5850,5870,5890,5910,5944,5967,5987,6010,6033,6056,6079,6101,6123;12,30=34,358,628-630,806-810,826,915,970-973,1143,1396,1399,1402,1459,1509,1703-1708,1792,1814,1925,2228,2288,2524,2557,2572,2738,2812,3174-3176,3253,3743-3748,3889,3937,3963,4151,4172,4193,4214,4304,4572,5154,5175,5196,5554,5607,5695,5718,5761,5782,5803,5824,5863,5884,5903,5937,5960,5980,6003,6026,6049,6072,6095,6116;14,14=59,62,194-195,222,369,526-528,2171,4041-4048,4050-4051,4063-4065,4074-4075,4083-4088,4090-4091,4096-4127,4139,4141-4142,4165,4186,4207,4228-4232,4238-4241,4277-4278,4316,4326,4349-4354,4377-4378,4380,4389-4392,4396,4399,4405-4408,4422,4430-4441,4461-4462,4473-4476,4481,4483,4547,4552-4554,4564,4586,4599-4601,4609,4640-4646,4717-4721,4731,4846,4848,4850-4869,4871,4875-4878,4882-4895,4902-4907,4916-4921,4924-4951,4962-4964,5002-5003,5008,5066-5067,5081-5084,5110,5127-5128,5133,5137-5138,5168,5189,5210,5213-5215,5286-5287,5301,5306,5314-5316,5324,5329-5330,5349,5351,5395,5398,5401-5408,5417,5419,5421,5423,5425,5427,5429,5431,5433,5435,5439-5444,5464,5467-5472,5481-5482,5493,5512,5532-5533,5568,5621-5622,5652-5653,5674-5679,5709-5710,5732-5733,5755,5774,5795,5816,5837,5855,5876,5895,5916,5920,5922,5924,5926,5928,5930,5950,5953,5972,5993,5996,6016,6019,6039,6042,6062,6065,6085,6088,6107,6109,6129,6132,6134,6147;14,18=86,1328-1329,1570,2218;14,20=210,327,329,1141,1533-1537,1803-1807,3091-3092,4714;14,24=28,110,126,188-189,226-227,288-305,499-500,678,1134,1340,1353-1359,2209,2322-2329,2344-2351,2354-2356,2359,2756,2997,3001,3544,4477-4479,4870,5211,5496,5573;14,26=267,1307;14,28=25,55,65,119,159,191,284,399,650-652,670,816-820,837,912,983,1137-1140,1163-1164,1249,1299-1300,1324,1411-1413,1458,1513,1709-1712,1793,1815,1858,1863,1918,1924,2044,2265,2528,2561,2576,2815,3129-3131,3225,3241,3888,3941,3967,4155,4176,4197,4218,4307,4415,4576,4764,4818,5158,5179,5200,5298,5519,5558,5611,5699,5722,5747,5765,5786,5807,5828,5867,5907,5941,5964,5984,6007,6030,6053,6076,6098,6120;14,30=4381,5139-5146;14,32=120,682,3052,3859;14,38=3368,4144,4923;16,14=319-320,501,1508,1516-1521,1611,1811,1831;16,16=2340,2492,2739,2882,3245,3269,3384,3473,3541-3542,3602-3610,3613-3616,3618,3621-3622,3626,3629-3642,3663,3725-3729,3736-3741,3754-3756,3787,3835-3836,3852,3858,3870,3951,3953,3955,4059,4673,5070,5077,5080,5400;16,18=5,60,183,209,2887;16,24=31,53,66-67,350-351,356,854-855,857,860-863,885-893,897-904,906-908,950,953,963,975-977,984,987,1343,1612,1724,1862,1865,1921-1923,2234-2235,2242-2244,2257-2258,2423,2886,3017,3033-3035,3068,3090,3110,3201,4987,5076,5331,5438,5452,5518;16,30=603,669,753,994,1169-1172,1180-1183,1242,1311-1312,1798-1799,1810,1837,1914,1927,1959,2420,2428-2430,2491,2502,2587,3043,3060,3855-3857,4365-4366,4425,4550-4551,4603-4605,4701,4735-4737,4777,4797-4817,4960,5088-5091,5098,5131;18,12=244,247,251,256,588,1987,2501;18,14=260,262,755,840-841,843-844,865-866,1282-1287,2277-2279,2858-2859,3227,3579-3581,3587,3591,3735,3759,3770,3923,3927,3929,4256,4324,4994-4999,5001,5004,5045-5063,5071-5073,5078-5079,5099-5100,5102-5106,5115-5116,5386-5387,5457-5459,5515,5583-5585,5624-5626,5656-5658,5680-5685,5735-5736,6137-6139;18,16=331,2431;18,18=27,29,75-83,89-92,100-102,109,118,123-125,151-153,215,228-233,239-243,245-246,248-249,252-253,257-258,263-264,325-326,371-380,400-404,410-411,503-505,520-521,547-549,551-553,558-559,575,589-590,666-668,684-698,715,727-738,792-794,803-805,894-896,924-926,954-962,978-980,1001-1005,1135-1136,1159-1161,1205-1219,1291,1316-1318,1429,1503-1505,1514,1546-1550,1554-1568,1580-1582,1587-1588,1731-1733,1736-1773,1775-1781,1788-1790,1819-1824,1832-1834,1838-1843,1851-1854,1857,1906-1907,1932-1945,2161,2189,2199-2202,2222,2275,2361-2363,2367-2372,2417-2419,2498-2500,2509-2514,2757-2765,2803-2808,3187-3189,3242-3244,3246-3248,3263-3268,3335,3374-3376,3381-3383,3456-3459,3478-3479,3627,3732-3733,3757,3763,3773-3778,3783-3786,3794,3797-3808,3871-3882,4095,4128-4130,4132-4138,4321-4323,4549,4555-4563,4652-4654,4664-4666,4672,4678-4680,4685-4686,4704-4706,4708-4709,4732-4734,4738-4742,4747-4749,4751-4753,4755-4757,4765-4766,4768-4775,4779-4781,4784,4873,4896-4901,4911-4914,4955,4959,4982-4984,5007,5043,5068,5074,5109,5136,5279-5281,5285,5289,5305,5346,5356,5383-5384,5461-5462,5473-5480,5514,5516,5520-5524,5588-5593,5646-5650,5654,5660,5665-5666,5688,5738,6150-6151,6191-6192;18,20=42,68,259,279,287,422-423,517,949,985,1000,1122,1168,1330,1569,1571-1572,1809,1913,2208,2352-2353,2366,3005,3054,3079-3080,3105,3379,3477,3569,3571,3818-3820,3824-3826,3829-3834,3989,4242-4255,4608,4986,5119,5463;18,26=3240;18,28=84,185,437,939,1236-1241,1800,1829,1915-1916,2360,2585,2800,3020-3023,3572,3623,4257,4759,4980;18,34=3064,5381;18,46=3019;20,12=87,383-388,579,776-778,990-993,1188-1190,1195-1197,1202-1204,1222-1224,1230-1233,1262,1294,1506-1507,2176,2342,2795,2798,3239,3475,3540,3722,3854,3930,4404;20,14=771-774,1836,1988,4445-4449,4457-4459;20,20=19-22,50,52,57,117,166,168,175,205-208,211-212,216,235,268-271,321-322,332-336,343-349,354-355,359-360,363,381-382,391,438-478,641-643,647-649,703-706,714,858,918-919,951,1006-1070,1107-1119,1128,1152-1154,1173-1177,1184,1191,1198,1225,1257,1326,1408-1410,1414-1416,1462-1463,1512,1522-1527,1552,1791,1969,2020-2031,2072-2081,2092-2103,2124-2128,2135-2138,2149-2152,2227,2232-2233,2237-2241,2245-2247,2254-2256,2376-2416,2519,2521-2522,2527,2529,2531,2536-2537,2539-2541,2545,2548,2552,2554-2555,2560,2562,2565,2567,2569-2570,2575,2577,2580,2582,2586,2590-2606,2634-2640,2658-2668,2670-2672,2702-2737,2809-2810,2816-2817,2821,2823,2825,2827-2855,2864,2869-2879,2883-2885,3024-3028,3031-3032,3038-3042,3115-3116,3126-3128,3132-3134,3141-3143,3147-3152,3159-3161,3165-3170,3190,3199,3229-3233,3261,3354-3356,3385-3388,3467,3526-3530,3533-3535,3548,3550-3562,3597-3600,3611,3643,3651-3662,3708-3720,3821,3893,3895-3896,3898-3902,3911-3919,3931,3933-3935,3940,3944,3946-3947,3958,3960-3961,3966,3968,3971-3973,4039,4049,4092-4094,4145,4147-4149,4154,4158,4160-4161,4166,4168-4170,4175,4179,4181-4182,4187,4189-4191,4196,4200,4202-4203,4208,4210-4212,4217,4221,4223-4224,4262-4263,4276,4298,4300-4302,4306,4310,4312-4313,4317,4327-4340,4342,4355,4359-4362,4364,4376,4397-4398,4418-4420,4423,4466,4566,4568-4570,4575,4579,4581-4582,4587-4598,4655-4657,4662-4663,4778,4819-4820,4824-4827,4872,4880,4908-4909,4988,4993,5132,5148,5150-5152,5157,5161,5163-5164,5169,5171-5173,5178,5182,5184-5185,5190,5192-5194,5199,5203,5205-5206,5302-5304,5317-5321,5335,5358-5361,5364,5437,5511,5513,5542-5543,5548,5550-5552,5557,5561,5563-5564,5601,5603-5605,5610,5614,5616-5617,5629,5644,5667,5689,5691-5693,5698,5702,5704-5705,5712,5714-5716,5721,5725,5727-5728,5739,5741-5742,5746,5750,5752-5753,5756,5758-5759,5764,5766,5769,5771-5772,5777,5779-5780,5785,5787,5790,5792-5793,5798,5800-5801,5806,5808,5811,5813-5814,5819,5821-5822,5827,5829,5832,5834-5835,5840,5842-5843,5847-5848,5851,5853-5854,5858,5860-5861,5866,5868,5871,5873-5874,5879,5881-5882,5887-5888,5891-5893,5898,5900-5901,5906,5908,5911,5913-5914,5932,5934-5935,5940,5942,5945,5947-5948,5955,5957-5958,5963,5965,5968-5970,5975,5977-5978,5983,5985,5988,5990-5991,5998,6000-6001,6006,6008,6011,6013-6014,6021,6023-6024,6029,6031,6034,6036-6037,6044,6046-6047,6052,6054,6057,6059-6060,6067,6069-6070,6075,6077,6080,6082-6083,6090,6092-6093,6097,6099,6102,6104-6105,6111,6113-6114,6119,6121,6124,6126-6127,6174;20,22=158,193,223,275,1250-1252,3250-3252,3730-3731;20,24=150,532,554-555,1247,1253,4682,4702;20,26=1977-1986,1990,2863,3259;20,28=4367-4371,4379,4610-4613,4648-4651,4669-4671,4674-4677,4681,4683-4684;20,30=3202;20,40=3992;22,10=1293;22,14=43,544,556-557,560,1844,1958,2766-2767,3601,4271,5120,5334;22,16=88,4343-4344;22,18=3828;22,20=2280,2494,2609,2770,3468-3471,3883;22,22=49,111,225,353,357,487,982,1131-1132,1290,1578,1595,1787,1911-1912,1919-1920,2177,2266-2268,2425-2427,2625-2626,3109,3195,3212,3223-3224,3333-3334,3336-3337,3532,3644-3650,3750,3809-3812,4009,4011-4037,4071-4073,4282-4297,4400,4403,4411-4414,4614-4625,4989,5009,5041-5042,5092-5093,5275,5277-5278,5326,5537,5645;22,26=488;22,30=2496;22,32=1989,3536-3539,3977,3999,4054,4318,5345,5347,5598-5599,5655;24,8=285,492-493,665,748-749,761,785-786,821-823,948,1162,1165,1515,1583-1586,1797,1830,1866,1871,3228,3582,3588,3592,3924,3928,4730,4746,4750,4754,4823,4954,4978,5586,5627,5659,5661,5686,5737,6140-6141;24,14=3350;24,18=18,1178,1295,3084,3095-3096,3099,3102,3118-3119;24,20=3215-3222;24,22=219,1255,1265,4008;24,24=115,164,352,362,425,489-491,502,513,561-574,576,935-936,938,1071-1100,1248,1301,1303,1543-1545,1596-1610,1963-1968,2219-2221,2269,2276,2742,2998,3015-3016,3044,3062,3182,3184-3186,3235-3237,3262,3278-3332,3366,3370-3371,3389,3577,3628,3782,3796,3860,3869,4057,4077-4082,4237,4356-4358,4372,4421,4606,4668,4715,4762,4782,4956-4957,4979,4985,4990-4992,5006,5014-5040,5044,5075,5111-5112,5117-5118,5294,5344,5362,5465,5484-5485,5492,5499-5509,5534,5538-5541,5574-5582,5596,5637-5639,5669,6144-6146,6156-6159,6162-6163,6165-6169,6172,6175-6189,6193-6194;24,28=1,4,7,10,15-17,24,45-46,95,103-104,121-122,127,149,156,165,196,204,213,217,367,393-397,485,497,509-510,518-519,653-654,656-657,659-660,672,676,707-709,787,795,797-800,849-851,881-882,921-922,930,1158,1166-1167,1234,1266,1304-1306,1313,1320-1323,1327,1450,1613,1786,1827,1845,1860-1861,1864,1909,1917,1991,2289,2291-2296,2330,2341,2421-2422,2516-2517,2608,2745-2746,3013,3036-3037,3053,3097,3120-3124,3183,3481-3482,3484-3485,3487-3488,3490-3491,3493-3494,3496-3497,3499-3500,3502-3503,3505-3506,3508-3509,3511-3512,3514-3515,3517-3518,3520-3521,3612,3619-3620,3625,3781,4325,4442,4711,4821,5094-5097,5129,5283-5284,5295;24,30=3994;26,18=3795;26,20=32,398,638-640,677,827-830,917,995-998,1120,1144,1292,1397,1400,1403,1430,1449,1460,1510,1713-1718,1794,1816,1926,2248,2259,2532,2550,2583,2743,2824,3153-3155,3742,3749,3920,3948,3974,4162,4183,4204,4225,4314,4583,5165,5186,5207,5296,5565,5618,5706,5729,5773,5794,5815,5836,5875,5894,5915,5949,5971,5992,6015,6038,6061,6084,6106,6128;26,22=48,306,328,625-627,680-681,831,838,914,952,1142,1298,1528-1532,2230,2249-2250,2526,2544,2559,2574,2612-2620,2700,2748,2814,3125,3180-3181,3665-3706,3884-3887,3939,3950,3965,3976,3988,4153,4164,4174,4185,4195,4206,4216,4227,4265-4268,4574,4585,4712-4713,5156,5167,5177,5188,5198,5209,5556,5567,5609,5620,5697,5708,5720,5731,5745,5754,5763,5776,5784,5797,5805,5818,5826,5839,5846,5857,5865,5878,5886,5897,5905,5918,5939,5952,5962,5974,5982,5995,6005,6018,6028,6041,6051,6064,6074,6087,6118,6131;26,24=33,221,1551,3213,4131,5325;26,26=63,106-108,710-712,1812-1813,2055-2065,2141-2144,2224,2290,2297-2321,2450-2488,2525,2543,2558,2573,2652-2657,2813,3103-3104,3177-3179,3196,3894,3938,3964,4152,4173,4194,4215,4305,4393-4394,4401-4402,4573,5155,5176,5197,5555,5608,5696,5719,5744,5762,5783,5804,5825,5845,5864,5885,5904,5938,5961,5981,6004,6027,6050,6073,6096,6117;26,28=64,112-114,218,272,495-496,788,1157,1244,1256,1264,1296,1309,1802,2364-2365,2535,2551,2584,2621-2622,2749,3006,3014,3030,3051,3069,3249,3474,3476,3531,3779,4269-4270,4273,4281,4607,4758,4760,5005,5069,5114,5147,5456,5663-5664,6148-6149,6161,6164;26,30=2284-2287,2373-2375,3721,4007,5064,5107,5113,5126,5587,5628;26,36=909-910,940-945,4001,4744,5355;28,12=37,237,2862;28,14=35-36,525,635-637,673,716,811-815,916,1145,1220,1398,1401,1404,1461,1511,1795,1817,2172,2229,2251-2253,2534,2631-2633,2826,3156-3158,3909-3910,3949,3975,4163,4184,4205,4226,4315,4584,5166,5187,5208,5327,5566,5619,5707,5730,5775,5796,5817,5838,5856,5877,5896,5917,5951,5973,5994,6017,6040,6063,6086,6108,6130;28,20=224,238,644-646,754,839,842,848,864,867-879,920,1243,1274-1281,1288-1289,1470-1473,1719-1722,2066-2071,2104-2113,2139-2140,2231,2493,2520,2538,2553,2568,2588,2669,2801-2802,2811,2856-2857,3162-3164,3226,3362-3363,3372-3373,3578,3583,3585-3586,3589-3590,3734,3758,3863-3865,3897,3921-3922,3925-3926,3932,3959,4146,4167,4188,4209,4299,4567,5101,5149,5170,5191,5290,5385,5390,5549,5602,5690,5713,5740,5757,5778,5799,5820,5841,5859,5880,5899,5933,5956,5976,5999,6022,6045,6068,6091,6112;28,22=3198;28,24=54,128,405,407,1579,3200,4409;28,28=70,171,187,361,602,1133,1315,1331,3197,3270,3351,3364-3365,3545,3549,3617,3772,4319-4320,4382,4710,4829-4830,4910,5011-5012,5336-5343,5547;28,30=3996;28,32=4000,5354;28,34=4038;28,60=3029;30,10=160,162-163,220,389,801,1156,1259,1273,1297,1314,1325,2611,3012,4272,5526;30,28=3210;30,30=683,723-724,726,757,856,989,1360-1377,1417,1419-1428,1433-1443,1474-1502,1538-1542,1573-1577,1846-1850,1855-1856,1908,1960-1962,2114-2118,2214-2217,2281-2283,2442-2449,2489,2495,2497,2589,2699,2865-2867,2995,3055-3059,3061,3063,3065,3094,3106,3357-3359,3378,3543,3595-3596,3624,3827,3866-3868,4005,4056,4341,4346,4626-4639,4658-4661,4723-4729,4767,4783,4958,5085-5087,5108,5121-5124,5218-5274,5308-5310,5323,5382,5388-5389,5391,5453-5455,5483,5486-5491,5527-5531,5630-5636,5929,6190,6195;30,32=4004;30,34=4003;30,42=3991;32,20=5451;32,22=4410;32,30=2768-2769;32,32=280,756,3349,3352,4061,4788-4790,5276,5297,5332-5333,5466,5517,5687;34,12=934;34,30=3993,4055,4822,4874,4881,5000,5010;34,32=3995;34,34=1825,2273,2424,2771,3260,3367,3771,3823,4264,4444,4716,4785-4787;34,36=4002;36,22=514,4952;36,26=3353,4066-4067,4426-4429,4443,4450-4456,4467-4472,4745,4763,5125,5288,5510,5525,5597,5600,5640-5642,5662;36,28=3990;36,36=2776,2781,2786,3258,3466;36,38=3997,4006;36,40=3209,3998;38,6=281,986,3007-3008;38,10=157,1336,2272,2610,5495;40,18=486;40,20=266;40,26=1835;40,40=155,190,198-203,273-274,277,368,390,406,482-484,537,550,671,674-675,739-744,802,1123,1185-1186,1192-1193,1199-1200,1226-1228,1308,1444-1446,1826,1928,1930-1931,1947,2188,2331-2332,2623,2750,2880,3211,3377,3570,3764-3769,4062,4258-4259,4347-4348,5065,5535-5536,5670-5671,6155,6173;42,20=4060;42,42=3522-3525;44,14=96,1254,1319,1870;44,30=524,1221;44,44=186,859,946,4707;48,28=2343;50,14=534,679,964,3788,4703;50,18=6,98,197,434-436,481,506,533,578,779,905,1121,1155,1187,1194,1201,1229,1258,1260,1801,1910,1929,2223,2270,2624,2796-2797,3107,3483,3489,3495,3501,3507,3513,3519,4463,4953,5134;50,20=758-760,1946,3018,3546;54,20=3098;54,26=2774,2779,2784,3464;56,26=5460;60,26=1553,1782,1784;60,70=426"


def parse_legacy_sizes():
    out = {}
    for group in LEGACY_1458_SIZES.split(";"):
        if not group:
            continue
        wh, ids = group.split("=")
        w, h = (int(x) for x in wh.split(","))
        for tok in ids.split(","):
            if "-" in tok:
                a, b = tok.split("-")
                for i in range(int(a), int(b) + 1):
                    out[i] = (w, h)
            else:
                out[int(tok)] = (w, h)
    return out


# Display names `display_split` gets wrong (lowercase connectors, apostrophes,
# `Music Box (...)` labels, a few legacy misnames). Keyed by item id; only the
# fallback for rows with no en-US `ItemName.*` localization entry (A10-0079).
NAME_OVERRIDES = {
    111: "Band of Starpower",
    112: "Flower of Fire",
    162: "Ball O' Hurt",
    190: "Blade of Grass",
    357: "Bowl of Soup",
    389: "Dao of Pow",
    398: "Tinkerer's Workshop",
    399: "Cloud in a Balloon",
    414: "Mudstone Brick",
    497: "Neptune's Shell",
    509: "Red Wrench",
    520: "Soul of Light",
    521: "Soul of Night",
    567: "Music Box (Boss 1)",
    568: "Music Box (Jungle)",
    569: "Music Box (Corruption)",
    570: "Music Box (Underground Corruption)",
    571: "Music Box (The Hallow)",
    572: "Music Box (Boss 2)",
    573: "Music Box (Underground Hallow)",
    574: "Music Box (Boss 3)",
    575: "Soul of Flight",
    856: "Unicorn on a Stick",
    857: "Sandstorm in a Bottle",
    860: "Charm of Myths",
    866: "Pharaoh's Robe",
    869: "Tam O' Shanter",
    45: "War Axe of the Night",
    46: "Light's Bane",
    49: "Band of Regeneration",
    51: "Jester's Arrow",
    53: "Cloud in a Bottle",
    212: "Anklet of the Wind",
    213: "Staff of Regrowth",
    223: "Nature's Gift",
    244: "Plumber's Hat",
    245: "Plumber's Shirt",
    246: "Plumber's Pants",
    247: "Hero's Hat",
    248: "Hero's Shirt",
    249: "Hero's Pants",
    251: "Archaeologist's Hat",
    252: "Archaeologist's Jacket",
    253: "Archaeologist's Pants",
    273: "Night's Edge",
    325: "The Doctor's Shirt",
    326: "The Doctor's Pants",
    535: "Philosopher's Stone",
    547: "Soul of Fright",
    548: "Soul of Might",
    549: "Soul of Sight",
    562: "Music Box (Overworld Day)",
    563: "Music Box (Eerie)",
    564: "Music Box (Night)",
    565: "Music Box (Title)",
    566: "Music Box (Underground)",
    583: "1 Second Timer",
    584: "3 Second Timer",
    4366: "Eucalyptus Sap",
    585: "5 Second Timer",
    5147: "Wand of Frosting",
    5234: "Remnants of Devotion",
    5237: "Wings of Evil",
    5240: "Dread of the Red Sea",
    5241: "Do Not Eat the Vile Mushroom!",
    5243: "Moonman & Company",
    5244: "Sunshine of Israpony",
    5254: "Blessing from the Heavens",
    5255: "Love is in the Trash Slot",
    5257: "Hail to the King",
}


# ---------------------------------------------------------------------------
# ResetStats (Item.cs:41134-41241) — the stock defaults every row starts from
# ---------------------------------------------------------------------------

def stock_row():
    return {
        "type": 0,
        "crit": 0,
        "reuseDelay": 0,
        "placeStyle": 0,
        "buffTime": 0,
        "buffType": 0,
        "material": False,
        "mana": 0,
        "channel": False,
        "shootSpeed": 0.0,
        "ammo": 0,          # AmmoID.None (ItemID.cs:554)
        "useAmmo": 0,
        "autoReuse": False,
        "healMana": 0,
        "bodySlot": -1,
        "legSlot": -1,
        "headSlot": -1,
        "potion": False,
        "color": None,      # ResetStats Item.cs:41195 `color = default` (Color.Transparent)
        "consumable": False,
        "createTile": -1,
        "createWall": -1,
        "damage": -1,
        "defense": 0,
        "lifeRegen": 0,   # Item.cs:41182 stock
        "healLife": 0,
        "holdStyle": 0,
        "knockBack": 0.0,
        "maxStack": 9999,   # Item.CommonMaxStack (Item.cs:82)
        "rare": 0,
        "scale": 1.0,
        "shoot": 0,
        "stack": 1,
        "tileBoost": 0,
        "useStyle": 0,
        "useTime": 100,
        "useAnimation": 100,
        "value": 0,
        "useTurn": False,
        "bait": 0,
        "pick": 0,
        "axe": 0,
        "hammer": 0,
        "accessory": False,
        "melee": False,
        "ranged": False,
        "magic": False,
        "summon": False,
        "thrown": False,
        # ResetStats stock (Item.cs:41148-41176) — the sort fields.
        "questItem": False,
        "fishingPole": 0,
        "hairDye": -1,
        "makeNPC": 0,
        "dye": 0,
        "paint": 0,
        "paintCoating": 0,
        # ResetStats stock (Item.cs:41196 glowMask = -1) — the glow-sheet id.
        "glowMask": -1,
        "mech": False,
        "mountType": -1,
        "vanity": False,
        "width": 0,         # C# field defaults (not reset by ResetStats)
        "height": 0,
        # ResetStats sound stock (Item.cs:41217 UseSound = null, :41136
        # useSoundPitch = 0f). UseSound holds a SOUND_STYLES index or None.
        "UseSound": None,
        "useSoundPitch": 0.0,
        # The tooltip-lines-2 flags (W4-f28): ResetStats stock
        # (Item.cs:41141 hasVanityEffects=false, :41145 expert=false,
        # :41156 tileWand=-1, :41157 notAmmo=false,
        # :41198 chlorophyteExtractinatorConsumable=false).
        "expert": False,
        "hasVanityEffects": False,
        "tileWand": -1,
        "notAmmo": False,
        "chlorophyteExtractinatorConsumable": False,
        # G3 — the provisioned behaviour / equipment columns. Each value is the
        # C# instance-field default or the `ResetStats` stock line cited here
        # (Item.cs:41134-41238; `stringColor` is never reset, so its C# field
        # default 0 stands). sbyte-backed slots are stored as i16.
        "noMelee": False,          # :41180
        "noUseGraphic": False,     # :41181
        "noWet": False,            # :41175
        "shootsEveryUse": False,   # :41238
        "flame": False,            # :41163
        "sentry": False,           # :41140
        "DD2Summon": False,        # :41142
        "cartTrack": False,        # :41173
        "expertOnly": False,       # :41147
        "isAShopItem": False,      # :41146
        "buy": False,              # :41222
        "alpha": 0,                # :41184
        "voiceSlot": 0,            # :41235 (sbyte)
        "bonusTagDamage": 0,       # :41160
        "armorPenetration": 0,     # :41161
        "manaIncrease": 0,         # :41179
        "stringColor": 0,          # C# int field default
        "handOnSlot": -1,          # :41223 (sbyte)
        "handOffSlot": -1,         # :41224 (sbyte)
        "backSlot": -1,            # :41225 (sbyte)
        "frontSlot": -1,           # :41226 (sbyte)
        "shoeSlot": -1,            # :41227 (sbyte)
        "waistSlot": -1,           # :41228 (sbyte)
        "wingSlot": -1,            # :41229 (sbyte)
        "shieldSlot": -1,          # :41230 (sbyte)
        "neckSlot": -1,            # :41231 (sbyte)
        "faceSlot": -1,            # :41232 (sbyte)
        "balloonSlot": -1,         # :41233 (sbyte)
        "beardSlot": -1,           # :41234 (sbyte)
    }


# ---------------------------------------------------------------------------
# Method routing (dispatcher Item.cs:40879-40902)
# ---------------------------------------------------------------------------

METHOD_SPANS = [
    ("SetDefaults1", "private void SetDefaults1(int type)"),
    ("SetDefaults2", "private void SetDefaults2(int type)"),
    ("SetDefaults3", "private void SetDefaults3(int type)"),
    ("SetDefaults4", "private void SetDefaults4(int type)"),
    ("SetDefaults5", "private void SetDefaults5(int type)"),
    ("SetFoodDefaults", "private void SetFoodDefaults(int type)"),
]


def route_method(item_id, is_food):
    """The dispatcher's routing chain (Item.cs:40875-40902)."""
    if item_id == 0:
        return None  # stack = 0 only; SetDefaults1(0) has no case
    if is_food:
        return "SetFoodDefaults"
    if item_id <= 1000:
        return "SetDefaults1"
    if item_id <= 2001:
        return "SetDefaults2"
    if item_id <= 3000:
        return "SetDefaults3"
    if item_id <= 3989:
        return "SetDefaults4"
    return "SetDefaults5"


def run_method(blocks, item_id, ctx, src):
    """Execute the routed method's top-level blocks for one id.

    Pseudocode (run one item through a SetDefaultsN/SetFoodDefaults body):
        for each top-level block, in source order (a `return` anywhere stops
        the whole method — C# exits the function):
            switch block: run the id's case body, else the default body;
            a `break` ends the case (cleared before the next block)
            if-range block: evaluate the condition, run the taken branch
    """
    for block in blocks:
        if ctx.returned:
            return
        kind = block[0]
        if kind == "switch":
            _, line, cmap, default = block
            # W4-g35: the top-level switch dispatches on the CURRENT `type`
            # parameter — the sdcall's argument inside a nested call
            # (ctx.switch_subject), else the method argument. Using the
            # outer item_id re-ran the CALLER's case inside the nested
            # SetDefaults3(2774) (the 2779 overrides were overwritten).
            subject = getattr(ctx, "switch_subject", None)
            if subject is None:
                subject = item_id
            body = cmap[subject] if subject in cmap else default
            if body:
                exec_stmts(body, ctx, subject, src, cmap, in_switch=True)
            if ctx.brk:
                ctx.brk = False
        elif kind == "if":
            _, line, cond, body, else_body = block
            subject = getattr(ctx, "switch_subject", None)
            if subject is None:
                subject = item_id
            if eval_cond(cond, ctx.env(subject), src, line):
                exec_stmts(body, ctx, subject, src)
            elif else_body:
                exec_stmts(else_body, ctx, subject, src)
            if ctx.brk:
                fail(src, line, "break escaped a top-level if-range")
        else:
            # `return;` between top-level switches (SD4, Item.cs:31270) and any
            # other leaf statement — delegate to the statement executor.
            exec_stmts([block], ctx, item_id, src)


# Pseudocode (build_rows — the whole dispatcher, Item.cs:40853-41116, per id):
#     row ← stock defaults (ResetStats)
#     row.material ← IsAMaterial[id]                      (:40874, placeholder pass)
#     if id == 0: row.stack ← 0                           (:40875-40878)
#     route: id==0 → nothing; IsFood → SetFoodDefaults;   (:40879-40902)
#            else SetDefaults1..5 by range — run the case body
#     run the epilogue statements                          (:40903-41115)
#       (the 1803-1807 redirect copies the already-final row of 1533+id-1803
#        in place, so later epilogue steps see the redirected state)
#     if Deprecated[id]: row ← row 0's data (TurnToAir ⇒ SetDefaults(0))
def build_rows(parsed, tables, ids, prices, is_food, names):
    rows = []
    all_variants = []
    deviations = []
    material_written = []
    redirects = []       # (mould id 1803-1807, key id 1533-1537), G3-8
    seed_overrides = []  # (id, field, factor, line) from Main.infectedSeed, G3-7
    player_colors = []   # (id, PlayerColorSource variant) for the live colour rows
    epilogue = parsed["epilogue"]
    for item_id in range(ITEM_COUNT):
        ctx = Ctx(ids, prices, tables)
        ctx.methods = parsed
        ctx.row = stock_row()
        ctx.row["type"] = item_id
        if item_id == 0:
            # dispatcher `if (this.type == 0) this.stack = 0;` (Item.cs:40875-40878)
            ctx.row["stack"] = 0
        method = route_method(item_id, item_id in is_food)
        if method:
            run_method(parsed[method], item_id, ctx, "Item.cs")
        ctx.returned = False
        exec_stmts(epilogue, ctx, item_id, "Item.cs")
        if ctx.redirect_to is not None:
            if ctx.redirect_to >= len(rows):
                fail("Item.cs", 48919, "redirect target %d not built yet" % ctx.redirect_to)
            ctx.row = dict(rows[ctx.redirect_to])
            redirects.append((item_id, ctx.redirect_to))
        elif ctx.row.get("type", item_id) != item_id:
            # case-body `this.type = N` re-point (Item.cs:3747-3749:
            # `case 226: case 227: this.type = 227;`).
            redirects.append((item_id, ctx.row["type"]))
        if ctx.deprecated_hit:
            ctx.row = dict(rows[0])
        # no field recorded in a Variant branch may be written again later for
        # this id — the recorded absolute values must stay exact (C# applies the
        # branch mid-case and later writes would win for base AND variant alike)
        for (_vid, _variant, ops, _kind, line, log_pos) in ctx.variant_rows:
            later = set(ctx.write_log[log_pos:])
            for (_op, field, _value) in ops:
                if field in later:
                    fail("Item.cs", line,
                         "field %s of a Variant branch is written later for id %d"
                         % (field, item_id))
        # `name` rides on the row so redirect copies keep the source item's name
        # and deprecated (TurnToAir) copies keep "None" (id 0's name). A
        # post-SetDefaults `type` re-point (226 -> 227, Item.cs:3747-3749) takes
        # the target id's name: C# `Item.Name` is `Lang.GetItemNameValue(type)`.
        ctx.row.setdefault("name", names[ctx.row.get("type", item_id)])
        if ctx.player_color is not None:
            player_colors.append((item_id, ctx.player_color))
        rows.append(ctx.row)
        all_variants.extend(ctx.variant_rows)
        deviations.extend(ctx.deviation_sites)
        material_written.append(ctx.material_written)
        seed_overrides.extend(ctx.seed_overrides)
    if not tables["deprecated"].isdisjoint(range(1803, 1808)):
        fail("Item.cs", 48922, "a redirected id is deprecated")
    # pinned 1.4.5.8 `width`/`height` (see LEGACY_1458_SIZES) — applied last so
    # the table is the single source for the legacy fallback columns.
    for item_id, (w, h) in parse_legacy_sizes().items():
        rows[item_id]["width"] = w
        rows[item_id]["height"] = h
    return rows, all_variants, deviations, material_written, redirects, seed_overrides, player_colors


# ---------------------------------------------------------------------------
# ItemID.Sets.IsAMaterial — runtime-filled from the recipe database
# (Recipe.cs:15205-15239 UpdateWhichItemsAreMaterials)
# ---------------------------------------------------------------------------

def parse_recipe_groups(recipe_lines):
    """`RecipeGroups.NAME = new RecipeGroup(key, ids...).Register();`
    (Recipe.cs SetupRecipeGroups, :497-533) → {name: [member ids]}."""
    groups = {}
    pat = re.compile(r"RecipeGroups\.(\w+) = new RecipeGroup\([^;]*?\);")
    for i, line in enumerate(recipe_lines):
        m = pat.search(line)
        if m:
            ids = [int(x) for x in re.findall(r"(?<![\w.])(\d+)", line.split("RecipeGroup(")[1])]
            groups[m.group(1)] = ids
    if len(groups) < 30:
        fail("Recipe.cs", 497, "expected ~37 recipe groups, got %d" % len(groups))
    return groups


def scan_recipes(recipe_lines, groups, full_ids, texture_copy_load):
    """Linear scan of `SetupRecipes` (Recipe.cs:604-15160, no conditional guards).

    Pseudocode (collect recipe ingredients for the material set):
        walk the lines with a brace-depth stack:
            `for (int V = A; V <= B; V++)` → remember the loop var and its
                range; drop it when the depth rises above its body
            `int[,] NAME = ... { {a, b}, ... }` → remember the rows
            `NAME = EXPR;` / `int NAME = EXPR;` → locals (int arithmetic)
            `requiredItem[N].SetDefaults(ARG);` → resolve ARG (literal, ItemID
                const, local, loop-var expression, array column, or
                TextureCopyLoad values) — each id is an ingredient
            `SetIngredients(a, b, ...);` → (id, stack) pairs: each even arg is
                an ingredient of requiredItem[slot] (`Recipe.cs:16696-16712`)
            `RequireGroup(RecipeGroups.X);` → all group members are ingredients
            `createItem.SetDefaults(ARG);` → remember the crafted id
            `AddRecipe();` → close the recipe (create, [ingredients])
            anything else mentioning requiredItem/createItem/RequireGroup → fail
        returns (direct ids, used-group members,
                [(create, [ingredients], [requiredItem[0] candidates], slot count)])
        The last two fields let `reverse_recipe_materials` (Recipe.cs:16648-16694)
        see whether `requiredItem[1]` stayed air (single-ingredient recipe) and
        whether `requiredItem[0].createWall == -1`; loop-expanded candidates all
        describe the same slot.
    """
    direct = set()
    used_group_members = set()
    recipes = []
    locals_ = {}
    loops = []   # (var, lo, hi_inclusive, depth_at_for)
    arrays = {}  # name -> list of row tuples
    collecting = None  # name of a multi-line int[,] being collected
    depth = 0
    cur_create = [0]
    cur_ings = [None]  # boxed list so inner helpers can reset it
    cur_first = [None]  # boxed requiredItem[0] candidates of the open recipe
    cur_slots = [0]     # requiredItem slots filled by the open recipe

    def resolve(arg, line):
        arg = arg.strip()
        if re.match(r"^\d+$", arg):
            return [int(arg)]
        if arg.startswith("ItemID.Sets.TextureCopyLoad["):
            # C# indexes the table per loop iteration (Recipe.cs:6524-6527:
            # `for (int i = 3665; i <= 3704; i++) requiredItem[0].SetDefaults(
            # ItemID.Sets.TextureCopyLoad[i])`): expand over the active loop
            # range, not the whole table (keys 3705/3706 map to 3665, which the
            # loop never reads - returning every value fabricated 3665 as an
            # ingredient).
            m_tcl = re.match(r"ItemID\.Sets\.TextureCopyLoad\[(\w+)\]$", arg)
            if m_tcl:
                rng = next((l for l in loops if l[0] == m_tcl.group(1)), None)
                if rng is not None:
                    return [texture_copy_load[v] for v in range(rng[1], rng[2] + 1)
                            if v in texture_copy_load]
            return list(texture_copy_load.values())
        if arg.startswith("ItemID."):
            name = arg[len("ItemID."):]
            if name not in full_ids["ItemID"]:
                fail("Recipe.cs", line, "unknown ItemID const " + name)
            return [full_ids["ItemID"][name]]
        if arg in locals_:
            return [locals_[arg]]
        m = re.match(r"(\w+)\[\w+, (\d+)\]$", arg)
        if m and m.group(1) in arrays:
            col = int(m.group(2))
            return [row[col] for row in arrays[m.group(1)]]
        # loop-var arithmetic: expand over every active loop range
        active = [l for l in loops]
        names = set(re.findall(r"\b(\w+)\b", arg)) & {l[0] for l in active}
        if len(names) == 1:
            var = names.pop()
            rng = next(l for l in active if l[0] == var)
            out = []
            for v in range(rng[1], rng[2] + 1):
                env = dict(locals_)
                env[var] = v
                out.append(eval_expr(arg, {"ids": full_ids,
                                            "prices": {}, "row": {}, "locals": env,
                                            "loopvars": {}, "type": 0},
                                      "Recipe.cs", line))
            return out
        fail("Recipe.cs", line, "cannot resolve ingredient argument: " + arg)

    for i, raw in enumerate(recipe_lines):
        line = i + 1
        s = raw.strip()
        depth += raw.count("{") - raw.count("}")
        while loops and depth < loops[-1][3]:
            loops.pop()
        if not s or s.startswith("//") or s in ("{", "}"):
            continue
        m = re.match(r"for \(int (\w+) = (\d+); \1 (<=|<) (\d+); \1\+\+\)", s)
        if m:
            hi = int(m.group(4)) if m.group(3) == "<=" else int(m.group(4)) - 1
            loops.append((m.group(1), int(m.group(2)), hi, depth))
            continue
        m = re.match(r"(?:int\[,\] )?(\w+) = new int\[\d+, 2\]\s*\{(.*)\};", s)
        if m and re.search(r"\{\s*\d+\s*,\s*\d+\s*\}", s):
            # single-line rows (`int[,] name = new int[n, 2] { {a, b}, ... };`)
            rows_ = re.findall(r"\{\s*(\d+)\s*,\s*(\d+)\s*\}", s)
            arrays[m.group(1)] = [(int(a), int(b)) for a, b in rows_]
            collecting = None
            continue
        m = re.match(r"(?:int\[,\] )?(\w+) = new int\[\d+, 2\]\s*(?:\{)?$", s)
        if m:
            # multi-line rows (Recipe.cs:6533: `int[,] array = new int[36, 2]`,
            # a bare `{`, then `{ a, b },` lines until `};`)
            collecting = m.group(1)
            arrays[collecting] = []
            continue
        if collecting is not None:
            if s == "{":
                continue
            for a, b in re.findall(r"\{\s*(\d+)\s*,\s*(\d+)\s*\}", s):
                arrays[collecting].append((int(a), int(b)))
            if s.rstrip().endswith("};"):
                collecting = None
            continue
        m = re.match(r"(?:int )?(\w+) = ([^;]+);", s)
        if m and not s.startswith("Recipe") and "SetDefaults" not in s and "(" not in m.group(2):
            try:
                locals_[m.group(1)] = eval_expr(m.group(2), {
                    "ids": full_ids, "prices": {}, "row": {},
                    "locals": dict(locals_), "loopvars": {l[0]: l[1] for l in loops},
                    "type": 0}, "Recipe.cs", line)
            except SystemExit:
                pass  # not a simple int local — ignored (stacks of arrays etc.)
            continue
        m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?requiredItem\[(\d+)\]\.SetDefaults\((.*)\);", s)
        if m:
            slot = int(m.group(1))
            items = resolve(m.group(2), line)
            cur_slots[0] = max(cur_slots[0], slot + 1)
            if slot == 0:
                cur_first[0] = (cur_first[0] or []) + [item for item in items if item > 0]
            for item in items:
                if item > 0:
                    direct.add(item)
                    cur_ings[0] = (cur_ings[0] or []) + [item]
            continue
        m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?SetIngredients\((.*)\);", s)
        if m:
            # 1-arg call = (id, 1); otherwise (id, stack) pairs (Recipe.cs:16696-16712)
            parts = [p.strip() for p in m.group(1).split(",")]
            if len(parts) == 1:
                items, n_slots = resolve(parts[0], line), 1
            else:
                if len(parts) % 2:
                    fail("Recipe.cs", line, "odd SetIngredients argument count: " + s[:100])
                items, n_slots = [], len(parts) // 2
                for k in range(0, len(parts), 2):
                    items.extend(resolve(parts[k], line))
            cur_slots[0] = max(cur_slots[0], n_slots)
            if not cur_first[0]:
                cur_first[0] = [item for item in items if item > 0]
            for item in items:
                if item > 0:
                    direct.add(item)
                    cur_ings[0] = (cur_ings[0] or []) + [item]
            continue
        m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?RequireGroup\(RecipeGroups\.(\w+)\);", s)
        if m:
            if m.group(1) not in groups:
                fail("Recipe.cs", line, "unknown recipe group " + m.group(1))
            used_group_members.update(groups[m.group(1)])
            cur_ings[0] = (cur_ings[0] or []) + list(groups[m.group(1)])
            continue
        m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?createItem\.SetDefaults\((.*)\);", s)
        if m:
            ids = resolve(m.group(1), line)
            cur_create[0] = ids[0] if ids else 0
            continue
        if re.match(r"(?:Recipe\.)?AddRecipe\(\);", s):
            recipes.append((cur_create[0], cur_ings[0] or [], cur_first[0] or [], cur_slots[0]))
            cur_create[0] = 0
            cur_ings[0] = None
            cur_first[0] = None
            cur_slots[0] = 0
            continue
        # field tweaks on the recipe's items (`createItem.stack = 3;`,
        # Recipe.cs SetupRecipes) do not change which ids are ingredients
        m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?(?:createItem|requiredItem\[\d+\])\.\w+ = ", s)
        if m:
            continue
        if re.search(r"requiredItem|createItem|RequireGroup|AddIngredient", s):
            fail("Recipe.cs", line, "unrecognized recipe line: " + s[:100])
    return direct, used_group_members, recipes


def parse_set_ingredients(recipe_lines):
    """Ids passed to `Recipe.currentRecipe.SetIngredients(...)`.

    `SetIngredients(params int[] ingredients)` (`Recipe.cs:16696-16712`) writes
    an `(id, stack)` pair per two arguments into `requiredItem[]`, and
    `UpdateWhichItemsAreMaterials` (`Recipe.cs:15205-15239`) then marks every
    such id `ItemID.Sets.IsAMaterial`. Calls live inline in `SetupRecipes` and
    in the furniture helpers it invokes (`AddSolarFurniture` ..
    `AddStandardFurnitureSetRecipes`, `Recipe.cs:15260-16671`), so scan the
    whole file. `int num = N;` locals and the `primaryMaterial` parameter of
    `AddStandardFurnitureSetRecipes` are resolved from their definitions / call
    sites; anything else is a hard failure so a source change cannot silently
    drop an ingredient.
    """
    # method header -> parameter names, for the parameterised furniture helper
    params = {}
    for m in re.finditer(r"\t(?:public|private|internal) static \S+ (\w+)\(([^)]*)\)",
                         "\n".join(recipe_lines)):
        names = []
        for p in m.group(2).split(","):
            pm = re.search(r"(\w+)\s*$", p.strip())
            names.append(pm.group(1) if pm else "")
        params[m.group(1)] = names
    # numeric argument at each call site, keyed by (method, parameter name)
    param_vals = {}
    for m in re.finditer(r"(?:Recipe\.)?(\w+)\(([^;()]*)\);", "\n".join(recipe_lines)):
        name = m.group(1)
        if name not in params:
            continue
        for pname, arg in zip(params[name], [a.strip() for a in m.group(2).split(",")]):
            if re.match(r"^\d+$", arg):
                param_vals.setdefault((name, pname), set()).add(int(arg))

    ids = set()
    cur = None
    locals_ = {}
    for i, raw in enumerate(recipe_lines):
        s = raw.strip()
        m = re.match(r"\t(?:public|private|internal) static \S+ (\w+)\(", raw)
        if m:
            cur = m.group(1)
            locals_ = {}
            continue
        m = re.match(r"int (\w+) = (\d+);$", s)
        if m:
            locals_[m.group(1)] = int(m.group(2))
            continue
        m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?SetIngredients\((.*)\);$", s)
        if not m:
            continue
        for k, a in enumerate([p.strip() for p in m.group(1).split(",")]):
            if k % 2:  # the stack half of the (id, stack) pair
                continue
            if re.match(r"^\d+$", a):
                ids.add(int(a))
            elif a in locals_:
                ids.add(locals_[a])
            elif cur and a in (params.get(cur) or []):
                vals = param_vals.get((cur, a))
                if not vals:
                    fail("Recipe.cs", i + 1, "no call-site value for %s.%s" % (cur, a))
                ids.update(vals)
            else:
                fail("Recipe.cs", i + 1, "cannot resolve SetIngredients id: " + a)
    return ids


def parse_platform_tiles():
    """`TileID.Sets.Platforms = Factory.CreateBoolSet(...)` (`TileID.cs`)."""
    text = "\n".join(read_lines(TILEID_CS))
    m = re.search(r"Platforms\s*=\s*Factory\.CreateBoolSet\(([^)]*)\)", text)
    if not m:
        fail("TileID.cs", 1, "TileID.Sets.Platforms not found")
    return {int(x) for x in m.group(1).split(",")}


def parse_helper_recipes(recipe_lines, call_lo, helper_lo, helper_hi):
    """Recipes added by the helper methods `SetupRecipes` calls
    (`AddSolarFurniture` .. `AddStandardFurnitureSetRecipes`,
    Recipe.cs:15260-16645): `createItem.SetDefaults(N)` + `SetIngredients(...)`
    pairs + `AddRecipe()`.

    Returns [(create, [ingredients], [requiredItem[0] candidates], slot count)]
    like `scan_recipes` (the `[ingredients]` slot is unused here). Parameterised helpers (`AddStandardFurnitureSetRecipes`,
    `AddCritterStatueRecipe`) are instantiated once per numeric call site
    (`call_lo` = SetupRecipes header, so the statue helper calls inside
    SetupRecipes are bound too). An unresolved create id is skipped: none of
    those is a wall/platform item (`A10-0018` only needs those).
    """
    methods = {}  # name -> [header index, body end index, params]
    cur = None
    for i in range(helper_lo, helper_hi):
        m = re.match(r"\t(?:public|private|internal) static [\w\[\]<>]+ (\w+)\(([^)]*)\)",
                     recipe_lines[i])
        if m:
            params = []
            for p in m.group(2).split(","):
                p = p.strip()
                if not p:
                    continue
                pm = re.search(r"(\w+)\s*(=.*)?$", p)
                params.append(pm.group(1) if pm else p)
            cur = m.group(1)
            methods[cur] = [i, None, params]
            continue
        if cur is None or methods[cur][1] is not None or recipe_lines[i].rstrip() != "\t}":
            continue
        depth = 0
        opened = False
        for j in range(methods[cur][0], helper_hi):
            if "{" in recipe_lines[j]:
                opened = True
            depth += recipe_lines[j].count("{") - recipe_lines[j].count("}")
            if opened and depth == 0:
                methods[cur][1] = j + 1
                break
    if any(v[1] is None for v in methods.values()):
        fail("Recipe.cs", helper_lo + 1, "unterminated recipe helper: %s"
             % sorted(k for k, v in methods.items() if v[1] is None))

    # numeric call-site bindings for the parameterised helpers
    calls = {}
    for i in range(call_lo, helper_hi):
        for m in re.finditer(r"(?<![\w.])(\w+)\(([^;()]*)\);", recipe_lines[i]):
            if m.group(1) in methods and methods[m.group(1)][2]:
                calls.setdefault(m.group(1), []).append(m.group(2))

    def parse_method(name, bindings):
        start, end, _params = methods[name]
        locals_ = {}
        create = None
        pairs = None
        out = []

        def value(arg):
            arg = arg.strip()
            if re.fullmatch(r"\d+", arg):
                return int(arg)
            if arg in locals_:
                return locals_[arg]
            return bindings.get(arg)

        for i in range(start + 1, end - 1):
            s = recipe_lines[i].strip()
            m = re.match(r"int (\w+) = (\d+);$", s)
            if m:
                locals_[m.group(1)] = int(m.group(2))
                continue
            m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?createItem\.SetDefaults\((\w+)\);", s)
            if m:
                create = value(m.group(1))
                pairs = None
                continue
            m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?SetIngredients\((.*)\);", s)
            if m:
                parts = [p.strip() for p in m.group(1).split(",")]
                if len(parts) % 2:
                    fail("Recipe.cs", i + 1, "odd SetIngredients argument count: " + s[:100])
                pairs = (pairs or []) + [value(parts[k]) for k in range(0, len(parts), 2)]
                continue
            if "RequireGroup" in s and s.endswith(");"):
                continue  # does not occupy a requiredItem slot (:143-153)
            if re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?AddRecipe\(\);", s):
                if create is not None:
                    first = [x for x in (pairs or [])[:1] if x is not None]
                    out.append((create, [], first, len(pairs or [])))
                create = None
                pairs = None
        return out

    recipes = []
    for name, (_start, _end, params) in methods.items():
        if not params:
            recipes.extend(parse_method(name, {}))
            continue
        for argstr in calls.get(name, []):
            bindings = {}
            for p, a in zip(params, [a.strip() for a in argstr.split(",")]):
                if re.fullmatch(r"\d+", a):
                    bindings[p] = int(a)
            recipes.extend(parse_method(name, bindings))
    return recipes


def reverse_recipe_materials(recipes, rows, platforms):
    """IsAMaterial ids added by the reverse-recipe passes
    (`Recipe.cs:16648-16694`, called at `:15148-15149` before
    `UpdateWhichItemsAreMaterials` `:15205-15239`; A10-0018).

    Each synthetic reverse recipe takes the original `createItem.type` as its
    `requiredItem[0]` (`:16657` / `:16681`), so the crafted wall / platform
    becomes a material id (`:15224`). Both passes take `num = numRecipes` when
    they start; the wall pass runs first and the platform pass sees the wall
    reverses it inserted, so that list is extended the same way here.
    """
    def create_wall(i):
        return rows[i].get("createWall", -1) if 0 <= i < len(rows) else -1

    def create_tile(i):
        return rows[i].get("createTile", -1) if 0 <= i < len(rows) else -1

    added = set()
    after_wall = []
    for create, _ings, first, slots in recipes:
        after_wall.append((create, first, slots))
        # CreateReverseWallRecipes (:16677): createWall > 0, requiredItem[1]
        # air, requiredItem[0].createWall == -1
        if slots == 1 and create_wall(create) > 0:
            for ing in first:
                if create_wall(ing) == -1:
                    added.add(create)
                    after_wall.append((ing, [create], 1))  # the reverse wall recipe
    for create, _first, slots in after_wall:
        # CreateReversePlatformRecipes (:16653): createTile >= 0 in
        # TileID.Sets.Platforms, requiredItem[1] air
        if slots == 1 and create_tile(create) >= 0 and create_tile(create) in platforms:
            added.add(create)
    return added


def compute_material(rows, itemid_text, ids):
    """The full IsAMaterial set (Recipe.cs:15205-15239 semantics)."""
    recipe_lines = read_lines(RECIPE_CS)
    groups = parse_recipe_groups(recipe_lines)
    texture_copy_load = parse_int_set_map(itemid_text, "Sets.TextureCopyLoad", "ItemID.cs")
    # scan ONLY the SetupRecipes body (Recipe.cs:604-15160) — the whole file
    # would feed class field declarations into the statement scan.
    lo, hi = find_method_span(recipe_lines, "public static void SetupRecipes()", "Recipe.cs")
    direct, group_members, recipes = scan_recipes(
        recipe_lines[lo + 1:hi - 1], groups, ids, texture_copy_load)
    # The helper methods SetupRecipes calls (Recipe.cs:15260-16645) add more
    # recipes; they go through the same reverse passes (A10-0018).
    r_lo, _r_hi = find_method_span(
        recipe_lines, "private static void CreateReversePlatformRecipes()", "Recipe.cs")
    recipes = recipes + parse_helper_recipes(recipe_lines, lo, hi, r_lo)
    # Recipe.cs:15205-15239 marks ONLY recipe requiredItem ids (including
    # Recipe.SetIngredients pair-writes) and members of the RecipeGroups such
    # recipes use; a plain crafted result (createItem) never becomes a
    # material — except via the reverse wall/platform recipes, whose
    # requiredItem[0] IS the original createItem (:16657/:16681; A10-0018).
    material = direct | group_members | parse_set_ingredients(recipe_lines)
    material |= reverse_recipe_materials(recipes, rows, parse_platform_tiles())
    return material


# ---------------------------------------------------------------------------
# ItemVariants (GameContent/Items/ItemVariants.cs:109-146)
# ---------------------------------------------------------------------------

def parse_variant_registrations():
    """`AddVariant(id, XVariant, YCondition)` (:122-146) → [(id, variant, condition)].

    1.4.6.2 emits the calls (and the enum-ish names) without the `ItemVariants.`
    qualifier.
    """
    lines = read_lines(ITEMVARIANTS_CS)
    out = []
    pat = re.compile(r"(?:ItemVariants\.)?AddVariant\((\d+),\s*(?:ItemVariants\.)?(\w+)Variant,"
                     r"\s*(?:ItemVariants\.)?(\w+)\)")
    for i, line in enumerate(lines):
        m = pat.search(line)
        if m:
            out.append((int(m.group(1)), m.group(2), m.group(3)))
    if len(out) != 25:
        fail("ItemVariants.cs", 1, "expected 25 AddVariant registrations, got %d" % len(out))
    return out


def parse_net_defaults(item_lines):
    """netDefaults (Item.cs: `public void netDefaults(int type)`): case -N → SetDefaults(M)."""
    lo, hi = find_method_span(item_lines, "public void netDefaults(int type)", "Item.cs")
    span = "\n".join(item_lines[lo + 1:hi - 1])
    pairs = re.findall(r"case (-\d+):\s*\n\s*(?:this\.)?SetDefaults\((\d+)\);", span)
    out = sorted({(int(a), int(b)) for a, b in pairs})
    if len(out) != 48:
        fail("Item.cs", lo + 1, "expected 48 netDefaults cases, got %d" % len(out))
    return out


def parse_on_created(item_lines):
    """OnCreated (`public void OnCreated(ItemCreationContext context)`): 5437 → 5358."""
    lo, hi = find_method_span(item_lines, "public void OnCreated(ItemCreationContext context)",
                              "Item.cs")
    span = "\n".join(item_lines[lo + 1:hi - 1])
    pairs = re.findall(r"(?:this\.)?type == (\d+)\)\s*\{\s*(?:this\.)?SetDefaults\((\d+)\);", span)
    out = sorted({(int(a), int(b)) for a, b in pairs})
    if out != [(5437, 5358)]:
        fail("Item.cs", lo + 1, "unexpected OnCreated table: %s" % out)
    return out


def parse_projhook_set():
    """Projectile ids whose SetDefaults assigns `aiStyle = 7` — Main.cs:6612-6624
    sets Main.projHook[i] for exactly those (aiStyle 7 = grapple).

    The 20 assignment sites sit in `if`/`else if` bodies that are not always a
    single id: C# groups them as `this.type == 73 || this.type == 74`,
    `this.type >= 230 && this.type <= 235`, `this.type >= 486 && this.type <= 489`
    and `this.type >= 646 && this.type <= 649`. Expand the enclosing condition
    instead of remembering the last single-id header (that credited 645 and
    dropped 646-649, and also the 73/74, 230-235 and 486-488 ids)."""
    lines = read_lines(PROJECTILE_CS)
    span_lo, span_hi = find_method_span(lines, "public void SetDefaults(int Type)", "Projectile.cs")
    ids = set()
    sites = 0
    for i in range(span_lo, span_hi):
        if lines[i].strip() not in ("this.aiStyle = 7;", "aiStyle = 7;"):
            continue
        sites += 1
        indent = len(lines[i]) - len(lines[i].lstrip("\t"))
        cond = None
        for j in range(i - 1, span_lo - 1, -1):
            s = lines[j].strip()
            j_indent = len(lines[j]) - len(lines[j].lstrip("\t"))
            if s and j_indent < indent and re.match(r"(?:else )?if \(", s):
                cond = s
                break
        if cond is None:
            fail("Projectile.cs", i + 1, "aiStyle = 7 without an enclosing if")
        found = [int(n) for n in re.findall(r"(?:this\.)?type == (\d+)", cond)]
        for lo, hi in re.findall(r"(?:this\.)?type >= (\d+) && (?:this\.)?type <= (\d+)", cond):
            found.extend(range(int(lo), int(hi) + 1))
        if not found:
            fail("Projectile.cs", i + 1, "unrecognized projHook condition: " + cond)
        ids.update(found)
    if sites != 20:
        fail("Projectile.cs", span_lo + 1, "expected 20 aiStyle = 7 sites, got %d" % sites)
    return ids


def parse_dye_shader_ids():
    """Replay `DyeInitializer.Load` (`DyeInitializer.cs:487-492`) to reproduce
    the item-id → shader-id maps that `GameShaders.Armor/Hair.GetShaderIdFrom-
    ItemId` consult (`ArmorShaderDataSet.cs:54-61`, `HairShaderDataSet.cs:57-64`).
    A shader id is the `BindShader` registration counter (`ArmorShaderDataSet.cs:
    14-19`), so control-flow order matters (legacy hair dyes register before 3259).
    Returns (armor_map, hair_map) with 1-based shader ids."""
    lines = read_lines(DYE_INIT_CS)
    methods = {}
    for i, line in enumerate(lines):
        m = re.match(r"\s*(?:public|private) static void (\w+)\(", line)
        if not m:
            continue
        depth = 0
        started = False
        j = i
        while j < len(lines):
            depth += lines[j].count("{") - lines[j].count("}")
            if "{" in lines[j]:
                started = True
            if started and depth == 0:
                break
            j += 1
        methods[m.group(1)] = (i, j + 1)
    armor = []
    hair = []

    def run(fname, guard):
        if fname in guard:
            fail("DyeInitializer.cs", methods[fname][0] + 1, "recursive dye loader " + fname)
        lo, hi = methods[fname]
        for k in range(lo, hi):
            s = lines[k].strip()
            m = re.match(r"GameShaders\.Armor\.BindShader\((\d+),", s)
            if m:
                armor.append(int(m.group(1)))
                continue
            m = re.match(r"GameShaders\.Hair\.BindShader\((\d+),", s)
            if m:
                hair.append(int(m.group(1)))
                continue
            m = re.match(r"(?:DyeInitializer\.)?(Load\w+)\((.*)\);\s*$", s)
            if not m:
                continue
            call, argstr = m.group(1), m.group(2)
            if call == "LoadBasicColorDye":
                ints = []
                for a in argstr.split(","):
                    a = a.strip()
                    if re.fullmatch(r"\d+", a):
                        ints.append(int(a))
                    else:
                        break
                if len(ints) == 4:
                    armor.extend(ints)
                elif len(ints) == 1:
                    b = ints[0]
                    armor.extend([b, b + 12, b + 31, b + 44])
                else:
                    fail("DyeInitializer.cs", k + 1, "LoadBasicColorDye args: " + argstr)
            elif call in methods:
                run(call, guard | {fname})
            # LoadMisc / LoadMiscVertexShaders bind no armor/hair shaders.
    run("Load", set())
    armor_map = {item: idx + 1 for idx, item in enumerate(armor)}
    hair_map = {item: idx + 1 for idx, item in enumerate(hair)}
    if len(armor_map) != len(armor) or len(hair_map) != len(hair):
        fail("DyeInitializer.cs", 487, "duplicate dye item id in a shader binding")
    if not armor or not hair:
        fail("DyeInitializer.cs", 487,
             "dye shader replay found no binds (armor %d, hair %d)" % (len(armor), len(hair)))
    if armor_map.get(1969) != 85 or hair_map.get(1977) != 1:
        fail("DyeInitializer.cs", 92,
             "dye shader replay drift: Team Dye 1969 -> %r (want 85), "
             "Life Hair Dye 1977 -> %r (want 1)" % (armor_map.get(1969), hair_map.get(1977)))
    return armor_map, hair_map



# ---------------------------------------------------------------------------
# Emission
# ---------------------------------------------------------------------------

# (rust_name, row_key, kind) — order is the struct's field order
RUST_FIELDS = [
    ("id", "id", "id"),
    ("name", None, "name"),
    ("color", "color", "color"),
    ("max_stack", "maxStack", "u32"),
    ("tile", "createTile", "option_pos"),
    ("place_style", "placeStyle", "i32"),
    ("wall", "createWall", "option_pos"),
    ("projectile", "shoot", "option_pos1"),
    ("damage", "damage", "i32"),
    ("rare", "rare", "i32"),
    ("use_time", "useTime", "u8"),
    ("use_animation", "useAnimation", "u8"),
    ("use_style", "useStyle", "u8"),
    ("hold_style", "holdStyle", "u8"),
    ("auto_reuse", "autoReuse", "bool"),
    ("head_slot", "headSlot", "i16"),
    ("body_slot", "bodySlot", "i16"),
    ("leg_slot", "legSlot", "i16"),
    ("defense", "defense", "u8"),
    ("life_regen", "lifeRegen", "i32"),
    ("class", None, "class"),
    ("crit", "crit", "i32"),
    ("value", "value", "i32"),
    ("knock_back", "knockBack", "f32"),
    ("mana", "mana", "i32"),
    ("use_ammo", "useAmmo", "i32"),
    ("ammo", "ammo", "i32"),
    ("channel", "channel", "bool"),
    ("reuse_delay", "reuseDelay", "i32"),
    ("consumable", "consumable", "bool"),
    ("use_turn", "useTurn", "bool"),
    ("buff_type", "buffType", "i32"),
    ("buff_time", "buffTime", "i32"),
    ("shoot_speed", "shootSpeed", "f32"),
    ("width", "width", "i32"),
    ("height", "height", "i32"),
    ("material", "material", "bool"),
    ("potion", "potion", "bool"),
    ("heal_life", "healLife", "i32"),
    ("heal_mana", "healMana", "i32"),
    ("scale", "scale", "f32"),
    ("stack", "stack", "u32"),
    ("bait", "bait", "u16"),
    ("tile_boost", "tileBoost", "i32"),
    ("pick", "pick", "u16"),
    ("axe", "axe", "u16"),
    ("hammer", "hammer", "u16"),
    ("accessory", "accessory", "bool"),
    # Sort-relevant fields (ItemSorting.cs reads these directly).
    ("melee", "melee", "bool"),
    ("ranged", "ranged", "bool"),
    ("magic", "magic", "bool"),
    ("summon", "summon", "bool"),
    ("thrown", "thrown", "bool"),
    ("vanity", "vanity", "bool"),
    ("mech", "mech", "bool"),
    ("quest_item", "questItem", "bool"),
    ("make_npc", "makeNPC", "i32"),
    ("fishing_pole", "fishingPole", "i32"),
    ("hair_dye", "hairDye", "i32"),
    ("dye", "dye", "i32"),
    ("mount_type", "mountType", "i32"),
    ("paint", "paint", "i32"),
    ("paint_coating", "paintCoating", "i32"),
    ("glow_mask", "glowMask", "i16"),
    ("use_sound", "UseSound", "sound"),
    ("use_sound_pitch", "useSoundPitch", "f32"),
    # The tooltip-lines-2 flags (W4-f28) — the second half of
    # MouseText_DrawItemTooltip_GetLinesInfo's gates (Main.cs:20669/:20828/
    # :20921/:20932/:21022/:20664).
    ("expert", "expert", "bool"),
    ("has_vanity_effects", "hasVanityEffects", "bool"),
    ("tile_wand", "tileWand", "i32"),
    ("not_ammo", "notAmmo", "bool"),
    ("extractinator_consumable", "chlorophyteExtractinatorConsumable", "bool"),
    # G3 — the `SetDefaults` behaviour / equipment columns the table used to
    # drop (audit G3-1..G3-4, G3-10). The C# field / `ResetStats` stock lines
    # are quoted in `stock_row`; the writes come from the routed case bodies
    # and the `DefaultTo*` ports.
    ("no_melee", "noMelee", "bool"),
    ("no_use_graphic", "noUseGraphic", "bool"),
    ("no_wet", "noWet", "bool"),
    ("shoots_every_use", "shootsEveryUse", "bool"),
    ("flame", "flame", "bool"),
    ("sentry", "sentry", "bool"),
    ("dd2_summon", "DD2Summon", "bool"),
    ("cart_track", "cartTrack", "bool"),
    ("expert_only", "expertOnly", "bool"),
    ("is_a_shop_item", "isAShopItem", "bool"),
    ("buy", "buy", "bool"),
    ("alpha", "alpha", "i32"),
    ("voice_slot", "voiceSlot", "i16"),
    ("bonus_tag_damage", "bonusTagDamage", "i32"),
    ("armor_penetration", "armorPenetration", "i32"),
    ("mana_increase", "manaIncrease", "i32"),
    ("string_color", "stringColor", "i32"),
    ("hand_on_slot", "handOnSlot", "i16"),
    ("hand_off_slot", "handOffSlot", "i16"),
    ("back_slot", "backSlot", "i16"),
    ("front_slot", "frontSlot", "i16"),
    ("shoe_slot", "shoeSlot", "i16"),
    ("waist_slot", "waistSlot", "i16"),
    ("wing_slot", "wingSlot", "i16"),
    ("shield_slot", "shieldSlot", "i16"),
    ("neck_slot", "neckSlot", "i16"),
    ("face_slot", "faceSlot", "i16"),
    ("balloon_slot", "balloonSlot", "i16"),
    ("beard_slot", "beardSlot", "i16"),
]

# Every C# field name the table knows how to place in an `ItemDef` row. A
# `this.F = ...` write that is neither provisioned nor skip-listed is a bug in
# this generator (G3-5: the module doc promised a loud failure, but the parser
# used to accept the write and drop it silently at emit).
_RUST_ASSIGNABLE = {key for _rust, key, _kind in RUST_FIELDS if key}

# Every C# `Item` member name the statement parser may see written without the
# `this.` qualifier (the 1.4.6.2 decompilation emits bare `useTime = 14;`):
# a bare `NAME = RHS;` is a field write when NAME is one of these, and a local
# assignment otherwise.
ITEM_FIELD_NAMES = _RUST_ASSIGNABLE | set(THIS_SKIP_FIELDS) | {"type"}


def check_assignable(field, src, line):
    """Refuse a `this.FIELD` write that has no `ItemDef` home (G3-5)."""
    if field == "type" or field in THIS_SKIP_FIELDS or field in _RUST_ASSIGNABLE:
        return
    fail(src, line,
         "field this.%s is written but neither provisioned in ItemDef nor "
         "skip-listed in THIS_SKIP_FIELDS" % field)


TYPE_RANGES = {
    "u8": (0, 255), "u16": (0, 65535), "u32": (0, 2**32 - 1),
    "i16": (-32768, 32767), "i32": (-2**31, 2**31 - 1),
}

CLASS_BY_FLAG = [("melee", "Melee"), ("ranged", "Ranged"), ("magic", "Magic"),
                 ("summon", "Summon"), ("thrown", "Thrown")]


def derive_class(row, item_id, multi_flags):
    flags = [rust for key, rust in CLASS_BY_FLAG if row.get(key)]
    if len(flags) > 1:
        multi_flags.append((item_id, flags))
    return "DamageClass::" + (flags[0] if flags else "None")


def rust_float(v):
    s = repr(float(v))
    return s if ("." in s or "e" in s or "inf" in s) else s + ".0"


def emit_rows(rows, names, multi_flags):
    out = []
    for item_id, row in enumerate(rows):
        parts = []
        for rust, key, kind in RUST_FIELDS:
            if kind == "name":
                parts.append("name: %s" % rust_str(row["name"]))
                continue
            if kind == "id":
                parts.append("id: %d" % item_id)
                continue
            if kind == "class":
                parts.append("class: %s" % derive_class(row, item_id, multi_flags))
                continue
            if kind == "color":
                # `Item.color`: None = Color.Transparent (0,0,0,0); else
                # Some([r, g, b, a]).
                v = row[key]
                parts.append("%s: %s" % (
                    rust,
                    "None" if v is None else "Some([%d, %d, %d, %d])" % tuple(v),
                ))
                continue
            if kind == "option_pos" or kind == "option_pos1":
                v = row[key]
                # createTile/createWall: < 0 = none; shoot: <= 0 = none
                none_at = 0 if kind == "option_pos1" else -1
                parts.append("%s: %s" % (rust, "None" if v <= none_at else "Some(%d)" % v))
                continue
            if kind == "sound":
                v = row[key]
                parts.append("%s: %s" % (rust, "None" if v is None else "Some(%d)" % v))
                continue
            if kind == "bool":
                parts.append("%s: %s" % (rust, "true" if row[key] else "false"))
                continue
            if kind == "f32":
                parts.append("%s: %s" % (rust, rust_float(row[key])))
                continue
            lo, hi = TYPE_RANGES[kind]
            v = row[key]
            if not lo <= v <= hi:
                fail("itemdata.rs", item_id,
                     "field %s value %s out of %s range" % (rust, v, kind))
            parts.append("%s: %d" % (rust, v))
        out.append("    ItemDef { %s }," % ", ".join(parts))
    return out


def display_split(ident):
    """Raw `ItemID` identifier → display name ("DirtBlock" → "Dirt Block")."""
    t = ident.replace("_", " ")
    t = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", " ", t)
    t = re.sub(r"(?<=[A-Z])(?=[A-Z][a-z])", " ", t)
    return t


def rust_str(s):
    return '"%s"' % s.replace("\\", "\\\\").replace('"', '\\"')


STRUCT_TEMPLATE = """/// One item's effective defaults — what `Item.SetDefaults(type)` leaves on a
/// fresh `Item` (`Item.cs:40853-41116`: the `ResetStats` stock (`:41134-41241`),
/// the case body, then the dispatcher epilogue `:40903-41116`).
#[allow(dead_code)] // the data table is intentionally wider than today's readers
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDef {
    pub id: u16,
    /// Fallback display name for `Lang.GetItemNameValue(type)` (`Item.cs:331`)
    /// when no localization resources are loaded (`lang::item_name`). Resolved
    /// at generation from the en-US `ItemName.<ItemID const>` rows (`Lang.cs:481-501`,
    /// `decompiled/Terraria.Localization.Content.en-US.Items.json`) so connectors
    /// stay correct (`"Wand of Sparking"`, `"Rod of Discord"`); missing/empty rows
    /// fall back to `NAME_OVERRIDES`/`display_split`. The raw identifier lives in
    /// [`NAMES`]/`ID/ItemID.cs`.
    pub name: &'static str,
    /// `Item.color` (`Item.cs:1600` Iron Bar, `:1614` Gel, `:2028` Starfury,
    /// `:4164/4204/9438/23336/24285/33220` the `[255,255,255,0]` rows, `:4546`
    /// `[123,167,163,255]`): `Some([r, g, b, a])` for the static `new Color(r, g,
    /// b, a)` rows, `None` for `Color.Transparent` `(0,0,0,0)` — the `ResetStats`
    /// reset (`color = default`, `Item.cs:41195`). The rows that copy a live
    /// `Main.player[Main.myPlayer]` colour (`:4008/4014/4020/34619/34843/35638`)
    /// are `None` here and listed in [`PLAYER_COLOR`].
    pub color: Option<[u8; 4]>,
    /// `Item.maxStack` (`Item.cs:156`, stock `CommonMaxStack`: `:82`/`:41207`).
    pub max_stack: u32,
    /// `Item.createTile` (`Item.cs:166`, stock −1: `:41199`); `Some(tile id)` when the item places one.
    pub tile: Option<u16>,
    /// `Item.placeStyle` (`Item.cs:170`, stock 0: `:41169`).
    pub place_style: i32,
    /// `Item.createWall` (`Item.cs:168`, stock −1: `:41200`).
    pub wall: Option<u16>,
    /// `Item.shoot` (`Item.cs:242`, stock 0: `:41211`): the vanilla projectile id fired.
    pub projectile: Option<u16>,
    /// `Item.damage` (`Item.cs:172`, stock −1: `:41201`).
    pub damage: i32,
    /// `Item.rare` (`Item.cs:240`, stock 0: `:41209`).
    pub rare: i32,
    /// `Item.useTime` (`Item.cs:152`, stock 100: `:41218`).
    pub use_time: u8,
    /// `Item.useAnimation` (`Item.cs:150`, stock 100: `:41219`).
    pub use_animation: u8,
    /// `Item.useStyle` (`Item.cs:144`, stock 0: `:41216`).
    pub use_style: u8,
    /// `Item.holdStyle` (`Item.cs:142`, stock 0: `:41205`; 1 = torch-style hold).
    pub hold_style: u8,
    /// `Item.autoReuse` (`Item.cs:184`, stock false: `:41187`).
    pub auto_reuse: bool,
    /// `Item.headSlot` (`Item.cs:202`, stock −1 = none: `:41193`).
    pub head_slot: i16,
    /// `Item.bodySlot` (`Item.cs:204`, stock −1: `:41191`).
    pub body_slot: i16,
    /// `Item.legSlot` (`Item.cs:206`, stock −1: `:41192`).
    pub leg_slot: i16,
    /// `Item.defense` (`Item.cs:200`, stock 0: `:41202`).
    pub defense: u8,
    /// `Item.lifeRegen` (`Item.cs:252`, stock 0: `:41182`): the extra life-per-second
    /// row the worn item carries (the Band of Regeneration's 2, the charm
    /// line's larger values) — `Player.UpdateLifeRegen`'s `lifeRegen` input.
    pub life_regen: i32,
    /// Derived from the `melee`/`ranged`/`magic`/`summon`/`thrown` flags
    /// (first of `Melee, Ranged, Magic, Summon, Thrown`; `None` when classless).
    pub class: DamageClass,
    /// `Item.crit` (`Item.cs:296`, stock 0: `:41159`).
    pub crit: i32,
    /// `Item.value` in copper (`Item.cs:264`, stock 0: `:41220`; `sellPrice` is ×5, `Item.cs:41613-41616`).
    pub value: i32,
    /// `Item.knockBack` (`Item.cs:174`, stock 0: `:41206`).
    pub knock_back: f32,
    /// `Item.mana` (`Item.cs:258`, stock 0: `:41177`).
    pub mana: i32,
    /// `Item.useAmmo` (`Item.cs:250`, stock `AmmoID.None` = 0: `:41186`).
    pub use_ammo: i32,
    /// `Item.ammo` (`Item.cs:246`, stock `AmmoID.None` = 0: `:41185`).
    pub ammo: i32,
    /// `Item.channel` (`Item.cs:146`, stock false: `:41178`).
    pub channel: bool,
    /// `Item.reuseDelay` (`Item.cs:314`, stock 0: `:41164`).
    pub reuse_delay: i32,
    /// `Item.consumable` (`Item.cs:182`, stock false: `:41197`).
    pub consumable: bool,
    /// `Item.useTurn` (`Item.cs:186`, stock false: `:41221`).
    pub use_turn: bool,
    /// `Item.buffType` (`Item.cs:276`, stock 0: `:41171`).
    pub buff_type: i32,
    /// `Item.buffTime` (`Item.cs:278`, stock 0: `:41170`).
    pub buff_time: i32,
    /// `Item.shootSpeed` (`Item.cs:244`, stock 0: `:41183`).
    pub shoot_speed: f32,
    /// Port-local legacy 1.4.5.8 item size (`Item.width` in that source); the
    /// 1.4.6.2 `Item` has no `width`/`height` members (zero `width =` writes in
    /// `Item.cs`): `WorldItem` hard-codes 16×16 (`WorldItem.cs:138`) and the
    /// draw box comes from the texture (`Item.GetDrawHitbox`,
    /// `Item.cs:41787-41824`). Kept as an intentional fallback for the port's
    /// icon-lookup miss path (`world_sim/editing.rs`, `def.width`); the values
    /// are pinned in `LEGACY_1458_SIZES` so `gen.py --check` reproduces them
    /// (a12-083).
    pub width: i32,
    /// Legacy 1.4.5.8 item height — as `width`.
    pub height: i32,
    /// `Item.material` (`Item.cs:40874` reads `ItemID.Sets.IsAMaterial`; the
    /// static set is empty, `ItemID.cs:240` — the value is runtime-filled from
    /// the recipe database and derived generator-side, `Recipe.cs:15205-15239`).
    pub material: bool,
    /// `Item.potion` (`Item.cs:180`, stock false: `:41194`).
    pub potion: bool,
    /// `Item.healLife` (`Item.cs:176`, stock 0: `:41204`).
    pub heal_life: i32,
    /// `Item.healMana` (`Item.cs:178`, stock 0: `:41190`).
    pub heal_mana: i32,
    /// `Item.scale` (`Item.cs:194`, stock 1: `:41210`).
    pub scale: f32,
    /// `Item.stack` (`Item.cs:154`, stock 1: `:41212`; 0 for id 0 / air: `:40875-40878`).
    pub stack: u32,
    /// `Item.bait` (`Item.cs:122`, stock 0: `:41150`; drives the epilogue rare ladder).
    pub bait: u16,
    /// `Item.tileBoost` (`Item.cs:164`, stock 0: `:41215`) — the tool range bonus
    /// the tooltip prints through `Lang.tip[54]` (`Main.cs:20865-20875`).
    pub tile_boost: i32,
    /// `Item.pick` — pickaxe power (`Item.cs:158`, stock 0: `:41208`).
    pub pick: u16,
    /// `Item.axe` — axe power (`Item.cs:160`, stock 0: `:41189`).
    pub axe: u16,
    /// `Item.hammer` — hammer power (`Item.cs:162`, stock 0: `:41203`).
    pub hammer: u16,
    /// `Item.accessory` (`Item.cs:148`, stock false: `:41188`).
    pub accessory: bool,
    /// `Item.melee` (`Item.cs:304`, stock false: `:41165`): the melee damage class.
    pub melee: bool,
    /// `Item.ranged` (`Item.cs:308`, stock false: `:41167`).
    pub ranged: bool,
    /// `Item.magic` (`Item.cs:306`, stock false: `:41166`).
    pub magic: bool,
    /// `Item.summon` (`Item.cs:310`, stock false: `:41168`).
    pub summon: bool,
    /// Port-local legacy fifth damage-class slot: always `false` — the
    /// 1.4.6.2 `Item` has no `thrown` member (no `ResetStats` write, and
    /// `rg thrown Item.cs` is empty), so nothing can set it (a09-I01-6).
    pub thrown: bool,
    /// `Item.vanity` (`Item.cs:270`, stock false: `:41176`) — the vanity-armour flag.
    pub vanity: bool,
    /// `Item.mech` (`Item.cs:108`, stock false: `:41162`) — wiring-mechanism flag.
    pub mech: bool,
    /// `Item.questItem` (`Item.cs:94`, stock false: `:41148`) — the Angler quest flag.
    pub quest_item: bool,
    /// `Item.makeNPC` (`Item.cs:124`, stock 0: `:41152`) — the critter npc id.
    pub make_npc: i32,
    /// `Item.fishingPole` (`Item.cs:120`, stock 0: `:41149`) — the fishing power.
    pub fishing_pole: i32,
    /// `Item.hairDye` (`Item.cs:132`, stock −1: `:41151`): `>= 0` = hair-dye shader id.
    pub hair_dye: i32,
    /// `Item.dye` (`Item.cs:118`, stock 0: `:41153`): `> 0` = dye shader id.
    pub dye: i32,
    /// `Item.mountType` (`Item.cs:280`, stock −1: `:41172`).
    pub mount_type: i32,
    /// `Item.paint` (`Item.cs:134`, stock 0: `:41154`) — the paint id.
    pub paint: i32,
    /// `Item.paintCoating` (`Item.cs:136`, stock 0: `:41155`).
    pub paint_coating: i32,
    /// `Item.glowMask` (`Item.cs:192`, stock −1 — `ResetStats` `:41196`):
    /// the `TextureAssets.GlowMask` sheet the world-item draw overlays
    /// (`Main.cs:38636`/`:38772-38775`); −1 = none (W4-g35).
    pub glow_mask: i16,
    /// `Item.UseSound` (`Item.cs:196`, a `LegacySoundStyle`): the index into
    /// [`crate::soundid::SOUND_STYLES`] (`SoundID.cs`'s static ctor order),
    /// `None` = the C# `null` (stock `ResetStats`, `Item.cs:41217`). The
    /// item-use wave plays it through `Player.ItemCheck_StartActualUse`
    /// (`Player.cs:51681-51698`).
    pub use_sound: Option<u16>,
    /// `Item.useSoundPitch` (`Item.cs:198`, stock 0f — `ResetStats`
    /// `:41136`): the pitch offset `PlaySound(sItem.UseSound, base.Center,
    /// sItem.useSoundPitch)` passes (`Player.cs:51696`).
    pub use_sound_pitch: f32,
    /// `Item.expert` (`Item.cs:128`, stock false — `ResetStats` `:41145`):
    /// the expert-exclusive flag — the tooltip's `GameUI.Expert` row
    /// (`Main.cs:21022-21026`) and the −12 disco name colour (`:20329-20332`).
    pub expert: bool,
    /// `Item.hasVanityEffects` (`Item.cs:318`, stock false — `ResetStats`
    /// `:41141`): the info-accessory / music-box / golf-ball flag the social
    /// row's gate excludes (`Main.cs:20664`).
    pub has_vanity_effects: bool,
    /// `Item.tileWand` (`Item.cs:110`, stock −1 — `ResetStats` `:41156`):
    /// the ammo item the wand consumes; `> 0` prints `Lang.tip[52]` +
    /// its name (`Main.cs:20828-20832`).
    pub tile_wand: i32,
    /// `Item.notAmmo` (`Item.cs:248`, stock false — `ResetStats` `:41157`):
    /// the acorn/coin "uses ammo but is no ammo" flag — the damage row's
    /// gate (`Main.cs:20669`) and the ammo row's exclusion (`:20927`).
    pub not_ammo: bool,
    /// `Item.chlorophyteExtractinatorConsumable` (`Item.cs:292`, stock
    /// false — `ResetStats` `:41198`): the extractinator-only consumable
    /// the plain "Consumable" row excludes (`Main.cs:20932`).
    pub extractinator_consumable: bool,

    // --- G3: the provisioned behaviour / equipment columns -----------------
    /// `Item.noMelee` (`Item.cs:262`, stock false — `ResetStats` `:41180`):
    /// the contact-hit / melee-dust gate (`Player.cs:43648`, `:44918`).
    pub no_melee: bool,
    /// `Item.noUseGraphic` (`Item.cs:260`, stock false — `ResetStats` `:41181`):
    /// the held-item draw suppression (`PlayerDrawLayers.cs:3089`).
    pub no_use_graphic: bool,
    /// `Item.noWet` (`Item.cs:274`, stock false — `ResetStats` `:41175`):
    /// the torch pose/draw gate while the player is wet (`Player.cs:36455`).
    pub no_wet: bool,
    /// `Item.shootsEveryUse` (`Item.cs:290`, stock false — `ResetStats`
    /// `:41238`): fire the projectile on the first animation frame
    /// (`Player.cs:43560-43563`).
    pub shoots_every_use: bool,
    /// `Item.flame` (`Item.cs:106`, stock false — `ResetStats` `:41163`):
    /// the torch light / flame draw flag.
    pub flame: bool,
    /// `Item.sentry` (`Item.cs:312`, stock false — `ResetStats` `:41140`):
    /// the sentry-slot classification.
    pub sentry: bool,
    /// `Item.DD2Summon` (`Item.cs:294`, stock false — `ResetStats` `:41142`):
    /// the DD2 summon (minion-slot) flag.
    pub dd2_summon: bool,
    /// `Item.cartTrack` (`Item.cs:282`, stock false — `ResetStats` `:41173`):
    /// the minecart-track placement flag.
    pub cart_track: bool,
    /// `Item.expertOnly` (`Item.cs:126`, stock false — `ResetStats` `:41147`):
    /// the expert-exclusive shop gate.
    pub expert_only: bool,
    /// `Item.isAShopItem` (`Item.cs:130`, stock false — `ResetStats` `:41146`):
    /// the shop-stock flag.
    pub is_a_shop_item: bool,
    /// `Item.buy` (`Item.cs:266`, stock false — `ResetStats` `:41222`):
    /// the "can be bought" shop flag.
    pub buy: bool,
    /// `Item.alpha` (`Item.cs:190`, stock 0 — `ResetStats` `:41184`): the
    /// held/world draw alpha (0 = opaque).
    pub alpha: i32,
    /// `Item.voiceSlot` (`Item.cs:232`, stock 0 — `ResetStats` `:41235`): the
    /// voice-override accessory slot.
    pub voice_slot: i16,
    /// `Item.bonusTagDamage` (`Item.cs:300`, stock 0 — `ResetStats` `:41160`):
    /// the critter-tag bonus damage.
    pub bonus_tag_damage: i32,
    /// `Item.armorPenetration` (`Item.cs:298`, stock 0 — `ResetStats` `:41161`).
    pub armor_penetration: i32,
    /// `Item.manaIncrease` (`Item.cs:254`, stock 0 — `ResetStats` `:41179`).
    pub mana_increase: i32,
    /// `Item.stringColor` (`Item.cs:234`, int field default 0 — not reset by
    /// `ResetStats`): the fishing-line colour.
    pub string_color: i32,
    /// `Item.handOnSlot` (`Item.cs:208`, stock −1 — `ResetStats` `:41223`).
    pub hand_on_slot: i16,
    /// `Item.handOffSlot` (`Item.cs:210`, stock −1 — `ResetStats` `:41224`).
    pub hand_off_slot: i16,
    /// `Item.backSlot` (`Item.cs:212`, stock −1 — `ResetStats` `:41225`).
    pub back_slot: i16,
    /// `Item.frontSlot` (`Item.cs:214`, stock −1 — `ResetStats` `:41226`).
    pub front_slot: i16,
    /// `Item.shoeSlot` (`Item.cs:216`, stock −1 — `ResetStats` `:41227`).
    pub shoe_slot: i16,
    /// `Item.waistSlot` (`Item.cs:218`, stock −1 — `ResetStats` `:41228`).
    pub waist_slot: i16,
    /// `Item.wingSlot` (`Item.cs:220`, stock −1 — `ResetStats` `:41229`).
    pub wing_slot: i16,
    /// `Item.shieldSlot` (`Item.cs:222`, stock −1 — `ResetStats` `:41230`).
    pub shield_slot: i16,
    /// `Item.neckSlot` (`Item.cs:224`, stock −1 — `ResetStats` `:41231`).
    pub neck_slot: i16,
    /// `Item.faceSlot` (`Item.cs:226`, stock −1 — `ResetStats` `:41232`).
    pub face_slot: i16,
    /// `Item.balloonSlot` (`Item.cs:228`, stock −1 — `ResetStats` `:41233`).
    pub balloon_slot: i16,
    /// `Item.beardSlot` (`Item.cs:230`, stock −1 — `ResetStats` `:41234`).
    pub beard_slot: i16,
}"""


def emit_variant_tables(registrations, variant_rows):
    """registrations: [(id, variant, condition)]; variant_rows: interpreter rows."""
    lines = []
    lines.append("""/// The five `ItemVariant`s (`GameContent/Items/ItemVariants.cs:113-117`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemVariant {
    Stronger,
    Weaker,
    Rebalanced,
    Enabled,
    DisabledBossSummon,
}

/// The four world-seed conditions (`ItemVariants.cs:118-121`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedCondition {
    RemixWorld,
    GetGoodWorld,
    Mechdusa,
    Skyblock,
}

/// Fields a `Variant` stat-delta branch touches (the union over
/// `Item.cs`'s 25 `this.Variant ==/!=` branches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VField {
    Rare,
    Value,
    Damage,
    UseTime,
    UseAnimation,
    Mana,
    Defense,
    UseStyle,
    Consumable,
    Material,
    AutoReuse,
    KnockBack,
    Shoot,
    ShootSpeed,
    Scale,
    UseTurn,
    Width,
    Height,
    BuffType,
    Ammo,
    MaxStack,
    Melee,
    Ranged,
    Magic,
    Summon,
    Thrown,
    Hammer,
    Pick,
    Axe,
    TileBoost,
    Bait,
    Crit,
    UseAmmo,
    NoMelee,
    NoUseGraphic,
    Channel,
    ReuseDelay,
    BuffTime,
    HealLife,
    Potion,
    Accessory,
    Vanity,
    HeadSlot,
    BodySlot,
    LegSlot,
    PlaceStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VVal {
    Int(i64),
    Float(f32),
    Bool(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VOp {
    Set(VField, VVal),
}

/// One row of the ItemVariants data:
/// - `condition: Some(c)` — a registration row (`ItemVariants.AddVariant`,
///   `ItemVariants.cs:122-146`); `variants::select` gates on it.
/// - `condition: None` — a delta row from an in-case `Variant ==` branch, or a
///   restore row for a `Variant !=` branch (the branch body applies to the
///   no-variant state; the restore row reverses it when the variant IS
///   selected); `variants::apply` consumes `set`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VariantOverride {
    pub id: u16,
    pub variant: ItemVariant,
    pub condition: Option<SeedCondition>,
    pub set: &'static [VOp],
}""")
    cond_map = {"RemixWorld": "RemixWorld", "GetGoodWorld": "GetGoodWorld",
                "MechdusaWorld": "Mechdusa", "SkyblockWorld": "Skyblock"}
    lines.append("")
    lines.append("pub static VARIANT_OVERRIDES: &[VariantOverride] = &[")
    for item_id, variant, condition in registrations:
        lines.append("    VariantOverride { id: %d, variant: ItemVariant::%s, "
                     "condition: Some(SeedCondition::%s), set: &[] },"
                     % (item_id, variant, cond_map[condition]))
    field_map = {"rare": "Rare", "value": "Value", "damage": "Damage",
                 "useTime": "UseTime", "useAnimation": "UseAnimation",
                 "mana": "Mana", "defense": "Defense", "useStyle": "UseStyle",
                 "consumable": "Consumable", "material": "Material",
                 "autoReuse": "AutoReuse", "knockBack": "KnockBack",
                 "shoot": "Shoot", "shootSpeed": "ShootSpeed",
                 "scale": "Scale", "useTurn": "UseTurn", "width": "Width",
                 "height": "Height", "buffType": "BuffType", "ammo": "Ammo",
                 "maxStack": "MaxStack", "melee": "Melee", "ranged": "Ranged",
                 "magic": "Magic", "summon": "Summon", "thrown": "Thrown",
                 "hammer": "Hammer", "pick": "Pick", "axe": "Axe",
                 "tileBoost": "TileBoost", "bait": "Bait", "crit": "Crit",
                 "useAmmo": "UseAmmo", "noMelee": "NoMelee",
                 "noUseGraphic": "NoUseGraphic", "channel": "Channel",
                 "reuseDelay": "ReuseDelay", "buffTime": "BuffTime",
                 "healLife": "HealLife", "potion": "Potion",
                 "accessory": "Accessory", "vanity": "Vanity",
                 "headSlot": "HeadSlot", "bodySlot": "BodySlot",
                 "legSlot": "LegSlot", "placeStyle": "PlaceStyle"}
    for (item_id, variant, ops, kind, line_no, _pos) in variant_rows:
        op_parts = []
        for (op, field, value) in ops:
            if op != "Set":
                fail("Item.cs", line_no, "unknown variant op " + op)
            if isinstance(value, bool):
                val = "VVal::Bool(%s)" % ("true" if value else "false")
            elif isinstance(value, float):
                val = "VVal::Float(%s)" % (repr(value),)
            elif isinstance(value, int):
                val = "VVal::Int(%d)" % value
            else:
                fail("Item.cs", line_no, "non-int/bool variant op value %r" % (value,))
            op_parts.append("VOp::Set(VField::%s, %s)" % (field_map[field], val))
        lines.append("    // Item.cs:%d (%s)" % (line_no, kind))
        lines.append("    VariantOverride { id: %d, variant: ItemVariant::%s, "
                     "condition: None, set: &[%s] },"
                     % (item_id, variant, ", ".join(op_parts)))
    lines.append("];")
    return "\n".join(lines)


def emit_net_defaults(net_defaults):
    lines = ["/// `Item.netDefaults` negative-id table (`Item.cs:1206-1362`):",
             "/// net id −N → the vanilla item id it names.",
             "pub static NEGATIVE_DEFAULTS: [(i16, u16); %d] = [" % len(net_defaults)]
    chunk = ["(%d, %d)" % (neg, pos) for (neg, pos) in net_defaults]
    for i in range(0, len(chunk), 6):
        lines.append("    " + ", ".join(chunk[i:i + 6]) + ",")
    lines.append("];")
    return "\n".join(lines)


def emit_names(names):
    lines = ["/// `ItemID` const names by id (`ID/ItemID.cs`; `Count = 6196` at :13936).",
             "pub static NAMES: [&str; %d] = [" % len(names)]
    for i in range(0, len(names), 8):
        lines.append("    " + ", ".join(rust_str(n) for n in names[i:i + 8]) + ",")
    lines.append("];")
    return "\n".join(lines)


def emit_on_created(on_created):
    return ("/// `Item.OnCreated` special cases (`Item.cs:41126-41132`):\n"
            "/// crafting id A yields the defaults of id B.\n"
            "pub static ON_CREATED: &[(u16, u16)] = &[%s];"
            % ", ".join("(%d, %d)" % p for p in on_created))


def emit_redirects(redirects):
    """`this.type` re-points: the 226->227 fall-through (`Item.cs:3747-3749`)
    and the 1803-1807 key-mould redirect (`Item.cs:41107-41110`)."""
    lines = []
    lines.append("/// `Item.type` re-points from `SetDefaults` — rows whose resulting")
    lines.append("/// `type` is not the requested id: `case 226` falls through to")
    lines.append("/// `case 227` and sets `this.type = 227` (`Item.cs:3747-3749`), and")
    lines.append("/// the 1803-1807 key-mould redirect calls `SetDefaults(1533 + type -")
    lines.append("/// 1803)` (`Item.cs:41107-41110`), so the C# item's `type` becomes the")
    lines.append("/// target id, not the requested one. `ITEMS[id]`'s row is keyed by the")
    lines.append("/// array position, so the emitted `ItemDef.id` stays the requested id;")
    lines.append("/// this table is the `canonical_type` mapping consumers key on.")
    lines.append("pub static REDIRECTS: &[(u16, u16)] = &[%s];"
                 % ", ".join("(%d, %d)" % p for p in redirects))
    lines.append("")
    lines.append("/// The redirects above only — NOT the full post-`SetDefaults`")
    lines.append("/// `this.type`: the `>= ItemID.Count` clamp (`Item.cs:40861-40864`) and")
    lines.append("/// `ItemID.Sets.Deprecated` -> 0 (`:41112-41115`) are applied by the")
    lines.append("/// callers (`registry::net_default` and the save load paths).")
    lines.append("pub fn canonical_type(id: u16) -> u16 {")
    lines.append("    for &(from, to) in REDIRECTS {")
    lines.append("        if from == id {")
    lines.append("            return to;")
    lines.append("        }")
    lines.append("    }")
    lines.append("    id")
    lines.append("}")
    return "\n".join(lines)


def emit_player_color(player_colors):
    """`Item.color` rows that copy a live `Main.player[Main.myPlayer]` colour
    (`Item.cs:4008/4014/4020/34619/34843/35638`): the source slot."""
    lines = []
    lines.append("/// The `Main.player[Main.myPlayer]` colour source for the `Item.color`")
    lines.append("/// rows that copy a live player colour at `SetDefaults` time")
    lines.append("/// (`Item.cs:4008` shirt → 269, `:4014` pants → 270, `:4020` hair → 271,")
    lines.append("/// `:34619` hair → 5104-5106, `:34843`/`:35638` skin → 5136/5305). Those")
    lines.append("/// rows' [`ItemDef::color`] is `None` (the value is not a table constant);")
    lines.append("/// consumers resolve them through [`player_color_source`].")
    lines.append("#[derive(Clone, Copy, Debug, PartialEq, Eq)]")
    lines.append("pub enum PlayerColorSource {")
    lines.append("    Shirt,")
    lines.append("    Pants,")
    lines.append("    Hair,")
    lines.append("    Skin,")
    lines.append("}")
    lines.append("")
    lines.append("/// The live player-colour `Item.color` rows (`Item.cs:4008-4020`,")
    lines.append("/// `:34619`, `:34843`, `:35638`).")
    lines.append("pub static PLAYER_COLOR: &[(u16, PlayerColorSource)] = &[%s];"
                 % ", ".join("(%d, PlayerColorSource::%s)" % (i, src)
                             for i, src in sorted(player_colors)))
    lines.append("")
    lines.append("/// The `Main.player[Main.myPlayer]` colour source for `id`, if its")
    lines.append("/// `Item.color` copies a live player colour.")
    lines.append("pub fn player_color_source(id: u16) -> Option<PlayerColorSource> {")
    lines.append("    PLAYER_COLOR")
    lines.append("        .iter()")
    lines.append("        .find(|&&(from, _)| from == id)")
    lines.append("        .map(|&(_, src)| src)")
    lines.append("}")
    return "\n".join(lines)


def emit_seed_overrides(seed_overrides):
    """G3-7: `Main.infectedSeed` multiplicative `shootSpeed` overrides."""
    by_id = {}
    for (item_id, field, factor, line_no) in seed_overrides:
        if field != "shootSpeed":
            fail("Item.cs", line_no, "unsupported seed override field " + field)
        by_id[item_id] = factor
    pairs = ", ".join("(%d, %s)" % (i, rust_float(m))
                      for i, m in sorted(by_id.items()))
    lines = []
    lines.append("/// `Main.infectedSeed`-conditional `shootSpeed` multipliers")
    lines.append("/// (`Item.cs:2051-2054`: `this.shootSpeed *= 2.2f` for the")
    lines.append("/// Purification Powder, id 66). The table is world-independent; the")
    lines.append("/// `Player.ItemCheck` shoot seam (`world_sim::editing::fire_non_ammo_shot`)")
    lines.append("/// applies the factor at runtime.")
    lines.append("pub static INFECTED_SEED_SHOOT_SPEED: &[(u16, f32)] = &[%s];" % pairs)
    lines.append("")
    lines.append("/// `Item.shootSpeed` after the infected-seed gate (`Item.cs:2051-2054`).")
    lines.append("pub fn shoot_speed_for_seed(def: &ItemDef, infected_seed: bool) -> f32 {")
    lines.append("    let mut v = def.shoot_speed;")
    lines.append("    if infected_seed {")
    lines.append("        for &(id, mult) in INFECTED_SEED_SHOOT_SPEED {")
    lines.append("            if id == def.id {")
    lines.append("                v *= mult;")
    lines.append("            }")
    lines.append("        }")
    lines.append("    }")
    lines.append("    v")
    lines.append("}")
    return "\n".join(lines)


# DW-1.2 spot sample — (id, [(rust field, expected, citation)]). The expected
# values are hand-verified against the cited Item.cs lines (Phase 1 build).
SPOT_CHECKS = [
    (2, [
        ("tile", ("Some", 0), "Item.cs:1406 createTile = 0 (case 2, :1399-1407)"),
        ("max_stack", 9999, "ResetStats CommonMaxStack = 9999 (Item.cs:82, :41207)"),
        ("use_time", 10, "Item.cs:1403 useTime = 10 (case 2)"),
        ("use_animation", 15, "Item.cs:1402 useAnimation = 15 (case 2)"),
        ("use_style", 1, "Item.cs:1400 useStyle = 1 (case 2)"),
        ("auto_reuse", True, "Item.cs:1404 autoReuse = true (case 2)"),
        ("value", 0, "ResetStats stock (Item.cs:41220)"),
        ("material", True, "IsAMaterial via recipes (Recipe.cs:15224)"),
    ]),
    # Torch — case 8, Item.cs:1469-1481 (flame/noWet, holdStyle 1, tile 4).
    (8, [
        ("tile", ("Some", 4), "Item.cs:1479 createTile = 4 (case 8, :1469-1481)"),
        ("hold_style", 1, "Item.cs:1476 holdStyle = 1"),
        ("use_time", 10, "Item.cs:1475 useTime = 10"),
        ("use_animation", 15, "Item.cs:1474 useAnimation = 15"),
    ]),
    # Cobalt drill — case 385, Item.cs:5108-5124 (SD1 range: id <= 1000
    # routes to SetDefaults1): useTime 13 (:5111), useAnimation 25 (:5110),
    # pick 110 (:5115), rare 4 (:5118); the drill epilogue x0.6 min 1
    # (Item.cs:41099-41102) turns 13->7, 25->15.
    (385, [
        ("use_time", 7, "Item.cs:5111 useTime = 13 -> x0.6 = 7 (case 385, :5108-5124)"),
        ("use_animation", 15, "Item.cs:5110 useAnimation = 25 -> x0.6 = 15"),
        ("pick", 110, "Item.cs:5115 pick = 110"),
        ("rare", 4, "Item.cs:5118 rare = 4"),
    ]),
    # Architect Gizmo Pack — case 3061, Item.cs:23328-23333 (SD4 range:
    # 3001-3989 routes to SetDefaults4): width 30, height 30, rare 5,
    # value buyPrice(0,20) = 200000; backSlot 8 (:23332) is a named skip.
    (3061, [
        ("rare", 5, "Item.cs:23330 rare = 5 (case 3061, :23328-23333)"),
        ("value", 200000, "Item.cs:23331 buyPrice(0,20) = 20 gold"),
        ("width", 30, "legacy 1.4.5.8 width = 30 (not in 1.4.6.2 Item.cs; see ItemDef::width)"),
        ("height", 30, "legacy 1.4.5.8 height = 30"),
        ("accessory", True, "Item.cs:23329 accessory = true"),
    ]),
    (25, [
        ("tile", ("Some", 10), "Item.cs:1636 createTile = 10 (case 25, :1630-1638)"),
        ("use_time", 10, "Item.cs:1634 useTime = 10"),
        ("use_animation", 15, "Item.cs:1633 useAnimation = 15"),
        ("use_style", 1, "Item.cs:1631 useStyle = 1"),
        ("auto_reuse", False, "case 25 :1630-1638 — no autoReuse in the case"),
        ("value", 200, "Item.cs:1637 value = 200"),
    ]),
    (42, [
        ("damage", 10, "Item.cs:1794 damage = 10 (case 42, :1790-1803)"),
        ("projectile", ("Some", 3), "Item.cs:1793 shoot = 3"),
        ("shoot_speed", 9.0, "Item.cs:1792 shootSpeed = 9f (case 42)"),
        ("use_time", 15, "Item.cs:1798 useTime = 15"),
        ("use_ammo", 0, "ResetStats stock (Item.cs:41186) — thrown, no ammo"),
        ("class", "DamageClass::Ranged", "Item.cs:1802 ranged = true"),
    ]),
    (99, [
        ("damage", 8, "Item.cs:2358 damage = 8 (case 99, :2351-2363)"),
        ("shoot_speed", 6.6, "Item.cs:2359 shootSpeed = 6.6f"),
        ("use_ammo", 40, "Item.cs:2356 useAmmo = AmmoID.Arrow (40)"),
        ("use_time", 28, "Item.cs:2354 useTime = 28"),
        ("use_animation", 28, "Item.cs:2353 useAnimation = 28"),
        ("auto_reuse", False, "case 99 :2351-2363 — no autoReuse"),
    ]),
    # 112 is the Flower of Fire (Item.cs:2481-2503); Muramasa is 155 — the
    # original pins here carried Muramasa data and were replaced (M3-ITEM-1).
    (112, [
        ("damage", 48, "Item.cs:2483 damage = 48 (case 112, :2481-2503)"),
        ("mana", 9, "Item.cs:2482 mana = 9"),
        ("use_animation", 16, "Item.cs:2488 useAnimation = 16"),
        ("use_time", 16, "Item.cs:2489 useTime = 16"),
        ("rare", 3, "Item.cs:2490 rare = 3"),
        ("value", 125000, "Item.cs:2493 hellPrice = sellPrice(0,2,50) = 125000"),
        ("knock_back", 5.5, "Item.cs:2492 knockBack = 5.5f"),
        ("width", 26, "width = 26 - the targeted 1.4.5.8 SetDefaults body; the 1.4.6.2 case 112 (:2481-2503) sets no width/height at all (a09-I01-4)"),
        ("height", 28, "height = 28 - same 1.4.5.8 source as width"),
        ("class", "DamageClass::Magic", "Item.cs:2494 magic = true"),
        ("projectile", ("Some", 15), "Item.cs:2486 shoot = 15"),
    ]),
    # 1881 is the Red & Green Garland (the plan's "potion ~1881" guess was
    # wrong); the potion pin moved to id 28 (Item.cs:1660-1670).
    (1881, [
        ("value", 500, "Item.cs case 1881 (:17297-17330): value = buyPrice(0,0,5) = 500 (garland)"),
        ("use_time", 10, "Item.cs:17325 useTime = 10"),
        ("use_animation", 15, "Item.cs:17324 useAnimation = 15"),
        ("auto_reuse", True, "Item.cs:17326 autoReuse = true"),
    ]),
    # Lesser Healing Potion — Item.cs:1660-1670
    (28, [
        ("heal_life", 50, "Item.cs:1662 healLife = 50 (case 28, :1660-1670)"),
        ("potion", True, "Item.cs:1668 potion = true"),
        ("consumable", True, "Item.cs:1667 consumable = true"),
        ("use_style", 9, "Item.cs:1663 useStyle = 9"),
        ("use_time", 17, "Item.cs:1666 useTime = 17"),
        ("use_animation", 17, "Item.cs:1665 useAnimation = 17"),
        ("value", 300, "Item.cs:1669 value = 300"),
        ("width", 14, "legacy 1.4.5.8 width = 14 (not in 1.4.6.2 Item.cs; see ItemDef::width)"),
        ("height", 24, "legacy 1.4.5.8 height = 24"),
    ]),
    # 4254 is a golf BALL, not a hook — DefaultToGolfBall (Item.cs:30026-30040)
    # sets its own timings; the projHook zeroing (Item.cs:41177-41182) applies
    # only to hook projectiles (`Main.projHook`, i.e. `aiStyle == 7`: 73/74,
    # 230-235, 486-489, 646-649, ... — projectile 751 is not one).
    (4254, [
        ("projectile", ("Some", 751), "Item.cs case 4254 (:30938-30940): DefaultToGolfBall(751)"),
        ("use_style", 1, "DefaultToGolfBall — Item.cs:30026-30040"),
        ("use_time", 15, "DefaultToGolfBall — Item.cs:30033"),
        ("use_animation", 15, "DefaultToGolfBall — Item.cs:30032"),
    ]),
]

SPOT_NAMES = {}


def emit_test_module(spot_checks, food_ids, deprecated_ids, bait_rare3, variant_rows):
    """DW-1.2 tests + food/epilogue shape tests, emitted with citations."""
    lines = []
    lines.append("#[cfg(test)]")
    lines.append("mod tests {")
    lines.append("    #![allow(non_snake_case)] // DW-IDs stay in the test names")
    lines.append("")
    lines.append("    use super::*;")
    lines.append("")
    lines.append("    /// Rows describe the post-SetDefaults state; redirect/deprecated")
    lines.append("    /// rows differ from their source row only in `id`.")
    lines.append("    fn same_except_id(a: &ItemDef, b: &ItemDef) -> bool {")
    lines.append("        let mut x = *a;")
    lines.append("        let mut y = *b;")
    lines.append("        x.id = 0;")
    lines.append("        y.id = 0;")
    lines.append("        x == y")
    lines.append("    }")
    lines.append("")
    lines.append("    // DW-1.2 — spot sample hand-verified field-for-field against Item.cs.")
    lines.append("    #[test]")
    lines.append("    fn test_DW_1_2_spot_sample_matches_item_cs() {")
    for (item_id, checks) in spot_checks:
        lines.append("        // ItemID.%s" % SPOT_NAMES.get(item_id, item_id))
        for (field, expected, citation) in checks:
            lines.append("        // %s" % citation)
            if isinstance(expected, bool):
                exp = "true" if expected else "false"
            elif isinstance(expected, float):
                exp = rust_float(expected)
            elif expected is None:
                exp = "None"
            elif isinstance(expected, tuple) and expected and expected[0] == "Some":
                exp = "Some(%d)" % expected[1]
            elif isinstance(expected, str) and expected.startswith("DamageClass::"):
                exp = expected
            else:
                exp = str(expected)
            lines.append("        assert_eq!(ITEMS[%d].%s, %s);" % (item_id, field, exp))
    lines.append("    }")
    lines.append("")
    lines.append("    // DW-1.4 — food rows carry the DefaultToFood shape; the epilogue")
    lines.append("    // rules are visible in the data.")
    lines.append("    #[test]")
    lines.append("    fn test_DW_1_4_food_and_epilogue_rules_present() {")
    lines.append("        // IsFood ids (ItemID.cs:262, %d of them): SetFoodDefaults" % len(food_ids))
    lines.append("        // (DefaultToFood) or, for case-less 4010, the stock shape + holdStyle 1.")
    lines.append("        let food = [%s];" % ", ".join(str(i) for i in sorted(food_ids)))
    lines.append("        assert_eq!(food.len(), %d);" % len(food_ids))
    lines.append("        // 4010 is Deprecated (ItemID.cs:1098) — TurnToAir zeroes it")
    lines.append("        // (Item.cs:41112-41115); the epilogue holdStyle never applies.")
    lines.append("        assert!(same_except_id(&ITEMS[4010], &ITEMS[0]));")
    lines.append("        for &id in &food {")
    lines.append("            if id == 4010 { continue; }")
    lines.append("            let d = &ITEMS[id as usize];")
    lines.append("            assert_eq!(d.hold_style, 1, \"id {id}\"); // Item.cs:41103-41106")
    lines.append("            // DefaultToFood — Item.cs:40747-40772")
    lines.append("            assert!(d.consumable, \"id {id}\");")
    lines.append("            assert!(d.use_turn, \"id {id}\");")
    lines.append("            assert_eq!((d.use_time, d.use_animation), (17, 17), \"id {id}\");")
    lines.append("            // rare/value come from the per-id SetShopValues call —")
    lines.append("            // the DefaultToFood stock (rare 1, buyPrice(0,0,20) = 2000) is")
    lines.append("            // overridden for most foods, so only the timings pin here.")
    lines.append("        }")
    lines.append("        // bait rare ladder — Item.cs:41028-41042: bait >= 50 → rare 3")
    lines.append("        for &id in &[%s] {" % ", ".join(str(i) for i in bait_rare3))
    lines.append("            assert_eq!(ITEMS[id as usize].rare, 3, \"id {id}\");")
    lines.append("        }")
    lines.append("        // 1803-1807 redirect — Item.cs:41107-41110: rows equal 1533-1537's")
    lines.append("        for k in 0..5 {")
    lines.append("            assert!(same_except_id(&ITEMS[1803 + k], &ITEMS[1533 + k]), \"redirect {k}\");")
    lines.append("        }")
    lines.append("        // deprecated ids → TurnToAir ⇒ the id-0 row — Item.cs:41112-41115")
    lines.append("        // (TurnToAir calls SetDefaults(0) at Item.cs:42076-42082).")
    lines.append("        // 6160 SharpBarb / 6170 TimerCrit / 6171 BejeweledStaff ARE deprecated")
    lines.append("        // (ItemID.cs:1098): their case bodies (`DefaultToAccessory` /")
    lines.append("        // `DefaultToStaff`, Item.cs:39719-39722 / :39786-39789 / :39794-39798)")
    lines.append("        // are overwritten by the SetDefaults epilogue, so their final row is")
    lines.append("        // the air row (registry.rs c2059 pins the same three ids air).")
    lines.append("        for &id in &[%s] {" % ", ".join(str(i) for i in sorted(deprecated_ids)))
    lines.append("            assert!(same_except_id(&ITEMS[id as usize], &ITEMS[0]), \"deprecated {id}\");")
    lines.append("        }")
    lines.append("    }")
    lines.append("")
    lines.append("    // DW-1.2 — netDefaults table and OnCreated spot checks.")
    lines.append("    #[test]")
    lines.append("    fn test_DW_1_2_negative_defaults_and_on_created() {")
    lines.append("        assert_eq!(NEGATIVE_DEFAULTS.len(), 48);")
    lines.append("        assert_eq!(NEGATIVE_DEFAULTS[47], (-1, 3521)); // Item.cs:1212-1214")
    lines.append("        assert_eq!(NEGATIVE_DEFAULTS[0], (-48, 3480)); // Item.cs:1353-1355")
    lines.append("        assert_eq!(ON_CREATED, &[(5437, 5358)]); // Item.cs:41126-41132")
    lines.append("    }")
    lines.append("")
    lines.append("    // DW-1.2 — the ItemVariants tables (25 registrations + delta rows).")
    lines.append("    #[test]")
    lines.append("    fn test_DW_1_2_variant_tables() {")
    lines.append("        let regs: Vec<_> = VARIANT_OVERRIDES")
    lines.append("            .iter()")
    lines.append("            .filter(|r| r.condition.is_some())")
    lines.append("            .collect();")
    lines.append("        assert_eq!(regs.len(), 25); // ItemVariants.cs:122-146")
    lines.append("        let deltas: Vec<_> = VARIANT_OVERRIDES")
    lines.append("            .iter()")
    lines.append("            .filter(|r| r.condition.is_none())")
    lines.append("            .collect();")
    lines.append("        assert_eq!(deltas.len(), %d);" % len(variant_rows))
    lines.append("        // 112 Stronger - Item.cs:2495-2502")
    lines.append("        let r112 = deltas")
    lines.append("            .iter()")
    lines.append("            .find(|r| r.id == 112 && r.variant == ItemVariant::Stronger)")
    lines.append("            .unwrap();")
    lines.append("        assert!(r112.set.contains(&VOp::Set(VField::Rare, VVal::Int(6))));")
    lines.append("        assert!(r112.set.contains(&VOp::Set(VField::Value, VVal::Int(500000))));")
    lines.append("        assert!(r112.set.contains(&VOp::Set(VField::Damage, VVal::Int(85))));")
    lines.append("        assert!(r112.set.contains(&VOp::Set(VField::UseAnimation, VVal::Int(12))));")
    lines.append("        assert!(r112.set.contains(&VOp::Set(VField::UseTime, VVal::Int(12))));")
    lines.append("        // 544 DisabledBossSummon loses the use block — Item.cs:6795-6805")
    lines.append("        let r544 = deltas")
    lines.append("            .iter()")
    lines.append("            .find(|r| r.id == 544 && r.variant == ItemVariant::DisabledBossSummon)")
    lines.append("            .unwrap();")
    lines.append("        assert!(r544.set.contains(&VOp::Set(VField::UseStyle, VVal::Int(0))));")
    lines.append("        assert!(r544.set.contains(&VOp::Set(VField::Consumable, VVal::Bool(false))));")
    lines.append("        // the base row keeps the use block (the branch applies without the variant)")
    lines.append("        assert_eq!(ITEMS[544].use_style, 4);")
    lines.append("        assert!(ITEMS[544].consumable);")
    lines.append("    }")
    lines.append("")
    lines.append("    // DW-1.2 — names come from the ItemID consts.")
    lines.append("    #[test]")
    lines.append("    fn test_DW_1_2_names() {")
    lines.append("        assert_eq!(NAMES.len(), %d);" % ITEM_COUNT)
    lines.append("        assert_eq!(NAMES[0], \"None\");")
    lines.append("        assert_eq!(NAMES[2], \"DirtBlock\");")
    lines.append("        assert_eq!(NAMES[6195], \"OldStyleParkourBookInactive\");")
    lines.append("        assert_eq!(ITEMS[2].name, \"Dirt Block\");")
    lines.append("    }")
    lines.append("")
    lines.append("    // A10-0079 — ItemDef.name is the en-US `ItemName.*` row")
    lines.append("    // (`Lang.FillNameCacheArray`, Lang.cs:481-501; `Item.Name`,")
    lines.append("    // Item.cs:331), not display_split: connectors keep their spacing.")
    lines.append("    #[test]")
    lines.append("    fn test_a10_0079_item_names_from_localization() {")
    lines.append("        assert_eq!(ITEMS[3069].name, \"Wand of Sparking\");")
    lines.append("        assert_eq!(ITEMS[1019].name, \"Red and Black Dye\");")
    lines.append("        assert_eq!(ITEMS[1326].name, \"Rod of Discord\");")
    lines.append("        assert_eq!(ITEMS[1248].name, \"Eye of the Golem\");")
    lines.append("        assert_eq!(ITEMS[1993].name, \"Firefly in a Bottle\");")
    lines.append("        assert_eq!(ITEMS[1571].name, \"Scourge of the Corruptor\");")
    lines.append("        assert_eq!(ITEMS[4622].name, \"Smoothie of Darkness\");")
    lines.append("        assert_eq!(ITEMS[1422].name, \"Something Evil is Watching You\");")
    lines.append("        assert_eq!(ITEMS[968].name, \"Marshmallow on a Stick\");")
    lines.append("        assert_eq!(ITEMS[987].name, \"Blizzard in a Bottle\");")
    lines.append("        assert_eq!(ITEMS[1553].name, \"S.D.M.G.\");")
    lines.append("        assert_eq!(ITEMS[121].name, \"Volcano\");")
    lines.append("        // 226 -> 227 re-point takes the target's localized name.")
    lines.append("        assert_eq!(ITEMS[226].name, \"Restoration Potion\");")
    lines.append("        // Missing/empty localization rows keep the identifier-split fallback.")
    lines.append("        assert_eq!(ITEMS[0].name, \"None\");")
    lines.append("        assert_eq!(ITEMS[3853].name, \"Boring Bow\"); // no ItemName.BoringBow row")
    lines.append("        assert_eq!(ITEMS[4143].name, \"Mana Cloak Star\"); // empty ManaCloakStar row")
    lines.append("    }")
    lines.append("")
    lines.append("    // G3 — the provisioned behaviour/equipment columns, the")
    lines.append("    // infected-seed table and the key-mould redirect.")
    lines.append("    #[test]")
    lines.append("    fn test_G3_item_flags_and_seed_tables() {")
    lines.append("        // Iron Shortsword, case 6 — Item.cs:1440-1454 (:1450/:1453)")
    lines.append("        assert!(ITEMS[6].no_melee && ITEMS[6].no_use_graphic);")
    lines.append("        // Torch — Item.cs:1470-1471 / DefaultToTorch :40684-40685")
    lines.append("        assert!(ITEMS[8].flame && ITEMS[8].no_wet);")
    lines.append("        // The three drills that inherit case 2774 (G3-9)")
    lines.append("        assert!(ITEMS[2779].no_melee && ITEMS[2779].no_use_graphic);")
    lines.append("        assert!(ITEMS[2784].no_use_graphic);")
    lines.append("        assert!(ITEMS[3464].no_use_graphic);")
    lines.append("        // The nine shootsEveryUse swords (G3-4)")
    lines.append("        for id in [190u16, 273, 368, 674, 675, 757, 1226, 1826, 5382] {")
    lines.append("            assert!(ITEMS[id as usize].shoots_every_use, \"id {id}\");")
    lines.append("        }")
    lines.append("        // Equip slot: Architect Gizmo Pack backSlot 8 (Item.cs:23332)")
    lines.append("        assert_eq!(ITEMS[3061].back_slot, 8);")
    lines.append("        assert_eq!(ITEMS[112].wing_slot, -1);")
    lines.append("        // `this.type` re-points: Item.cs:3747-3749 (226->227) and G3-8")
    lines.append("        // key-mould redirect Item.cs:41107-41110 (1803-1807 -> 1533-1537)")
    lines.append("        assert_eq!(canonical_type(226), 227);")
    lines.append("        assert_eq!(canonical_type(1803), 1533);")
    lines.append("        assert_eq!(canonical_type(1807), 1537);")
    lines.append("        assert_eq!(canonical_type(1), 1);")
    lines.append("        // Infected-seed shoot speed (G3-7): Item.cs:2051-2054")
    lines.append("        assert_eq!(shoot_speed_for_seed(&ITEMS[66], false), 4.0);")
    lines.append("        assert!((shoot_speed_for_seed(&ITEMS[66], true) - 8.8).abs() < 1e-3);")
    lines.append("    }")
    lines.append("")
    lines.append("    // Audit 4 c5922/c5923 — the `Item.color` column (Item.cs:1600/1614/")
    lines.append("    // 2028/4164/4204/4546/9438/23336/24285/33220; ResetStats :41195).")
    lines.append("    #[test]")
    lines.append("    fn test_audit4_item_color_column() {")
    lines.append("        assert_eq!(ITEMS[22].color, Some([160, 145, 130, 110])); // Iron Bar :1600")
    lines.append("        assert_eq!(ITEMS[23].color, Some([0, 80, 255, 100])); // Gel :1614")
    lines.append("        assert_eq!(ITEMS[65].color, Some([150, 150, 150, 0])); // Starfury :2028")
    lines.append("        assert_eq!(ITEMS[319].color, Some([123, 167, 163, 255])); // :4546")
    lines.append("        for id in [282u16, 286, 823, 3002, 3112, 4776] {")
    lines.append("            assert_eq!(ITEMS[id as usize].color, Some([255, 255, 255, 0]), \"id {id}\");")
    lines.append("        }")
    lines.append("        assert_eq!(ITEMS[2].color, None); // ResetStats color = default :41195")
    lines.append("        // live player-colour rows: ItemDef.color is None, source in PLAYER_COLOR")
    lines.append("        assert_eq!(player_color_source(269), Some(PlayerColorSource::Shirt)); // :4008")
    lines.append("        assert_eq!(player_color_source(270), Some(PlayerColorSource::Pants)); // :4014")
    lines.append("        assert_eq!(player_color_source(271), Some(PlayerColorSource::Hair)); // :4020")
    lines.append("        for id in [5104u16, 5105, 5106] {")
    lines.append("            assert_eq!(player_color_source(id), Some(PlayerColorSource::Hair), \"id {id}\"); // :34619")
    lines.append("        }")
    lines.append("        assert_eq!(player_color_source(5136), Some(PlayerColorSource::Skin)); // :34843")
    lines.append("        assert_eq!(player_color_source(5305), Some(PlayerColorSource::Skin)); // :35638")
    lines.append("        assert_eq!(player_color_source(22), None);")
    lines.append("        assert_eq!(PLAYER_COLOR.len(), 8);")
    lines.append("        // 226 -> 227 re-point (`Item.cs:3747-3749`): the row takes 227's")
    lines.append("        // data and name (`Item.Name` reads `type`, 227 = Restoration Potion).")
    lines.append("        assert!(same_except_id(&ITEMS[226], &ITEMS[227]));")
    lines.append("        assert_eq!(ITEMS[226].name, \"Restoration Potion\");")
    lines.append("    }")
    lines.append("")
    lines.append("    // A10-0018 — walls/fences and platforms are materials: the reverse-recipe")
    lines.append("    // passes (Recipe.cs:16648-16694, called at :15148-15149) put the crafted")
    lines.append("    // wall/platform into requiredItem[0] (:16657/:16681), so")
    lines.append("    // UpdateWhichItemsAreMaterials (:15224) marks it in ItemID.Sets.IsAMaterial.")
    lines.append("    #[test]")
    lines.append("    fn test_a10_0018_reverse_recipe_walls_and_platforms_are_materials() {")
    lines.append("        // Dirt Wall 30, Wood Wall 93, Wood Platform 94, Blue Brick Platform 1384,")
    lines.append("        // Copper Plating Wall 2432, Cactus Platform 2744, Crystal Block Wall 3238,")
    lines.append("        // Lunar Brick Wall 3472, Stone Platform 4416, Shimmer Fall Wall 5494.")
    lines.append("        for &id in &[30u16, 93, 94, 130, 1384, 2432, 2744, 3238, 3472, 4416, 4486, 5494] {")
    lines.append("            assert!(ITEMS[id as usize].material, \"id {id} wall/platform must be material\");")
    lines.append("        }")
    lines.append("        // Explicit `material = false` overrides stay non-material: coins 71-74")
    lines.append("        // (Item.cs:2098/2117/2136/2154), Mechanical Eye/Worm/Skull 544/556/557")
    lines.append("        // (:6802/:6906/:6917); 3665 Fake Chest is only a recipe result.")
    lines.append("        for &id in &[71u16, 72, 73, 74, 544, 556, 557, 3665] {")
    lines.append("            assert!(!ITEMS[id as usize].material, \"id {id} stays non-material\");")
    lines.append("        }")
    lines.append("        // 1042 recipe ingredients + 308 reverse-recipe wall/platform ids = 1350")
    lines.append("        assert_eq!(ITEMS.iter().filter(|d| d.material).count(), 1350);")
    lines.append("    }")
    lines.append("}")
    return "\n".join(lines)


def emit(rows, names, net_defaults, on_created, registrations, variant_rows,
         food_ids, deprecated_ids, bait_rare3, multi_flags, redirects,
         seed_overrides, player_colors):
    parts = []
    parts.append("// @generated by tools/GenItemData from the decompiled Terraria sources.")
    parts.append("// Do not edit by hand.")
    parts.append("")
    parts.append("//! Per-id item defaults — the effective result of `Item.SetDefaults(type)`")
    parts.append("//! on a fresh item (`Item.cs:40853-41116`): `ResetStats` stock")
    parts.append("//! (`:41134-41241`), the `SetDefaults1-5` / `SetFoodDefaults` case bodies,")
    parts.append("//! the `DefaultTo*` helpers and the dispatcher epilogue (`:40903-41116`),")
    parts.append("//! plus `netDefaults` (`:1206-1362`), `OnCreated` (`:41126-41132`) and the")
    parts.append("//! `ItemVariants` tables (`ItemVariants.cs:110-147`). Regenerate with")
    parts.append("//! `python tools/GenItemData/gen.py` — a second run must produce an empty")
    parts.append("//! diff. Never hand-edit.")
    parts.append("")
    parts.append("use crate::registry::DamageClass;")
    parts.append("")
    parts.append(STRUCT_TEMPLATE)
    parts.append("")
    parts.append("/// `ITEMS[id]` — the effective defaults for every vanilla item id")
    parts.append("/// 0..%d (`ItemID.Count = 6196`, `ItemID.cs:13936`)." % (ITEM_COUNT - 1))
    parts.append("pub static ITEMS: [ItemDef; %d] = [" % ITEM_COUNT)
    parts.extend(emit_rows(rows, names, multi_flags))
    parts.append("];")
    parts.append("")
    parts.append(emit_names(names))
    parts.append("")
    parts.append(emit_net_defaults(net_defaults))
    parts.append("")
    parts.append(emit_on_created(on_created))
    parts.append("")
    parts.append(emit_redirects(redirects))
    parts.append("")
    parts.append(emit_player_color(player_colors))
    parts.append("")
    parts.append(emit_seed_overrides(seed_overrides))
    parts.append("")
    parts.append(emit_variant_tables(registrations, variant_rows))
    parts.append("")
    parts.append(emit_test_module(SPOT_CHECKS, food_ids, deprecated_ids,
                                  bait_rare3, variant_rows))
    parts.append("")
    return "\n".join(parts)


def run_pipeline(out_path):
    """Full parse+build+emit; returns the parsed rows (test entry point)."""
    global OUT
    saved = OUT
    OUT = out_path
    try:
        return _main_inner()
    finally:
        OUT = saved


def _first_diff(current, want):
    """First differing line of two generated files, for a readable failure."""
    want_lines = want.splitlines()
    cur_lines = current.splitlines()
    for i in range(max(len(want_lines), len(cur_lines))):
        a = cur_lines[i] if i < len(cur_lines) else "<missing>"
        b = want_lines[i] if i < len(want_lines) else "<missing>"
        if a != b:
            return i + 1, a, b
    return None


def check(out_path):
    """Regenerate to a scratch path and compare with the committed files.

    ``--check`` (S1-F-17): the freezer for the 6 196-row table *and* the
    SoundID style table it writes (G3-6 — `ItemDef.use_sound` is an index into
    `soundid.rs`, so a `SoundID.cs` reorder that shifts every index must fail
    the check too). A fresh run must reproduce both committed files
    byte-for-byte. Exits 1 on drift (0 = up to date), exactly like
    `tools/gen_recipes.py --check`.
    """
    with tempfile.TemporaryDirectory(prefix="genitemdata-check-") as tmp:
        fresh = Path(tmp) / "itemdata.rs"
        run_pipeline(fresh)
        want = fresh.read_text(encoding="utf-8")
        want_sound = (Path(tmp) / "soundid.rs").read_text(encoding="utf-8")
    current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
    diff = _first_diff(current, want)
    if diff is not None:
        i, a, b = diff
        print("%s is out of date - rerun tools/GenItemData/gen.py" % OUT)
        print("first difference at line %d:" % i)
        print("  committed: %s" % a[:160])
        print("  generated: %s" % b[:160])
        return 1
    current_sound = (SOUNDID_OUT.read_text(encoding="utf-8")
                     if SOUNDID_OUT.exists() else "")
    diff = _first_diff(current_sound, want_sound)
    if diff is not None:
        i, a, b = diff
        print("%s is out of date - rerun tools/GenItemData/gen.py" % SOUNDID_OUT)
        print("first difference at line %d:" % i)
        print("  committed: %s" % a[:160])
        print("  generated: %s" % b[:160])
        return 1
    print("check ok (%d rows, %d bytes; soundid %d styles)"
          % (ITEM_COUNT, len(want), len(want_sound.splitlines())))
    return 0


def main():
    if "--check" in sys.argv[1:]:
        sys.exit(check(OUT))
    if "--soundid" in sys.argv[1:]:
        regenerate_soundid()
        return
    _main_inner()


def regenerate_soundid():
    """Regenerate ONLY `crates/tr-app/src/soundid.rs` (`--soundid`).

    The item table half of this pipeline parses the 1.4.6.2 decompiled
    `Item.cs`; the SoundID table is independent
    (`ID/SoundID.cs` only), so it can be refreshed without touching
    `itemdata.rs`.
    """
    global _SOUND_STYLES, _SOUND_BY_NAME
    _SOUND_STYLES, _SOUND_BY_NAME = parse_soundid()
    SOUNDID_OUT.write_text(emit_soundid(_SOUND_STYLES), encoding="utf-8", newline="\r\n")
    print("wrote %s (%d styles)" % (SOUNDID_OUT, len(_SOUND_STYLES)))


def emit_soundid(styles):
    """`crates/tr-app/src/soundid.rs` — the SoundID style table (S1-E-21 wave A).

    One row per `LegacySoundStyle` field initializer in source order
    (`SoundID.cs:162-1178`); `ItemDef.use_sound` indexes into it. The
    trackable rows carry the `Sounds/Custom/` asset base name; the legacy
    rows resolve to `Sounds/Item_<style>` etc. app-side.
    """
    lines = []
    lines.append("// @generated by tools/GenItemData from the decompiled Terraria sources.")
    lines.append("// Do not edit by hand.")
    lines.append("")
    lines.append("//! `Terraria.ID.SoundID`'s `LegacySoundStyle` fields, in source order")
    lines.append("//! (`SoundID.cs:162-1178`, the `LegacySoundStyle` field initializers) — S1-E-21")
    lines.append("//! wave A. `ItemDef.use_sound` indexes this table. Regenerate with")
    lines.append("//! `python tools/GenItemData/gen.py`.")
    lines.append("")
    lines.append("/// One `LegacySoundStyle` field (`SoundID.cs`): the legacy `(SoundId, Style)`")
    lines.append("/// pair, the variation count, the baked `Volume`/`PitchVariance`")
    lines.append("/// (`WithVolume`/`WithVolumePerceived`/`WithPitchVariance`), the `SoundType`")
    lines.append("/// (0 Sound / 1 Ambient / 2 Music), the trackable asset base name")
    lines.append("/// (`Some` ⇔ `SoundId == 42`, `LegacySoundStyle.IsTrackable`) and the")
    lines.append("/// `LegacySoundStyle.MaxTrackedInstances` cap (`CreateTrackable`'s")
    lines.append("/// `maxInstances`, 0 = uncapped — only `DD2_FlameburstTowerShot` is non-zero).")
    lines.append("#[derive(Clone, Copy, Debug, PartialEq)]")
    lines.append("pub struct SoundStyleDef {")
    lines.append("    pub name: &'static str,")
    lines.append("    pub sound_id: u8,")
    lines.append("    pub style: i32,")
    lines.append("    pub variations: u8,")
    lines.append("    pub volume: f32,")
    lines.append("    pub pitch_variance: f32,")
    lines.append("    pub sound_type: u8,")
    lines.append("    pub trackable: Option<&'static str>,")
    lines.append("    /// `LegacySoundStyle.MaxTrackedInstances` (`Audio/LegacySoundStyle.cs:18,34`);")
    lines.append("    /// 0 = no cap. Fed by `CreateTrackable(name, variations, type, maxInstances)`.")
    lines.append("    pub max_instances: u8,")
    lines.append("}")
    lines.append("")
    lines.append("/// The %d styles in source order (`ItemDef.use_sound`'s index space)." % len(styles))
    lines.append("pub static SOUND_STYLES: [SoundStyleDef; %d] = [" % len(styles))
    for st in styles:
        track = "None" if st["trackable"] is None else "Some(%s)" % rust_str(st["trackable"])
        lines.append(
            "    SoundStyleDef { name: %s, sound_id: %d, style: %d, variations: %d, "
            "volume: %s, pitch_variance: %s, sound_type: %d, trackable: %s, "
            "max_instances: %d },"
            % (rust_str(st["name"]), st["sound_id"], st["style"], st["variations"],
               rust_float(st["volume"]), rust_float(st["pitch_variance"]),
               st["sound_type"], track, st["max_instances"]))
    lines.append("];")
    lines.append("")
    # The `(sound_id, style)` ambiguity guard (a19-xref-soundid-4). Emitted from
    # the generator so `--check` reproduces it and a regeneration cannot drop it.
    lines.extend("""#[cfg(test)]
mod tests {
    use super::SOUND_STYLES;

    /// `(sound_id, style)` is not a unique key: C# declares volume/pitch override
    /// variants of the same legacy pair (`SoundID.cs:442`/`:840`, `:482`/`:1098`/`:1100`,
    /// `:484`/`:1140`, `:534`/`:816`, `:640`/`:642`, `:866`/`:996`, `:868`/`:998`).
    /// Consumers resolve a style with `.position(|s| s.sound_id == .. && s.style == ..)`,
    /// which collapses each group to its **first** row (the plain one); this pins that
    /// order so a reorder of the generated table fails loudly instead of silently
    /// selecting a variant (`a19-xref-soundid-4`).
    #[test]
    fn ambiguous_sound_id_style_keys_resolve_to_the_plain_row_first() {
        let groups: &[&[(u8, i32, &str)]] = &[
            &[(2, 14, "Item14"), (2, 14, "DD2_GoblinBomb")],
            &[(2, 34, "Item34"), (2, 34, "FoxparksFlame"), (2, 34, "LeafBlower")],
            &[(2, 35, "Item35"), (2, 35, "BellHurt")],
            &[(2, 60, "Item60"), (2, 60, "MysticBloom")],
            &[(2, 113, "Item113"), (2, 113, "Item113_Quiet")],
            &[(42, 29, "DD2_BetsyFireballShot"), (42, 29, "DD2_BetsysWrathShot")],
            &[(42, 32, "DD2_BetsyFireballImpact"), (42, 32, "DD2_BetsysWrathImpact")],
        ];

        for group in groups {
            let (sound_id, style, _) = group[0];
            let hits: Vec<&str> = SOUND_STYLES
                .iter()
                .filter(|s| s.sound_id == sound_id && s.style == style)
                .map(|s| s.name)
                .collect();
            let expected: Vec<&str> = group.iter().map(|(_, _, name)| *name).collect();
            assert_eq!(
                hits, expected,
                "({sound_id}, {style}) rows changed order; a `.position()` lookup now selects a different row"
            );
        }

        // ...and these seven keys are the only duplicated pairs in the table.
        let mut keys: Vec<(u8, i32)> = SOUND_STYLES.iter().map(|s| (s.sound_id, s.style)).collect();
        keys.sort_unstable();
        let mut duplicated = Vec::new();
        let mut i = 0;
        while i < keys.len() {
            let mut j = i + 1;
            while j < keys.len() && keys[j] == keys[i] {
                j += 1;
            }
            if j - i > 1 {
                duplicated.push(keys[i]);
            }
            i = j;
        }
        assert_eq!(
            duplicated,
            vec![(2, 14), (2, 34), (2, 35), (2, 60), (2, 113), (42, 29), (42, 32)],
            "the set of duplicated (sound_id, style) keys changed"
        );
    }
}""".splitlines())
    return "\n".join(lines)


def _main_inner():
    global _SOUND_STYLES, _SOUND_BY_NAME
    _SOUND_STYLES, _SOUND_BY_NAME = parse_soundid()
    item_lines = read_lines(ITEM_CS)
    itemid_text = "\n".join(read_lines(ITEMID_CS))
    count = re.search(r"(?:ItemID\.)?\bCount = (\d+);", itemid_text)
    if not count or int(count.group(1)) != ITEM_COUNT:
        fail("ItemID.cs", 1, "ItemID.Count mismatch")
    ids = {
        "ItemID": parse_id_consts(ITEMID_CS, "ItemID"),
        "AmmoID": parse_id_consts(AMMOID_CS, "AmmoID"),
        "ProjectileID": parse_id_consts(PROJECTILEID_CS, "ProjectileID"),
        "BuffID": parse_id_consts(BUFFID_CS, "BuffID"),
        "TileID": parse_id_consts(TILEID_CS, "TileID"),
        "WallID": parse_id_consts(WALLID_CS, "WallID"),
        "ItemRarityColor": parse_rarity_enum(),
    }
    prices = parse_named_prices(item_lines)
    is_food = parse_bool_set(itemid_text, "Sets.IsFood", "ItemID.cs")
    is_drill = parse_bool_set(itemid_text, "Sets.IsDrill", "ItemID.cs")
    is_chainsaw = parse_bool_set(itemid_text, "Sets.IsChainsaw", "ItemID.cs")
    deprecated = parse_bool_set(itemid_text, "Sets.Deprecated", "ItemID.cs")
    dye_ids, hairdye_ids = parse_dye_shader_ids()
    tables = {
        "projhook": parse_projhook_set(),
        "is_food": is_food,
        "is_drill": is_drill,
        "is_chainsaw": is_chainsaw,
        "deprecated": deprecated,
        "dye_ids": dye_ids,
        "hairdye_ids": hairdye_ids,
    }
    parsed = {}
    for name, signature in METHOD_SPANS:
        # The spans are resolved from the source itself: the decompiled file's
        # line numbers are a formatting artifact (blank-line / attribute churn),
        # so a hardcoded table drifts silently. `find_method_span` returns
        # (header_index, index_past_closing_brace), both 0-based.
        lo, hi = find_method_span(item_lines, signature, "Item.cs")
        parsed[name] = parse_stmts(item_lines, lo + 1, hi - 1, "Item.cs")
    epi_lo, epi_hi = find_method_span(
        item_lines, "public void SetDefaults(int Type, ItemVariant variant = null)", "Item.cs")
    # The dispatcher head (variant/negative guards + the SetDefaults1..5 routing
    # chain, documented by `route_method`) is not interpreted; the epilogue
    # starts with the first statement after `SetDefaults5(type);`.
    route = next((k for k in range(epi_lo, epi_hi)
                  if item_lines[k].strip() == "SetDefaults5(type);"), None)
    if route is None:
        fail("Item.cs", epi_lo + 1, "cannot locate the SetDefaults5(type); routing call")
    start = route + 1
    while start < epi_hi and item_lines[start].strip() in ("", "{", "}"):
        start += 1
    parsed["epilogue"] = parse_stmts(item_lines, start, epi_hi - 1, "Item.cs")
    registrations = parse_variant_registrations()
    by_value = {}
    for const_name, value in ids["ItemID"].items():
        if 0 <= value < ITEM_COUNT:
            by_value.setdefault(value, const_name)
    if len(by_value) != ITEM_COUNT:
        fail("ItemID.cs", 1, "expected %d in-range const names, got %d"
             % (ITEM_COUNT, len(by_value)))
    names = [by_value[i] for i in range(ITEM_COUNT)]
    (rows, all_variants, deviations, material_written, redirects, seed_overrides,
     player_colors) = build_rows(parsed, tables, ids, prices, is_food, names)
    # A10-0079 — `ItemDef.name` is the en-US `ItemName.*` display name; the
    # identifier split / NAME_OVERRIDES remain only for rows without a row
    # (and for deprecated rows, which carry id 0's "None").
    item_names = parse_item_names()
    for item_id, row in enumerate(rows):
        ident = row["name"]
        row["name"] = (item_names.get(ident)
                       or NAME_OVERRIDES.get(item_id, display_split(ident)))
    material_set = compute_material(rows, itemid_text, ids)
    for i in range(ITEM_COUNT):
        if not material_written[i]:
            rows[i]["material"] = i in material_set
    # restore rows' material sentinel: the pre-branch value is IsAMaterial[id]
    for vr in all_variants:
        ops = vr[2]
        for j, (op, field, value) in enumerate(ops):
            if value == "__MATERIAL__":
                ops[j] = (op, field, vr[0] in material_set)
    for (item_id, line, what) in deviations:
        print("DEVIATION: Item.cs:%d id %d: %s (base value kept)" % (line, item_id, what))

    multi_flags = []
    for item_id, row in enumerate(rows):
        derive_class(row, item_id, multi_flags)  # range/range checks happen in emit
    if multi_flags:
        fail("Item.cs", 1, "items with multiple damage-class flags need a "
             "derivation order decision: %s" % multi_flags[:10])
    for (item_id, _checks) in SPOT_CHECKS:
        SPOT_NAMES[item_id] = names[item_id]
    # sanity: the bait ladder really landed (bait >= 50 → rare 3)
    bait_rare3 = [i for i in range(ITEM_COUNT) if rows[i]["bait"] >= 50]
    for i in bait_rare3:
        if rows[i]["rare"] != 3:
            fail("Item.cs", 48840, "bait ladder did not set rare 3 for id %d" % i)
    if not bait_rare3:
        fail("Item.cs", 48840, "no bait >= 50 rows — ladder broken?")

    text = emit(rows, names, parse_net_defaults(item_lines),
                parse_on_created(item_lines), registrations, all_variants,
                is_food, [d for d in deprecated if 0 <= d < ITEM_COUNT],
                bait_rare3, multi_flags, redirects, seed_overrides, player_colors)
    _last_variants = all_variants
    OUT.write_text(text, encoding="utf-8", newline="\r\n")
    # The SoundID table rides the same pipeline (S1-E-21 wave A): written next
    # to OUT so a scratch run (`run_pipeline`/`check`) never touches the tree.
    sound_path = OUT.parent / "soundid.rs"
    sound_text = emit_soundid(_SOUND_STYLES)
    sound_path.write_text(sound_text, encoding="utf-8", newline="\r\n")
    print("wrote %s (%d styles)" % (sound_path, len(_SOUND_STYLES)))
    print("wrote %s (%d bytes, %d rows, %d variant rows, %d material ids)"
          % (OUT, len(text), ITEM_COUNT, len(all_variants), len(material_set)))
    return rows, all_variants


if __name__ == "__main__":
    main()


