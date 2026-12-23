"""Generate `crates/tr-app/src/itemdata.rs` from the decompiled Terraria sources.

The vanilla item defaults are `Item.SetDefaults` (dispatcher `Item.cs:48663-48926`),
`ResetStats` (`Item.cs:48944-49051`, the stock defaults), the five case tables
`SetDefaults1-5` (~40 000 lines of case data), `SetFoodDefaults`
(`Item.cs:48040-48393`), the `DefaultTo*`/`SetShopValues` helpers
(`Item.cs:27651-48652`), the dispatcher epilogue (`Item.cs:48713-48925`),
`netDefaults` (`Item.cs:1211-1367`), `OnCreated` (`Item.cs:48936-48942`) and
`ItemVariants` (`GameContent/Items/ItemVariants.cs:109-146`). They are extracted
mechanically here so the Rust port can never drift from the decompiled source.
`itemdata.rs` is generated: never hand-edit it, re-run this script instead
(`python tools/GenItemData/gen.py` from the repo root); a second run must produce
an empty diff. `python tools/GenItemData/gen.py --check` verifies the committed
table is current (exits 1 on drift, S1-F-17).

Supported statement forms (the parser fails loudly on anything it does not know,
naming `Item.cs:<line>`, so a source change cannot be silently dropped):

  * `this.FIELD = RHS;`                          field assignment
      RHS: int / float (`5f`, `0.9f`) / bool literal
           `Item.sellPrice(p, g, s, c)` / `Item.buyPrice(...)`   (`Item.cs:49417-49425`)
           `this.<namedPrice>` (readonly price fields, `Item.cs:71-79`)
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
import re
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent.parent
DEC = ROOT / "decompiled" / "Terraria"
OUT = ROOT / "crates" / "tr-app" / "src" / "itemdata.rs"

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
PROJECTILE_CS = DEC / "Projectile.cs"
RECIPE_CS = DEC / "Recipe.cs"
ITEMVARIANTS_CS = DEC / "GameContent" / "Items" / "ItemVariants.cs"
DYE_INIT_CS = DEC / "Initializers" / "DyeInitializer.cs"

ITEM_COUNT = 6196  # ItemID.cs:14861 — re-verified in main()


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


def parse_int_set_values(itemid_text, expr, src):
    """`Sets.NAME = Sets.Factory.CreateIntSet(default, k1, v1, ...);` → values ≥ 0."""
    name = expr.split(".")[-1]
    m = re.search(r"\b" + re.escape(name) + r"\s*=\s*(?:Sets\.)?Factory\.CreateIntSet\(\s*(-?\d+)\s*,"
                  r"([^)]*)\);", itemid_text)
    if not m:
        fail(src, 1, "cannot find int set " + expr)
    nums = [int(x) for x in m.group(2).split(",") if x.strip()]
    if len(nums) % 2:
        fail(src, 1, "odd entry count in int set " + expr)
    return [v for (k, v) in zip(nums[0::2], nums[1::2]) if v >= 0]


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

    def apply_mods(st, rhs):
        # chained .WithVolume / .WithVolumePerceived / .WithPitchVariance
        for m in re.finditer(r"\.(WithVolume|WithVolumePerceived|WithPitchVariance)\(([^)]*)\)", rhs):
            kind, arg = m.group(1), num(m.group(2))
            if kind == "WithVolume":
                st["volume"] = arg
            elif kind == "WithVolumePerceived":
                st["volume"] = arg ** 1.6608999967575073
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


def price_value(kind, args, src, line):
    """Port of `Item.sellPrice`/`Item.buyPrice` (Item.cs:49417-49425).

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
    """`private readonly int NAME = sellPrice(...);` (Item.cs:71-79) → values."""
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
    # Only the XNA `Color` struct is still unprovisioned: its writes are
    # `new Color(...)` / `Main.player[..].shirtColor`, which the scalar
    # expression evaluator cannot represent. Every scalar field written by
    # the parsed ranges is now a real `ItemDef` column (G3-1..G3-4, G3-10).
    # `check_assignable` below makes the parser *fail loudly* on any
    # `this.F =` write that is neither provisioned nor listed here (G3-5).
    "color": "Microsoft.Xna.Framework.Color not provisioned",
}

SKIP_CALLS = {
    "RebuildTooltip": "tooltip rebuild — no tooltip data in ItemDef",
    # Item.cs:48919 — the 1803-1807 redirect runs generator-side
    # (`_cond_redirect` copies the final row of 1533+type-1803); the C# call
    # itself must not execute in the interpreter.
    "SetDefaults": "runtime re-default — redirect handled generator-side",
    # Item.cs:48924 — Deprecated ids become air; `_cond_deprecated` zeroes the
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
        # Item.cs:48392)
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
    # Item.cs:48917-48920 — full SetDefaults(1533 + type - 1803); resolved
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
        ctx.deprecated_hit = True  # TurnToAir ⇒ SetDefaults(0), Item.cs:49884-48990


def _cond_infected(ctx, type_value, body, src, line):
    # `if (Main.infectedSeed) { this.shootSpeed *= 2.2f; }` (Item.cs:2180-2183).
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
    """`SetShopValues(ItemRarityColor rarity, int coinValue)` — Item.cs:48585-48589."""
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
    """Item.cs:48612-48617."""
    ctx.row["width"] = _arg(args, named, "newwidth", 0, 24, env, src, line)
    ctx.row["height"] = _arg(args, named, "newheight", 1, 24, env, src, line)
    ctx.row["accessory"] = True


def h_DefaultToInfoAccessory(ctx, type_value, args, named, src, line, env):
    """Item.cs:48619-48623."""
    h_DefaultToAccessory(ctx, type_value, args, named, src, line, env)
    ctx.row["hasVanityEffects"] = True


def h_DefaultToGuitar(ctx, type_value, args, named, src, line, env):
    """Item.cs:48625-48633 (UseSound not provisioned)."""
    ctx.row["width"] = _arg(args, named, "newwidth", 0, 24, env, src, line)
    ctx.row["height"] = _arg(args, named, "newheight", 1, 24, env, src, line)
    ctx.row["autoReuse"] = True
    ctx.row["holdStyle"] = 5
    ctx.row["useStyle"] = 12
    ctx.row["useTime"] = 12
    ctx.row["useAnimation"] = 12


def h_DefaultToMusicBox(ctx, type_value, args, named, src, line, env):
    """Item.cs:48635-48652."""
    ctx.row["useStyle"] = 1
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True
    ctx.row["createTile"] = 139
    ctx.row["placeStyle"] = eval_expr(args[0], env, src, line)
    ctx.row["width"] = 24
    ctx.row["height"] = 24
    ctx.row["rare"] = 4
    ctx.row["value"] = 100000
    ctx.row["accessory"] = True
    ctx.row["hasVanityEffects"] = True
    ctx.row["vanity"] = True


def h_DefaultToQuestFish(ctx, type_value, args, named, src, line, env):
    """Item.cs:27651-27657."""
    ctx.row["questItem"] = True
    ctx.row["width"] = 26
    ctx.row["height"] = 26
    ctx.row["rare"] = -11


def h_DefaultToGolfBall(ctx, type_value, args, named, src, line, env):
    """Item.cs:35444-35460."""
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    _set_sound(ctx, "Item1")
    ctx.row["useStyle"] = 1
    ctx.row["shootSpeed"] = 12.0
    ctx.row["width"] = 18
    ctx.row["height"] = 20
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 15
    ctx.row["noUseGraphic"] = True   # :35454
    ctx.row["noMelee"] = True        # :35455
    ctx.row["value"] = 0
    ctx.row["accessory"] = True
    h_SetShopValues(ctx, type_value, ["ItemRarityColor.Green2", "Item.buyPrice(0, 1)"],
                    {}, src, line, env)
    ctx.row["hasVanityEffects"] = True


def h_DefaultToBanner(ctx, type_value, args, named, src, line, env):
    """Item.cs:47753-47758."""
    h_SetShopValues(ctx, type_value, ["ItemRarityColor.Blue1", "1000"], {}, src, line, env)
    h_DefaultToPlaceableTile(ctx, type_value, ["(ushort)91", args[0] if args else "0"],
                             {}, src, line, env)
    ctx.row["width"] = 10
    ctx.row["height"] = 24


def h_DefaultToMonolith(ctx, type_value, args, named, src, line, env):
    """Item.cs:47761-47768."""
    h_DefaultToPlaceableTile(ctx, type_value, [args[0]], {"tileStyleToPlace": args[1]}
                             if len(args) > 1 else {}, src, line, env)
    ctx.row["width"] = 22
    ctx.row["height"] = 32
    ctx.row["accessory"] = True
    ctx.row["vanity"] = True


def h_DefaultToBomb(ctx, type_value, args, named, src, line, env):
    """Item.cs:47770-47783."""
    ctx.row["useStyle"] = 1
    ctx.row["shootSpeed"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    _set_sound(ctx, "Item1")
    ctx.row["width"] = 8
    ctx.row["height"] = 28
    ctx.row["consumable"] = True
    ctx.row["useAnimation"] = 40
    ctx.row["useTime"] = 40
    ctx.row["noUseGraphic"] = True   # :47781
    ctx.row["noMelee"] = True        # :47782


def h_DefaultToVoiceOverrideAccessory(ctx, type_value, args, named, src, line, env):
    """Item.cs:47785-47797 (UseSound = null)."""
    _set_sound(ctx, None)
    ctx.row["useStyle"] = 4
    ctx.row["useTurn"] = False
    ctx.row["useAnimation"] = 17
    ctx.row["useTime"] = 17
    ctx.row["width"] = 24
    ctx.row["height"] = 24
    ctx.row["accessory"] = True
    ctx.row["vanity"] = True
    ctx.row["voiceSlot"] = eval_expr(args[0], env, src, line)   # :47796


def h_DefaultToSolution(ctx, type_value, args, named, src, line, env):
    """Item.cs:47799-47808."""
    ctx.row["shoot"] = eval_expr(args[0], env, src, line) - 145
    ctx.row["ammo"] = env["ids"]["AmmoID"]["Solution"]
    ctx.row["width"] = 10
    ctx.row["height"] = 12
    ctx.row["value"] = price_value("buy", [0, 0, 15], src, line)
    ctx.row["rare"] = 3
    ctx.row["consumable"] = True


def h_DefaultToWhip(ctx, type_value, args, named, src, line, env):
    """Item.cs:47810-47826."""
    anim = _arg(args, named, "animationTotalTime", 4, 30, env, src, line)
    ctx.row["autoReuse"] = False
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = anim
    ctx.row["useTime"] = anim
    ctx.row["width"] = 18
    ctx.row["height"] = 18
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    _set_sound(ctx, "Item152")
    ctx.row["noMelee"] = True        # :47820
    ctx.row["summon"] = True
    ctx.row["noUseGraphic"] = True   # :47822
    ctx.row["damage"] = eval_expr(args[1], env, src, line)
    ctx.row["knockBack"] = eval_expr(args[2], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[3], env, src, line)


def h_DefaultToKite(ctx, type_value, args, named, src, line, env):
    """Item.cs:47828-47838."""
    ctx.row["width"] = 20
    ctx.row["height"] = 28
    h_DefaultToThrownWeapon(ctx, type_value, [args[0], "15", "8f"], {}, src, line, env)
    ctx.row["consumable"] = False
    ctx.row["ranged"] = False
    ctx.row["noUseGraphic"] = True   # :47835
    h_SetShopValues(ctx, type_value, ["ItemRarityColor.Blue1", "Item.buyPrice(0, 2)"], {},
                    src, line, env)
    ctx.row["createTile"] = 723


def h_DefaultToVanitypet(ctx, type_value, args, named, src, line, env):
    """Item.cs:47936-47949."""
    ctx.row["damage"] = 0
    _set_sound(ctx, "Item2")
    ctx.row["useStyle"] = 1
    ctx.row["width"] = 16
    ctx.row["height"] = 30
    ctx.row["useAnimation"] = 20
    ctx.row["useTime"] = 20
    ctx.row["rare"] = 3
    ctx.row["noMelee"] = True        # :47946
    ctx.row["value"] = price_value("sell", [0, 2], src, line)
    ctx.row["buffType"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)


def h_DefaultToSeaShell(ctx, type_value, args, named, src, line, env):
    """Item.cs:47966-47998 — includes the `switch (this.type)` placeStyle/value table."""
    ctx.row["useStyle"] = 1
    ctx.row["autoReuse"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["consumable"] = True
    ctx.row["createTile"] = 324
    ctx.row["width"] = 22
    ctx.row["height"] = 22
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
    """Item.cs:48000-48013."""
    ctx.row["useStyle"] = 1
    ctx.row["autoReuse"] = True
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["consumable"] = True
    ctx.row["width"] = 12
    ctx.row["height"] = 12
    ctx.row["noUseGraphic"] = True   # :48010
    ctx.row["makeNPC"] = eval_expr(args[0], env, src, line)
    ctx.row["createTile"] = 724


def h_DefaultToStaff(ctx, type_value, args, named, src, line, env):
    """Item.cs:48015-48022 (UseSound Item43)."""
    h_DefaultToMagicWeapon(ctx, type_value, [args[0], args[2], args[1], "true"], {},
                           src, line, env)
    ctx.row["mana"] = eval_expr(args[3], env, src, line)
    ctx.row["width"] = 40
    ctx.row["height"] = 40
    _set_sound(ctx, "Item43")


def h_DefaultToSpear(ctx, type_value, args, named, src, line, env):
    """Item.cs:48024-48038."""
    anim = eval_expr(args[2], env, src, line)
    ctx.row["useStyle"] = 5
    ctx.row["useAnimation"] = 31
    ctx.row["useTime"] = 31
    ctx.row["shootSpeed"] = eval_expr(args[1], env, src, line)
    ctx.row["width"] = 32
    ctx.row["height"] = 32
    _set_sound(ctx, "Item1")
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["noMelee"] = True        # :48034
    ctx.row["noUseGraphic"] = True   # :48035
    ctx.row["melee"] = True
    ctx.row["useAnimation"] = anim
    ctx.row["useTime"] = anim


def h_DefaultToMinecart(ctx, type_value, args, named, src, line, env):
    """Item.cs:48395-48400."""
    ctx.row["width"] = 36
    ctx.row["height"] = 26
    ctx.row["mountType"] = eval_expr(args[0], env, src, line)


def h_DefaultToPlaceableWall(ctx, type_value, args, named, src, line, env):
    """Item.cs:48402-48413."""
    ctx.row["useStyle"] = 1
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 7
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True
    ctx.row["createWall"] = eval_expr(args[0], env, src, line)
    ctx.row["width"] = 12
    ctx.row["height"] = 12


def h_SetWeaponValues(ctx, type_value, args, named, src, line, env):
    """Item.cs:48415-48420."""
    ctx.row["damage"] = eval_expr(args[0], env, src, line)
    ctx.row["knockBack"] = eval_expr(args[1], env, src, line)
    ctx.row["crit"] = _arg(args, named, "bonusCritChance", 2, 0, env, src, line)


def h_DefaultToBow(ctx, type_value, args, named, src, line, env):
    """Item.cs:48422-48428 (UseSound Item5)."""
    auto = bool(_arg(args, named, "hasAutoReuse", 2, False, env, src, line))
    h_DefaultToRangedWeapon(ctx, type_value,
                            ["1", "AmmoID.Arrow", args[0], args[1], "true" if auto else "false"],
                            {}, src, line, env)
    ctx.row["width"] = 14
    ctx.row["height"] = 30
    _set_sound(ctx, "Item5")


def h_DefaultToMagicWeapon(ctx, type_value, args, named, src, line, env):
    """Item.cs:48430-48440."""
    auto = bool(_arg(args, named, "hasAutoReuse", 3, False, env, src, line))
    ctx.row["autoReuse"] = auto
    ctx.row["useStyle"] = 5
    ctx.row["useAnimation"] = eval_expr(args[1], env, src, line)
    ctx.row["useTime"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[2], env, src, line)
    ctx.row["noMelee"] = True        # :48438
    ctx.row["magic"] = True


def h_DefaultToRangedWeapon(ctx, type_value, args, named, src, line, env):
    """Item.cs:48442-48453."""
    auto = bool(_arg(args, named, "hasAutoReuse", 4, False, env, src, line))
    ctx.row["autoReuse"] = auto
    ctx.row["useStyle"] = 5
    ctx.row["useAnimation"] = eval_expr(args[2], env, src, line)
    ctx.row["useTime"] = eval_expr(args[2], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["useAmmo"] = eval_expr(args[1], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[3], env, src, line)
    ctx.row["noMelee"] = True        # :48451
    ctx.row["ranged"] = True


def h_DefaultToThrownWeapon(ctx, type_value, args, named, src, line, env):
    """Item.cs:48455-48466."""
    auto = bool(_arg(args, named, "hasAutoReuse", 3, False, env, src, line))
    ctx.row["autoReuse"] = auto
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = eval_expr(args[1], env, src, line)
    ctx.row["useTime"] = eval_expr(args[1], env, src, line)
    ctx.row["shoot"] = eval_expr(args[0], env, src, line)
    ctx.row["shootSpeed"] = eval_expr(args[2], env, src, line)
    ctx.row["noMelee"] = True        # :48463
    ctx.row["ranged"] = True
    ctx.row["consumable"] = True


def h_DefaultToTorch(ctx, type_value, args, named, src, line, env):
    """Item.cs:48468-48484."""
    allow_water = bool(_arg(args, named, "allowWaterPlacement", 1, False,
                            env, src, line))
    ctx.row["flame"] = True          # :48470
    ctx.row["noWet"] = not allow_water  # :48471 `noWet = !allowWaterPlacement`
    ctx.row["holdStyle"] = 1
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True
    ctx.row["createTile"] = 4
    ctx.row["placeStyle"] = eval_expr(args[0], env, src, line)
    ctx.row["width"] = 10
    ctx.row["height"] = 12
    ctx.row["value"] = 60
    ctx.row["useStyle"] = 1
    ctx.row["useTurn"] = True
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10


def h_DefaultToPlaceableTile(ctx, type_value, args, named, src, line, env):
    """Item.cs:48486-48527 (the int overload delegates to the ushort one)."""
    ctx.row["createTile"] = eval_expr(args[0], env, src, line)
    ctx.row["placeStyle"] = _arg(args, named, "tileStyleToPlace", 1, 0, env, src, line)
    ctx.row["width"] = 14
    ctx.row["height"] = 14
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["useTurn"] = True
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True


def h_MakeUsableWithChlorophyteExtractinator(ctx, type_value, args, named, src, line, env):
    """Item.cs:48505-48513."""
    ctx.row["useStyle"] = 1
    ctx.row["useAnimation"] = 15
    ctx.row["useTime"] = 10
    ctx.row["chlorophyteExtractinatorConsumable"] = True
    ctx.row["autoReuse"] = True
    ctx.row["consumable"] = True


def h_DefaultToGolfClub(ctx, type_value, args, named, src, line, env):
    """1.4.6.2: `DefaultToGolfClub()` (Item.cs:40725-40735; UseSound = null).
    1.4.5.8 took `(newwidth, newheight)`; the size args are honoured when given."""
    if args or "newwidth" in named:
        ctx.row["width"] = _arg(args, named, "newwidth", 0, None, env, src, line)
        ctx.row["height"] = _arg(args, named, "newheight", 1, None, env, src, line)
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
    """1.4.6.2: `DefaultToLawnMower()` (Item.cs:40737-40745, UseSound Item23).
    1.4.5.8 took `(newwidth, newheight)`; the size args are honoured when given."""
    if args or "newwidth" in named:
        ctx.row["width"] = _arg(args, named, "newwidth", 0, None, env, src, line)
        ctx.row["height"] = _arg(args, named, "newheight", 1, None, env, src, line)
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
LEGACY_1458_SIZES = "@@LEGACY_SIZES@@"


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
# `Music Box (...)` labels, a few legacy misnames). Keyed by item id; applied
# at emit so redirect copies keep the source item's corrected name.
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
}


# ---------------------------------------------------------------------------
# ResetStats (Item.cs:48944-49051) — the stock defaults every row starts from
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
        "consumable": False,
        "createTile": -1,
        "createWall": -1,
        "damage": -1,
        "defense": 0,
        "lifeRegen": 0,   # Item.cs:49013 stock
        "healLife": 0,
        "holdStyle": 0,
        "knockBack": 0.0,
        "maxStack": 9999,   # Item.CommonMaxStack (Item.cs:49966)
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
        # ResetStats stock (Item.cs:48958-48986) — the sort fields.
        "questItem": False,
        "fishingPole": 0,
        "hairDye": -1,
        "makeNPC": 0,
        "dye": 0,
        "paint": 0,
        "paintCoating": 0,
        # ResetStats stock (Item.cs:49006 glowMask = -1) — the glow-sheet id.
        "glowMask": -1,
        "mech": False,
        "mountType": -1,
        "vanity": False,
        "width": 0,         # C# field defaults (not reset by ResetStats)
        "height": 0,
        # ResetStats sound stock (Item.cs:49027 UseSound = null, :48946
        # useSoundPitch = 0f). UseSound holds a SOUND_STYLES index or None.
        "UseSound": None,
        "useSoundPitch": 0.0,
        # The tooltip-lines-2 flags (W4-f28): ResetStats stock
        # (Item.cs:48951 hasVanityEffects=false, :48955 expert=false,
        # :48966 tileWand=-1, :48967 notAmmo=false,
        # :49008 chlorophyteExtractinatorConsumable=false).
        "expert": False,
        "hasVanityEffects": False,
        "tileWand": -1,
        "notAmmo": False,
        "chlorophyteExtractinatorConsumable": False,
        # G3 — the provisioned behaviour / equipment columns. Each value is the
        # C# instance-field default or the `ResetStats` stock line cited here
        # (Item.cs:48944-49048; `stringColor` is never reset, so its C# field
        # default 0 stands). sbyte-backed slots are stored as i16.
        "noMelee": False,          # :48990
        "noUseGraphic": False,     # :48991
        "noWet": False,            # :48985
        "shootsEveryUse": False,   # :49048
        "flame": False,            # :48973
        "sentry": False,           # :48950
        "DD2Summon": False,        # :48952
        "cartTrack": False,        # :48983
        "expertOnly": False,       # :48957
        "isAShopItem": False,      # :48956
        "buy": False,              # :49032
        "alpha": 0,                # :48994
        "voiceSlot": 0,            # :49045 (sbyte)
        "bonusTagDamage": 0,       # :48970
        "armorPenetration": 0,     # :48971
        "manaIncrease": 0,         # :48989
        "stringColor": 0,          # C# int field default
        "handOnSlot": -1,          # :49033 (sbyte)
        "handOffSlot": -1,         # :49034 (sbyte)
        "backSlot": -1,            # :49035 (sbyte)
        "frontSlot": -1,           # :49036 (sbyte)
        "shoeSlot": -1,            # :49037 (sbyte)
        "waistSlot": -1,           # :49038 (sbyte)
        "wingSlot": -1,            # :49039 (sbyte)
        "shieldSlot": -1,          # :49040 (sbyte)
        "neckSlot": -1,            # :49041 (sbyte)
        "faceSlot": -1,            # :49042 (sbyte)
        "balloonSlot": -1,         # :49043 (sbyte)
        "beardSlot": -1,           # :49044 (sbyte)
    }


# ---------------------------------------------------------------------------
# Method routing (dispatcher Item.cs:48689-48712)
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
    """The dispatcher's routing chain (Item.cs:48685-48712)."""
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


# Pseudocode (build_rows — the whole dispatcher, Item.cs:48663-48926, per id):
#     row ← stock defaults (ResetStats)
#     row.material ← IsAMaterial[id]                      (:48684, placeholder pass)
#     if id == 0: row.stack ← 0                           (:48685-48688)
#     route: id==0 → nothing; IsFood → SetFoodDefaults;   (:48689-48712)
#            else SetDefaults1..5 by range — run the case body
#     run the epilogue statements                          (:48713-48925)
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
    epilogue = parsed["epilogue"]
    for item_id in range(ITEM_COUNT):
        ctx = Ctx(ids, prices, tables)
        ctx.methods = parsed
        ctx.row = stock_row()
        ctx.row["type"] = item_id
        if item_id == 0:
            # dispatcher `if (this.type == 0) this.stack = 0;` (Item.cs:48685-48688)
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
        # and deprecated (TurnToAir) copies keep "None" (id 0's name)
        ctx.row.setdefault("name", names[item_id])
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
    return rows, all_variants, deviations, material_written, redirects, seed_overrides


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
            `RequireGroup(RecipeGroups.X);` → all group members are ingredients
            `createItem.SetDefaults(ARG);` → remember the crafted id
            `AddRecipe();` → close the recipe (create, [ingredients])
            anything else mentioning requiredItem/createItem/RequireGroup → fail
        returns (direct ids, used-group members, [(create, [ingredients])])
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

    def resolve(arg, line):
        arg = arg.strip()
        if re.match(r"^\d+$", arg):
            return [int(arg)]
        if arg.startswith("ItemID.Sets.TextureCopyLoad["):
            return list(texture_copy_load)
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
        m = re.match(r"(?:(?:Recipe\.)?currentRecipe\.)?requiredItem\[\d+\]\.SetDefaults\((.*)\);", s)
        if m:
            for item in resolve(m.group(1), line):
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
            recipes.append((cur_create[0], cur_ings[0] or []))
            cur_create[0] = 0
            cur_ings[0] = None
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


def compute_material(rows, itemid_text, ids):
    """The full IsAMaterial set (Recipe.cs:15205-15239 semantics)."""
    recipe_lines = read_lines(RECIPE_CS)
    groups = parse_recipe_groups(recipe_lines)
    texture_copy_load = parse_int_set_values(itemid_text, "Sets.TextureCopyLoad", "ItemID.cs")
    # scan ONLY the SetupRecipes body (Recipe.cs:604-15160) — the whole file
    # would feed class field declarations into the statement scan.
    lo, hi = find_method_span(recipe_lines, "public static void SetupRecipes()", "Recipe.cs")
    direct, group_members, recipes = scan_recipes(
        recipe_lines[lo + 1:hi - 1], groups, ids, texture_copy_load)
    tileid_text = "\n".join(read_lines(TILEID_CS))
    platforms = parse_bool_set(tileid_text, "Sets.Platforms", "TileID.cs")

    def create_tile(item_id):
        v = rows[item_id]["createTile"]
        return v if v >= 0 else None

    def create_wall(item_id):
        return rows[item_id]["createWall"]

    reverse_platform = set()
    reverse_wall = set()
    for create, ings in recipes:
        if create <= 0 or len(ings) > 1:
            continue
        if create_tile(create) in platforms:
            reverse_platform.add(create)
        if create_wall(create) > 0 and (not ings or create_wall(ings[0]) < 0):
            reverse_wall.add(create)
    material = (direct | group_members | reverse_platform | reverse_wall
                | parse_set_ingredients(recipe_lines))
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
                parts.append("name: %s" % rust_str(
                    NAME_OVERRIDES.get(item_id, display_split(row["name"]))))
                continue
            if kind == "id":
                parts.append("id: %d" % item_id)
                continue
            if kind == "class":
                parts.append("class: %s" % derive_class(row, item_id, multi_flags))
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
/// fresh `Item` (`Item.cs:48663-48926`: the `ResetStats` stock (`:48944-49051`),
/// the case body, then the dispatcher epilogue `:48713-48925`).
#[allow(dead_code)] // the data table is intentionally wider than today's readers
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDef {
    pub id: u16,
    /// The item's display name — the `ItemID` identifier de-camel-cased and
    /// space-split (`"DirtBlock"` → `"Dirt Block"`, `tools/GenItemData/gen.py`'s
    /// `display_split`); the identifier itself lives in
    /// [`NAMES`]/`ID/ItemID.cs`.
    pub name: &'static str,
    /// `Item.maxStack` (`Item.cs:49017`, `CommonMaxStack = 9999`).
    pub max_stack: u32,
    /// `Item.createTile` (`Item.cs:49009`, stock −1); `Some(tile id)` when the item places one.
    pub tile: Option<u16>,
    /// `Item.placeStyle` (`Item.cs:48979`, stock 0).
    pub place_style: i32,
    /// `Item.createWall` (`Item.cs:49010`, stock −1).
    pub wall: Option<u16>,
    /// `Item.shoot` (`Item.cs:49021`, stock 0): the vanilla projectile id fired.
    pub projectile: Option<u16>,
    /// `Item.damage` (`Item.cs:49011`, stock −1).
    pub damage: i32,
    /// `Item.rare` (`Item.cs:49019`, stock 0).
    pub rare: i32,
    /// `Item.useTime` (`Item.cs:49028`, stock 100).
    pub use_time: u8,
    /// `Item.useAnimation` (`Item.cs:49029`, stock 100).
    pub use_animation: u8,
    /// `Item.useStyle` (`Item.cs:49026`, stock 0).
    pub use_style: u8,
    /// `Item.holdStyle` (`Item.cs:49015`, stock 0; 1 = torch-style hold).
    pub hold_style: u8,
    /// `Item.autoReuse` (`Item.cs:48997`, stock false).
    pub auto_reuse: bool,
    /// `Item.headSlot` (`Item.cs:49003`, stock −1 = none).
    pub head_slot: i16,
    /// `Item.bodySlot` (`Item.cs:49001`, stock −1).
    pub body_slot: i16,
    /// `Item.legSlot` (`Item.cs:49002`, stock −1).
    pub leg_slot: i16,
    /// `Item.defense` (`Item.cs:49012`, stock 0).
    pub defense: u8,
    /// `Item.lifeRegen` (`Item.cs:41182`, stock 0): the extra life-per-second
    /// row the worn item carries (the Band of Regeneration's 2, the charm
    /// line's larger values) — `Player.UpdateLifeRegen`'s `lifeRegen` input.
    pub life_regen: i32,
    /// Derived from the `melee`/`ranged`/`magic`/`summon`/`thrown` flags
    /// (first of `Melee, Ranged, Magic, Summon, Thrown`; `None` when classless).
    pub class: DamageClass,
    /// `Item.crit` (`Item.cs:48969`, stock 0).
    pub crit: i32,
    /// `Item.value` in copper (`Item.cs:49030`, stock 0; `sellPrice` is ×5, `Item.cs:49422-49425`).
    pub value: i32,
    /// `Item.knockBack` (`Item.cs:49016`, stock 0).
    pub knock_back: f32,
    /// `Item.mana` (`Item.cs:48987`, stock 0).
    pub mana: i32,
    /// `Item.useAmmo` (`Item.cs:48996`, stock `AmmoID.None` = 0).
    pub use_ammo: i32,
    /// `Item.ammo` (`Item.cs:48995`, stock `AmmoID.None` = 0).
    pub ammo: i32,
    /// `Item.channel` (`Item.cs:48988`, stock false).
    pub channel: bool,
    /// `Item.reuseDelay` (`Item.cs:48974`, stock 0).
    pub reuse_delay: i32,
    /// `Item.consumable` (`Item.cs:49007`, stock false).
    pub consumable: bool,
    /// `Item.useTurn` (`Item.cs:49031`, stock false).
    pub use_turn: bool,
    /// `Item.buffType` (`Item.cs:48981`, stock 0).
    pub buff_type: i32,
    /// `Item.buffTime` (`Item.cs:48980`, stock 0).
    pub buff_time: i32,
    /// `Item.shootSpeed` (`Item.cs:48993`, stock 0).
    pub shoot_speed: f32,
    /// `Item.width` — C# instance-field default 0 (`ResetStats` never resets it).
    pub width: i32,
    /// `Item.height` — as `width`.
    pub height: i32,
    /// `Item.material` (`Item.cs:48684` reads `ItemID.Sets.IsAMaterial`; the
    /// static set is empty, `ItemID.cs:487` — the value is runtime-filled from
    /// the recipe database and derived generator-side, `Recipe.cs:15205-15239`).
    pub material: bool,
    /// `Item.potion` (`Item.cs:49004`, stock false).
    pub potion: bool,
    /// `Item.healLife` (`Item.cs:49014`, stock 0).
    pub heal_life: i32,
    /// `Item.healMana` (`Item.cs:49000`, stock 0).
    pub heal_mana: i32,
    /// `Item.scale` (`Item.cs:49020`, stock 1).
    pub scale: f32,
    /// `Item.stack` (`Item.cs:49022`, stock 1; 0 for id 0 / air).
    pub stack: u32,
    /// `Item.bait` (`Item.cs:48960`, stock 0; drives the epilogue rare ladder).
    pub bait: u16,
    /// `Item.tileBoost` (`Item.cs:49027`, stock 0) — the tool range bonus
    /// the tooltip prints through `Lang.tip[54]` (`Main.cs:20865-20875`).
    pub tile_boost: i32,
    /// `Item.pick` — pickaxe power (`Item.cs:49018`, stock 0).
    pub pick: u16,
    /// `Item.axe` — axe power (`Item.cs:48999`, stock 0).
    pub axe: u16,
    /// `Item.hammer` — hammer power (`Item.cs:49013`, stock 0).
    pub hammer: u16,
    /// `Item.accessory` (`Item.cs:48998`, stock false).
    pub accessory: bool,
    /// `Item.melee` (`Item.cs:48975`, stock false): the melee damage class.
    pub melee: bool,
    /// `Item.ranged` (`Item.cs:48977`, stock false).
    pub ranged: bool,
    /// `Item.magic` (`Item.cs:48976`, stock false).
    pub magic: bool,
    /// `Item.summon` (`Item.cs:48978`, stock false).
    pub summon: bool,
    /// Port-local legacy fifth damage-class slot: always `false` — the
    /// 1.4.6.2 `Item` has no `thrown` member (no `ResetStats` write, and
    /// `rg thrown Item.cs` is empty), so nothing can set it (a09-I01-6).
    pub thrown: bool,
    /// `Item.vanity` (`Item.cs:48986`, stock false) — the vanity-armour flag.
    pub vanity: bool,
    /// `Item.mech` (`Item.cs:48972`, stock false) — wiring-mechanism flag.
    pub mech: bool,
    /// `Item.questItem` (`Item.cs:48958`, stock false) — the Angler quest flag.
    pub quest_item: bool,
    /// `Item.makeNPC` (`Item.cs:48962`, stock 0) — the critter npc id.
    pub make_npc: i32,
    /// `Item.fishingPole` (`Item.cs:48959`, stock 0) — the fishing power.
    pub fishing_pole: i32,
    /// `Item.hairDye` (`Item.cs:48961`, stock −1): `>= 0` = hair-dye shader id.
    pub hair_dye: i32,
    /// `Item.dye` (`Item.cs:48963`, stock 0): `> 0` = dye shader id.
    pub dye: i32,
    /// `Item.mountType` (`Item.cs:48982`, stock −1).
    pub mount_type: i32,
    /// `Item.paint` (`Item.cs:48964`, stock 0) — the paint id.
    pub paint: i32,
    /// `Item.paintCoating` (`Item.cs:48965`, stock 0).
    pub paint_coating: i32,
    /// `Item.glowMask` (`Item.cs:195`, stock −1 — `ResetStats` `:49006`):
    /// the `TextureAssets.GlowMask` sheet the world-item draw overlays
    /// (`Main.cs:38636`/`:38772-38775`); −1 = none (W4-g35).
    pub glow_mask: i16,
    /// `Item.UseSound` (`Item.cs:199`, a `LegacySoundStyle`): the index into
    /// [`crate::soundid::SOUND_STYLES`] (`SoundID.cs`'s static ctor order),
    /// `None` = the C# `null` (stock `ResetStats`, `Item.cs:49027`). The
    /// item-use wave plays it through `Player.ItemCheck_StartActualUse`
    /// (`Player.cs:51681-51698`).
    pub use_sound: Option<u16>,
    /// `Item.useSoundPitch` (`Item.cs:201`, stock 0f — `ResetStats`
    /// `:48946`): the pitch offset `PlaySound(sItem.UseSound, base.Center,
    /// sItem.useSoundPitch)` passes (`Player.cs:51696`).
    pub use_sound_pitch: f32,
    /// `Item.expert` (`Item.cs:131`, stock false — `ResetStats` `:48955`):
    /// the expert-exclusive flag — the tooltip's `GameUI.Expert` row
    /// (`Main.cs:21022-21026`) and the −12 disco name colour (`:20329-20332`).
    pub expert: bool,
    /// `Item.hasVanityEffects` (`Item.cs:321`, stock false — `ResetStats`
    /// `:48951`): the info-accessory / music-box / golf-ball flag the social
    /// row's gate excludes (`Main.cs:20664`).
    pub has_vanity_effects: bool,
    /// `Item.tileWand` (`Item.cs:113`, stock −1 — `ResetStats` `:48966`):
    /// the ammo item the wand consumes; `> 0` prints `Lang.tip[52]` +
    /// its name (`Main.cs:20828-20832`).
    pub tile_wand: i32,
    /// `Item.notAmmo` (`Item.cs:251`, stock false — `ResetStats` `:48967`):
    /// the acorn/coin "uses ammo but is no ammo" flag — the damage row's
    /// gate (`Main.cs:20669`) and the ammo row's exclusion (`:20927`).
    pub not_ammo: bool,
    /// `Item.chlorophyteExtractinatorConsumable` (`Item.cs:295`, stock
    /// false — `ResetStats` `:49008`): the extractinator-only consumable
    /// the plain "Consumable" row excludes (`Main.cs:20932`).
    pub extractinator_consumable: bool,

    // --- G3: the provisioned behaviour / equipment columns -----------------
    /// `Item.noMelee` (`Item.cs:265`, stock false — `ResetStats` `:48990`):
    /// the contact-hit / melee-dust gate (`Player.cs:43648`, `:44918`).
    pub no_melee: bool,
    /// `Item.noUseGraphic` (`Item.cs:263`, stock false — `ResetStats` `:48991`):
    /// the held-item draw suppression (`PlayerDrawLayers.cs:3089`).
    pub no_use_graphic: bool,
    /// `Item.noWet` (`Item.cs:277`, stock false — `ResetStats` `:48985`):
    /// the torch pose/draw gate while the player is wet (`Player.cs:36455`).
    pub no_wet: bool,
    /// `Item.shootsEveryUse` (`Item.cs:293`, stock false — `ResetStats`
    /// `:49048`): fire the projectile on the first animation frame
    /// (`Player.cs:43560-43563`).
    pub shoots_every_use: bool,
    /// `Item.flame` (`Item.cs:109`, stock false — `ResetStats` `:48973`):
    /// the torch light / flame draw flag.
    pub flame: bool,
    /// `Item.sentry` (`Item.cs:315`, stock false — `ResetStats` `:48950`):
    /// the sentry-slot classification.
    pub sentry: bool,
    /// `Item.DD2Summon` (`Item.cs:297`, stock false — `ResetStats` `:48952`):
    /// the DD2 summon (minion-slot) flag.
    pub dd2_summon: bool,
    /// `Item.cartTrack` (`Item.cs:285`, stock false — `ResetStats` `:48983`):
    /// the minecart-track placement flag.
    pub cart_track: bool,
    /// `Item.expertOnly` (`Item.cs:129`, stock false — `ResetStats` `:48957`):
    /// the expert-exclusive shop gate.
    pub expert_only: bool,
    /// `Item.isAShopItem` (`Item.cs:133`, stock false — `ResetStats` `:48956`):
    /// the shop-stock flag.
    pub is_a_shop_item: bool,
    /// `Item.buy` (`Item.cs:269`, stock false — `ResetStats` `:49032`):
    /// the "can be bought" shop flag.
    pub buy: bool,
    /// `Item.alpha` (`Item.cs:193`, stock 0 — `ResetStats` `:48994`): the
    /// held/world draw alpha (0 = opaque).
    pub alpha: i32,
    /// `Item.voiceSlot` (`Item.cs:235`, stock 0 — `ResetStats` `:49045`): the
    /// voice-override accessory slot.
    pub voice_slot: i16,
    /// `Item.bonusTagDamage` (`Item.cs:303`, stock 0 — `ResetStats` `:48970`):
    /// the critter-tag bonus damage.
    pub bonus_tag_damage: i32,
    /// `Item.armorPenetration` (`Item.cs:301`, stock 0 — `ResetStats` `:48971`).
    pub armor_penetration: i32,
    /// `Item.manaIncrease` (`Item.cs:257`, stock 0 — `ResetStats` `:48989`).
    pub mana_increase: i32,
    /// `Item.stringColor` (`Item.cs:237`, int field default 0 — not reset by
    /// `ResetStats`): the fishing-line colour.
    pub string_color: i32,
    /// `Item.handOnSlot` (`Item.cs:211`, stock −1 — `ResetStats` `:49033`).
    pub hand_on_slot: i16,
    /// `Item.handOffSlot` (`Item.cs:213`, stock −1 — `ResetStats` `:49034`).
    pub hand_off_slot: i16,
    /// `Item.backSlot` (`Item.cs:215`, stock −1 — `ResetStats` `:49035`).
    pub back_slot: i16,
    /// `Item.frontSlot` (`Item.cs:217`, stock −1 — `ResetStats` `:49036`).
    pub front_slot: i16,
    /// `Item.shoeSlot` (`Item.cs:219`, stock −1 — `ResetStats` `:49037`).
    pub shoe_slot: i16,
    /// `Item.waistSlot` (`Item.cs:221`, stock −1 — `ResetStats` `:49038`).
    pub waist_slot: i16,
    /// `Item.wingSlot` (`Item.cs:223`, stock −1 — `ResetStats` `:49039`).
    pub wing_slot: i16,
    /// `Item.shieldSlot` (`Item.cs:225`, stock −1 — `ResetStats` `:49040`).
    pub shield_slot: i16,
    /// `Item.neckSlot` (`Item.cs:227`, stock −1 — `ResetStats` `:49041`).
    pub neck_slot: i16,
    /// `Item.faceSlot` (`Item.cs:229`, stock −1 — `ResetStats` `:49042`).
    pub face_slot: i16,
    /// `Item.balloonSlot` (`Item.cs:231`, stock −1 — `ResetStats` `:49043`).
    pub balloon_slot: i16,
    /// `Item.beardSlot` (`Item.cs:233`, stock −1 — `ResetStats` `:49044`).
    pub beard_slot: i16,
}"""


def emit_variant_tables(registrations, variant_rows):
    """registrations: [(id, variant, condition)]; variant_rows: interpreter rows."""
    lines = []
    lines.append("""/// The five `ItemVariant`s (`GameContent/Items/ItemVariants.cs:112-116`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemVariant {
    Stronger,
    Weaker,
    Rebalanced,
    Enabled,
    DisabledBossSummon,
}

/// The four world-seed conditions (`ItemVariants.cs:117-120`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedCondition {
    RemixWorld,
    GetGoodWorld,
    Mechdusa,
    Skyblock,
}

/// Fields a `Variant` stat-delta branch touches (the union over
/// `Item.cs`'s 26 `this.Variant ==/!=` branches).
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
///   `ItemVariants.cs:121-145`); `variants::select` gates on it.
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
    lines = ["/// `Item.netDefaults` negative-id table (`Item.cs:1211-1367`):",
             "/// net id −N → the vanilla item id it names.",
             "pub static NEGATIVE_DEFAULTS: [(i16, u16); %d] = [" % len(net_defaults)]
    chunk = ["(%d, %d)" % (neg, pos) for (neg, pos) in net_defaults]
    for i in range(0, len(chunk), 6):
        lines.append("    " + ", ".join(chunk[i:i + 6]) + ",")
    lines.append("];")
    return "\n".join(lines)


def emit_names(names):
    lines = ["/// `ItemID` const names by id (`ID/ItemID.cs`; `Count = 6196` at :14861).",
             "pub static NAMES: [&str; %d] = [" % len(names)]
    for i in range(0, len(names), 8):
        lines.append("    " + ", ".join(rust_str(n) for n in names[i:i + 8]) + ",")
    lines.append("];")
    return "\n".join(lines)


def emit_on_created(on_created):
    return ("/// `Item.OnCreated` special cases (`Item.cs:48936-48942`):\n"
            "/// crafting id A yields the defaults of id B.\n"
            "pub static ON_CREATED: &[(u16, u16)] = &[%s];"
            % ", ".join("(%d, %d)" % p for p in on_created))


def emit_redirects(redirects):
    """G3-8: the 1803-1807 key-mould `this.type` re-points."""
    lines = []
    lines.append("/// The 1803-1807 key-mould redirect (`Item.cs:48917-48920`):")
    lines.append("/// `SetDefaults(1533 + type - 1803)` calls `ResetStats(newType)`,")
    lines.append("/// so the C# item's `type` becomes the key id (1533-1537), not the")
    lines.append("/// mould id. `ITEMS[id]`'s row is keyed by the array position, so the")
    lines.append("/// emitted `ItemDef.id` stays the mould id; this table is the")
    lines.append("/// `canonical_type` mapping consumers key on.")
    lines.append("#[allow(dead_code)] // latent seam: no caller today (the G4/D3 save paths do not apply it)")
    lines.append("pub static REDIRECTS: &[(u16, u16)] = &[%s];"
                 % ", ".join("(%d, %d)" % p for p in redirects))
    lines.append("")
    lines.append("/// The 1803-1807 key-mould redirect only — NOT the full post-`SetDefaults`")
    lines.append("/// `this.type`: the `>= ItemID.Count` clamp (`Item.cs:48671-48674`) and")
    lines.append("/// `ItemID.Sets.Deprecated` -> 0 (`:48921-48924`, `:49884-49890`) are not")
    lines.append("/// folded (no caller today).")
    lines.append("#[allow(dead_code)]")
    lines.append("pub fn canonical_type(id: u16) -> u16 {")
    lines.append("    for &(from, to) in REDIRECTS {")
    lines.append("        if from == id {")
    lines.append("            return to;")
    lines.append("        }")
    lines.append("    }")
    lines.append("    id")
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
    lines.append("/// (`Item.cs:2180-2183`: `this.shootSpeed *= 2.2f` for the")
    lines.append("/// Purification Powder, id 66). The table is world-independent; the")
    lines.append("/// F3 `Player.ItemCheck` shoot seam applies the factor at runtime.")
    lines.append("#[allow(dead_code)] // consumer seam, applied by the F3 shoot gate")
    lines.append("pub static INFECTED_SEED_SHOOT_SPEED: &[(u16, f32)] = &[%s];" % pairs)
    lines.append("")
    lines.append("/// `Item.shootSpeed` after the infected-seed gate (`Item.cs:2180-2183`).")
    lines.append("#[allow(dead_code)]")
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
        ("tile", ("Some", 0), "Item.cs:1413 createTile = 0 (case 2, :1406-1415)"),
        ("max_stack", 9999, "ResetStats CommonMaxStack = 9999 (Item.cs:49017, :49966)"),
        ("use_time", 10, "Item.cs:1410 useTime = 10 (case 2)"),
        ("use_animation", 15, "Item.cs:1409 useAnimation = 15 (case 2)"),
        ("use_style", 1, "Item.cs:1407 useStyle = 1 (case 2)"),
        ("auto_reuse", True, "Item.cs:1411 autoReuse = true (case 2)"),
        ("value", 0, "ResetStats stock (Item.cs:49030)"),
        ("material", True, "IsAMaterial via recipes (Recipe.cs:15224)"),
    ]),
    # Torch — case 8, Item.cs:1488-1500 (flame/noWet, holdStyle 1, tile 4).
    (8, [
        ("tile", ("Some", 4), "Item.cs:1498 createTile = 4"),
        ("hold_style", 1, "Item.cs:1495 holdStyle = 1"),
        ("use_time", 10, "Item.cs:1494 useTime = 10"),
        ("use_animation", 15, "Item.cs:1493 useAnimation = 15"),
    ]),
    # Cobalt drill — case 385, Item.cs:5869-5881 (SD1 range: id <= 1000
    # routes to SetDefaults1): useTime 13 (:5872), useAnimation 25 (:5871),
    # pick 110 (:5878), rare 4 (:5881); the drill epilogue x0.6 min 1
    # (Item.cs:48884-48895) turns 13->7, 25->15.
    (385, [
        ("use_time", 7, "Item.cs:5872 useTime = 13 -> x0.6 = 7"),
        ("use_animation", 15, "Item.cs:5871 useAnimation = 25 -> x0.6 = 15"),
        ("pick", 110, "Item.cs:5878 pick = 110"),
        ("rare", 4, "Item.cs:5881 rare = 4"),
    ]),
    # Architect Gizmo Pack — case 3061, Item.cs:27677-27683 (SD4 range:
    # 3001-3989 routes to SetDefaults4): width 30, height 30, rare 5,
    # value buyPrice(0,20) = 200000; backSlot 8 (:27683) is a named skip.
    (3061, [
        ("rare", 5, "Item.cs:27681 rare = 5"),
        ("value", 200000, "Item.cs:27682 buyPrice(0,20) = 20 gold"),
        ("width", 30, "Item.cs:27678 width = 30"),
        ("height", 30, "Item.cs:27679 height = 30"),
        ("accessory", True, "Item.cs:27680 accessory = true"),
    ]),
    (25, [
        ("tile", ("Some", 10), "Item.cs:1677-1687 createTile = 10"),
        ("use_time", 10, "Item.cs:1683 useTime = 10"),
        ("use_animation", 15, "Item.cs:1684 useAnimation = 15"),
        ("use_style", 1, "Item.cs:1681 useStyle = 1"),
        ("auto_reuse", False, "Item.cs:1677-1687 — no autoReuse in the case"),
        ("value", 200, "Item.cs:1684 value = 200"),
    ]),
    (42, [
        ("damage", 10, "Item.cs:1873 damage = 10 (case 42, :1869-1890)"),
        ("projectile", ("Some", 3), "Item.cs:1872 shoot = 3"),
        ("shoot_speed", 9.0, "Item.cs:1871 shootSpeed = 9f (case 42)"),
        ("use_time", 15, "Item.cs:1879 useTime = 15"),
        ("use_ammo", 0, "ResetStats stock (Item.cs:48996) — thrown, no ammo"),
        ("class", "DamageClass::Ranged", "Item.cs:1883 ranged = true"),
    ]),
    (99, [
        ("damage", 8, "Item.cs:2553 damage = 8 (case 99, Iron Bow)"),
        ("shoot_speed", 6.6, "Item.cs:2554 shootSpeed = 6.6f"),
        ("use_ammo", 40, "Item.cs:2549 useAmmo = AmmoID.Arrow (40)"),
        ("use_time", 28, "Item.cs:2547 useTime = 28"),
        ("use_animation", 28, "Item.cs:2546 useAnimation = 28"),
        ("auto_reuse", False, "Item.cs:1788-1796 — no autoReuse"),
    ]),
    # 112 is the Flower of Fire (Item.cs:2710-2723); Muramasa is 155 — the
    # original pins here carried Muramasa data and were replaced (M3-ITEM-1).
    (112, [
        ("damage", 48, "Item.cs:2711 damage = 48"),
        ("mana", 9, "Item.cs:2710 mana = 9"),
        ("use_animation", 16, "Item.cs:2720 useAnimation = 16"),
        ("use_time", 16, "Item.cs:2721 useTime = 16"),
        ("rare", 3, "Item.cs:2718 rare = 3"),
        ("value", 125000, "Item.cs:2714 hellPrice = sellPrice(0,2,50) = 125000"),
        ("knock_back", 5.5, "Item.cs:2719 knockBack = 5.5f"),
        ("width", 26, "width = 26 - the targeted 1.4.5.8 SetDefaults body; the 1.4.6.2 case 112 (:2481-2503) sets no width/height at all (a09-I01-4)"),
        ("height", 28, "height = 28 - same 1.4.5.8 source as width"),
        ("class", "DamageClass::Magic", "Item.cs:2722 magic = true"),
        ("projectile", ("Some", 15), "Item.cs:2713 shoot = 15"),
    ]),
    # 1881 is the Red & Green Garland (the plan's "potion ~1881" guess was
    # wrong); the potion pin moved to id 28 (Item.cs:1711-1722).
    (1881, [
        ("value", 500, "Item.cs case 1881: value = 500 (garland)"),
        ("use_time", 10, "Item.cs case 1881: useTime = 10"),
        ("use_animation", 15, "Item.cs case 1881: useAnimation = 15"),
        ("auto_reuse", True, "Item.cs case 1881: autoReuse = true"),
    ]),
    # Lesser Healing Potion — Item.cs:1711-1722
    (28, [
        ("heal_life", 50, "Item.cs:1712 healLife = 50"),
        ("potion", True, "Item.cs:1720 potion = true"),
        ("consumable", True, "Item.cs:1717 consumable = true"),
        ("use_style", 9, "Item.cs:1713 useStyle = 9"),
        ("use_time", 17, "Item.cs:1716 useTime = 17"),
        ("use_animation", 17, "Item.cs:1715 useAnimation = 17"),
        ("value", 300, "Item.cs:1721 value = 300"),
        ("width", 14, "Item.cs:1718 width = 14"),
        ("height", 24, "Item.cs:1719 height = 24"),
    ]),
    # 4254 is a golf BALL, not a hook — DefaultToGolfBall (Item.cs:35444-35460)
    # sets its own timings; the projHook zeroing (Item.cs:48893-48898) applies
    # only to hook projectiles (`Main.projHook`, i.e. `aiStyle == 7`: 73/74,
    # 230-235, 486-489, 646-649, ... — projectile 751 is not one).
    (4254, [
        ("projectile", ("Some", 751), "Item.cs case 4254: DefaultToGolfBall(751)"),
        ("use_style", 1, "DefaultToGolfBall — Item.cs:35448-35460"),
        ("use_time", 15, "DefaultToGolfBall — Item.cs:35458"),
        ("use_animation", 15, "DefaultToGolfBall — Item.cs:35457"),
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
    lines.append("        // IsFood ids (ItemID.cs:498, %d of them): SetFoodDefaults" % len(food_ids))
    lines.append("        // (DefaultToFood) or, for case-less 4010, the stock shape + holdStyle 1.")
    lines.append("        let food = [%s];" % ", ".join(str(i) for i in sorted(food_ids)))
    lines.append("        assert_eq!(food.len(), %d);" % len(food_ids))
    lines.append("        // 4010 is Deprecated (ItemID.cs:1098) — TurnToAir zeroes it")
    lines.append("        // (Item.cs:48921-48924); the epilogue holdStyle never applies.")
    lines.append("        assert!(same_except_id(&ITEMS[4010], &ITEMS[0]));")
    lines.append("        for &id in &food {")
    lines.append("            if id == 4010 { continue; }")
    lines.append("            let d = &ITEMS[id as usize];")
    lines.append("            assert_eq!(d.hold_style, 1, \"id {id}\"); // Item.cs:48913-48916")
    lines.append("            // DefaultToFood — Item.cs:48541-48568")
    lines.append("            assert!(d.consumable, \"id {id}\");")
    lines.append("            assert!(d.use_turn, \"id {id}\");")
    lines.append("            assert_eq!((d.use_time, d.use_animation), (17, 17), \"id {id}\");")
    lines.append("            // rare/value come from the per-id SetShopValues call —")
    lines.append("            // the DefaultToFood stock (rare 1, buyPrice(0,0,20) = 2000) is")
    lines.append("            // overridden for most foods, so only the timings pin here.")
    lines.append("        }")
    lines.append("        // bait rare ladder — Item.cs:48838-48852: bait >= 50 → rare 3")
    lines.append("        for &id in &[%s] {" % ", ".join(str(i) for i in bait_rare3))
    lines.append("            assert_eq!(ITEMS[id as usize].rare, 3, \"id {id}\");")
    lines.append("        }")
    lines.append("        // 1803-1807 redirect — Item.cs:48917-48920: rows equal 1533-1537's")
    lines.append("        for k in 0..5 {")
    lines.append("            assert!(same_except_id(&ITEMS[1803 + k], &ITEMS[1533 + k]), \"redirect {k}\");")
    lines.append("        }")
    lines.append("        // deprecated ids → TurnToAir ⇒ the id-0 row — Item.cs:48921-48924")
    lines.append("        // (a09-I01-5: the old second span `:49884-48990` was reversed and")
    lines.append("        // named no C# range).")
    lines.append("        // 6160 SharpBarb / 6170 TimerCrit / 6171 BejeweledStaff are NOT deprecated:")
    lines.append("        // their real cases are `DefaultToAccessory` + `SetShopValues(Orange3,")
    lines.append("        // sellPrice(0,1))` (Item.cs:39719-39722 / :39786-39789) and")
    lines.append("        // `DefaultToStaff(126, 6f, 22, 15)` + `SetWeaponValues(27, 6f)` +")
    lines.append("        // `SetShopValues(Pink5, sellPrice(0,1))` (Item.cs:39794-39798). The")
    lines.append("        // generator still emits the band's zero rows for them, so they must not")
    lines.append("        // be asserted as air here; registry.rs's `ITEM_CORRECTIONS` supplies the")
    lines.append("        // 6160/6170/6171 rows until the table is regenerated.")
    lines.append("        for &id in &[%s] {" % ", ".join(str(i) for i in sorted(i for i in deprecated_ids if i not in (6160, 6170, 6171))))
    lines.append("            assert!(same_except_id(&ITEMS[id as usize], &ITEMS[0]), \"deprecated {id}\");")
    lines.append("        }")
    lines.append("    }")
    lines.append("")
    lines.append("    // DW-1.2 — netDefaults table and OnCreated spot checks.")
    lines.append("    #[test]")
    lines.append("    fn test_DW_1_2_negative_defaults_and_on_created() {")
    lines.append("        assert_eq!(NEGATIVE_DEFAULTS.len(), 48);")
    lines.append("        assert_eq!(NEGATIVE_DEFAULTS[47], (-1, 3521)); // Item.cs:1217-1219")
    lines.append("        assert_eq!(NEGATIVE_DEFAULTS[0], (-48, 3480)); // Item.cs:1358-1360")
    lines.append("        assert_eq!(ON_CREATED, &[(5437, 5358)]); // Item.cs:48936-48942")
    lines.append("    }")
    lines.append("")
    lines.append("    // DW-1.2 — the ItemVariants tables (25 registrations + delta rows).")
    lines.append("    #[test]")
    lines.append("    fn test_DW_1_2_variant_tables() {")
    lines.append("        let regs: Vec<_> = VARIANT_OVERRIDES")
    lines.append("            .iter()")
    lines.append("            .filter(|r| r.condition.is_some())")
    lines.append("            .collect();")
    lines.append("        assert_eq!(regs.len(), 25); // ItemVariants.cs:121-145")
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
    lines.append("        // 544 DisabledBossSummon loses the use block — Item.cs:7873-7880")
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
    lines.append("    // G3 — the provisioned behaviour/equipment columns, the")
    lines.append("    // infected-seed table and the key-mould redirect.")
    lines.append("    #[test]")
    lines.append("    fn test_G3_item_flags_and_seed_tables() {")
    lines.append("        // Iron Shortsword, case 6 — Item.cs:1467-1470")
    lines.append("        assert!(ITEMS[6].no_melee && ITEMS[6].no_use_graphic);")
    lines.append("        // Torch, DefaultToTorch — Item.cs:1489-1490 / :48470-48471")
    lines.append("        assert!(ITEMS[8].flame && ITEMS[8].no_wet);")
    lines.append("        // The three drills that inherit case 2774 (G3-9)")
    lines.append("        assert!(ITEMS[2779].no_melee && ITEMS[2779].no_use_graphic);")
    lines.append("        assert!(ITEMS[2784].no_use_graphic);")
    lines.append("        assert!(ITEMS[3464].no_use_graphic);")
    lines.append("        // The nine shootsEveryUse swords (G3-4)")
    lines.append("        for id in [190u16, 273, 368, 674, 675, 757, 1226, 1826, 5382] {")
    lines.append("            assert!(ITEMS[id as usize].shoots_every_use, \"id {id}\");")
    lines.append("        }")
    lines.append("        // Equip slot: Architect Gizmo Pack backSlot 8 (Item.cs:27683)")
    lines.append("        assert_eq!(ITEMS[3061].back_slot, 8);")
    lines.append("        assert_eq!(ITEMS[112].wing_slot, -1);")
    lines.append("        // Key-mould redirect (G3-8): Item.cs:48917-48920")
    lines.append("        assert_eq!(canonical_type(1803), 1533);")
    lines.append("        assert_eq!(canonical_type(1807), 1537);")
    lines.append("        assert_eq!(canonical_type(1), 1);")
    lines.append("        // Infected-seed shoot speed (G3-7): Item.cs:2180-2183")
    lines.append("        assert_eq!(shoot_speed_for_seed(&ITEMS[66], false), 4.0);")
    lines.append("        assert!((shoot_speed_for_seed(&ITEMS[66], true) - 8.8).abs() < 1e-3);")
    lines.append("    }")
    lines.append("}")
    return "\n".join(lines)


def emit(rows, names, net_defaults, on_created, registrations, variant_rows,
         food_ids, deprecated_ids, bait_rare3, multi_flags, redirects,
         seed_overrides):
    parts = []
    parts.append("// @generated by tools/GenItemData from the decompiled Terraria sources.")
    parts.append("// Do not edit by hand.")
    parts.append("")
    parts.append("//! Per-id item defaults — the effective result of `Item.SetDefaults(type)`")
    parts.append("//! on a fresh item (`Item.cs:48663-48926`): `ResetStats` stock")
    parts.append("//! (`:48944-49051`), the `SetDefaults1-5` / `SetFoodDefaults` case bodies,")
    parts.append("//! the `DefaultTo*` helpers and the dispatcher epilogue (`:48713-48925`),")
    parts.append("//! plus `netDefaults` (`:1211-1367`), `OnCreated` (`:48936-48942`) and the")
    parts.append("//! `ItemVariants` tables (`ItemVariants.cs:109-146`). Regenerate with")
    parts.append("//! `python tools/GenItemData/gen.py` — a second run must produce an empty")
    parts.append("//! diff. Never hand-edit.")
    parts.append("")
    parts.append("use crate::registry::DamageClass;")
    parts.append("")
    parts.append(STRUCT_TEMPLATE)
    parts.append("")
    parts.append("/// `ITEMS[id]` — the effective defaults for every vanilla item id")
    parts.append("/// 0..%d (`ItemID.Count = 6196`, `ItemID.cs:14861`)." % (ITEM_COUNT - 1))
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

    The item table half of this pipeline is blocked on the 1.4.5.8 reference
    `Item.cs` (see the module docstring); the SoundID table is independent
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
    rows, all_variants, deviations, material_written, redirects, seed_overrides = build_rows(
        parsed, tables, ids, prices, is_food, names)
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
                bait_rare3, multi_flags, redirects, seed_overrides)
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


