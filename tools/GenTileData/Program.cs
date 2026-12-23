// Parses the decompiled Terraria sources and emits the Rust module
// `crates/tr-core/src/tiledata/` (sets.rs, emissive.rs, merge.rs; the sibling
// mod.rs is hand-written).
//
// Extracted data:
//   * TileID.Sets.*  (all `Factory.CreateBoolSet(...)` arrays)
//   * Main.tileSolid / tileSolidTop / tileBrick / tileStone / tileRope / tilePile /
//     tileMoss / tileBlendAll / tileMergeDirt / tileLargeFrames
//   * the directed merge relation from WorldGen.TileFrameCosmetic
//
// The emitted files are generated: do not edit by hand.

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

const int TileCount = 754;

var check = args.Contains("--check");
// `--check` is a flag, not a path: strip it before the positional args so it can
// never be mistaken for the root directory (the old `args[0]` read made
// `--check` the root and crashed on `--check/decompiled/...`).
var positional = args.Where(a => !a.StartsWith("--", StringComparison.Ordinal)).ToArray();
var root = positional.Length > 0 ? positional[0] : @"C:\Users\DreadLord\Desktop\Terraria-Rust";
var decompiled = Path.Combine(root, "decompiled");
// Optional second positional arg: output path override (used to diff a
// regeneration against the committed file without touching it).
var outFile = positional.Length > 1 ? positional[1] : Path.Combine(root, "crates", "tr-core", "src", "tiledata.rs");

// The decompiler writes nested directories (`Terraria/ID/`, `Terraria/Graphics/Light/`).
var tileIdSrc = File.ReadAllText(Path.Combine(decompiled, "Terraria", "ID", "TileID.cs"));
var mainSrc = File.ReadAllText(Path.Combine(decompiled, "Terraria", "Main.cs"));
var worldGenSrc = File.ReadAllText(Path.Combine(decompiled, "Terraria", "WorldGen.cs"));

// Guard against the decompiled game version drifting from TileCount: `TileID.cs`
// declares `public static readonly ushort Count = <n>;` (1.4.6.2; the older
// `TileID.Count = <n>;` static-ctor assignment is accepted too).
var declaredCount = Regex.Match(tileIdSrc, @"(?:TileID\.)?\bCount\s*=\s*(\d+)\s*;");
if (!declaredCount.Success || int.Parse(declaredCount.Groups[1].Value) != TileCount)
    throw new Exception(
        $"decompiled TileID.Count {(declaredCount.Success ? declaredCount.Groups[1].Value : "?")} != TileCount {TileCount}");

// ---------------------------------------------------------------- int[] fields
// Declarations (`public static int[] X;`) and initializations are split across
// static constructors; match the assignment (`RoomNeeds.X = new int[n] { ... }`).
var intArrays = new Dictionary<string, List<int>>();
foreach (Match m in Regex.Matches(tileIdSrc,
             @"((?:\w+\.)*\w+)\s*=\s*new int\[\d*\]\s*\{(?<body>[^}]*)\}"))
{
    var vals = new List<int>();
    foreach (var tok in m.Groups["body"].Value.Split(','))
    {
        var t = tok.Trim();
        if (t.Length == 0) continue;
        if (int.TryParse(t, out var v)) vals.Add(v);
    }
    intArrays[LastSegment(m.Groups[1].Value)] = vals;
}

// ---------------------------------------------------------------- Sets arrays
// Assigned in static constructors as `<Class.>Name = Sets.Factory.CreateBoolSet(...)`;
// the key is the last identifier segment of the left side.
var sets = new Dictionary<string, SortedSet<int>>();
// S1-F-8: the value sets (`CreateIntSet`/`CreateUshortSet` — the
// `(id, value)` pair shape) and the plain id lists (`new List<int> {...}`),
// emitted as per-tile value tables.
var valueSets = new Dictionary<string, int[]>();
foreach (Match m in Regex.Matches(tileIdSrc,
             @"((?:\w+\.)*\w+)\s*=\s*(?:[\w.]+\.)?Factory\.Create(?:Int|Ushort)Set\((?<args>[^;]*?)\)\s*;",
             RegexOptions.Singleline))
{
    var name = LastSegment(m.Groups[1].Value);
    var tokens = SplitTopLevel(m.Groups["args"].Value).Select(x => x.Trim())
        .Where(x => x.Length > 0).ToList();
    var table = new int[TileCount];
    // `CreateIntSet(defaultState, id, value, ...)`.
    int def = int.TryParse(tokens[0], out var d) ? d : 0;
    for (int i = 0; i < TileCount; i++) table[i] = def;
    for (int i = 1; i + 1 < tokens.Count; i += 2)
    {
        if (int.TryParse(tokens[i], out var id) && id >= 0 && id < TileCount
            && int.TryParse(tokens[i + 1], out var v))
            table[id] = v;
    }
    valueSets[name] = table;
}
foreach (Match m in Regex.Matches(tileIdSrc,
             @"(?:\w+\.)*(\w+)\s*=\s*new List<int>\s*\{(?<body>[^}]*)\}\s*;",
             RegexOptions.Singleline))
{
    var name = m.Groups[1].Value;
    var table = new int[TileCount];
    var list = new List<int>();
    foreach (var tok in m.Groups["body"].Value.Split(','))
        if (int.TryParse(tok.Trim(), out var v)) list.Add(v);
    foreach (var v in list) if (v >= 0 && v < TileCount) table[v] = 1;
    valueSets[name] = table;
}
// `Sets.DrawTileInSolidLayer`'s `CreateCustomSet<bool?>` (`TileID.cs:516`):
// `(ushort)id, true/false` pairs over the `null` default — the port encodes
// the nullable bool as -1/0/1.
{
    var name = "DrawTileInSolidLayer";
    var table = new int[TileCount];
    foreach (Match m2 in Regex.Matches(tileIdSrc,
                 @"Factory\.CreateCustomSet<bool\?>\(\s*null,\s*new object\[\d*\]\s*\{(?<body>.*?)\}\);",
                 RegexOptions.Singleline))
    {
        var toks = SplitTopLevel(m2.Groups["body"].Value).Select(x => x.Trim()).ToList();
        for (int i = 0; i + 1 < toks.Count; i += 2)
        {
            if (!int.TryParse(toks[i].Replace("(ushort)", "").Trim(), out var id)) continue;
            table[id] = toks[i + 1] == "true" ? 1 : 0;
        }
    }
    valueSets[name] = table;
}
// `TileID.Sets.Conversion` (TileID.cs:10) holds the dirt/sand/stone/moss
// conversion sets. In the decompiler tree they are declared as bare members of
// that nested class, so their `CreateBoolSet` left side carries no `Conversion.`
// qualifier — collect the member names up front so the loop below can restore
// the committed `SET_CONVERSION_*` names.
var conversionStart = -1;
var conversionEnd = -1;
{
    var ci = tileIdSrc.IndexOf("class Conversion", StringComparison.Ordinal);
    if (ci >= 0)
    {
        int d = 0;
        bool started = false;
        for (int i = ci; i < tileIdSrc.Length; i++)
        {
            if (tileIdSrc[i] == '{') { started = true; d++; }
            else if (tileIdSrc[i] == '}')
            {
                d--;
                if (started && d == 0) { conversionEnd = i; break; }
            }
        }
        conversionStart = ci;
    }
}
foreach (Match m in Regex.Matches(tileIdSrc,
             @"((?:\w+\.)*\w+)\s*=\s*(?:[\w.]+\.)?Factory\.CreateBoolSet\((?<args>[^;]*?)\)\s*;",
             RegexOptions.Singleline))
{
    // The `Conversion.*` family keeps its dotted path (the SET_CONVERSION_*
    // names the committed tables ride); the other left sides resolve to
    // their last segment (`Sets.Dirt` → `Dirt`, `TileID.Sets.AllTiles` →
    // `AllTiles`).
    var left = m.Groups[1].Value;
    // The decompiler tree nests the conversion table in
    // `public static class Conversion` (TileID.cs:10), so its assignment left
    // side is a BARE member name (`Stone = ...`). Re-attach the class name so
    // the committed `SET_CONVERSION_*` spellings survive (the consumers'
    // re-exports in `tiledata/mod.rs` are hand-written).
    if (!left.Contains('.') && conversionStart >= 0
        && m.Index > conversionStart && m.Index < conversionEnd)
        left = "Conversion." + left;
    // The committed tables' names: the `Conversion.Sand`/`Conversion.Stone`/
    // `Conversion.Moss` family rides SET_CONVERSION_* (the wanted list's
    // `dot-to-underscore`), while `Conversion.Grass` and
    // `Conversion.MergesWithDirtInASpecialWay` emitted under their LAST
    // segment back then (`SET_GRASS` gated the grass family path,
    // `SET_MERGES_WITH_DIRT_IN_A_SPECIAL_WAY` the merge gate). Keep the
    // committed spellings — the rename is the consumers' call, not the
    // generator's.
    var keepDotted = left.StartsWith("Conversion.Sand")
        || left.StartsWith("Conversion.HardenedSand")
        || left.StartsWith("Conversion.Sandstone")
        || left.StartsWith("Conversion.Stone")
        || left.StartsWith("Conversion.Moss")
        // `Conversion.Dirt` collides with `Sets.Dirt` as a last segment; keep
        // the conversion table's own name (SET_CONVERSION_DIRT).
        || left.StartsWith("Conversion.Dirt");
    var name = keepDotted ? left : LastSegment(left);
    var ids = new SortedSet<int>();
    var tokens = SplitTopLevel(m.Groups["args"].Value).Select(x => x.Trim())
        .Where(x => x.Length > 0).ToList();

    // `CreateBoolSet(bool defaultState, params int[] types)` fills everything with
    // `defaultState`, then flips the listed ids.
    bool defaultState = false;
    if (tokens.Count > 0 && (tokens[0] == "true" || tokens[0] == "false"))
    {
        defaultState = tokens[0] == "true";
        tokens.RemoveAt(0);
    }

    var flipped = new SortedSet<int>();
    foreach (var t0 in tokens)
    {
        var t = t0;
        if (t == "default(int)") { flipped.Add(0); continue; }
        if (int.TryParse(t, out var v)) { flipped.Add(v); continue; }
        // Array references are class-qualified in the static constructors
        // (`CreateBoolSet(RoomNeeds.CountsAsChairTypes)`).
        if (t.Contains('.')) t = LastSegment(t);
        if (intArrays.TryGetValue(t, out var arr)) { foreach (var a in arr) flipped.Add(a); continue; }
        Console.Error.WriteLine($"warn: unknown CreateBoolSet token '{t0}' in {name}");
    }

    if (defaultState)
    {
        for (int i = 0; i < TileCount; i++)
            if (!flipped.Contains(i)) ids.Add(i);
    }
    else
    {
        foreach (var v in flipped) ids.Add(v);
    }

    sets[name] = ids;
}

// ---------------------------------------------------------------- Main arrays
string[] boolArrays =
[
    "tileSolid", "tileSolidTop", "tileBrick", "tileStone", "tileRope",
    "tilePile", "tileMoss", "tileBlendAll", "tileMergeDirt",
    "tileBlockLight", "tileNoSunLight", "tileLighted",
    // The liquid-reaction gate (`Liquid.LiquidCheck` :1249/:1314 reads
    // `Main.tileObsidianKill`, which Main.cs:8265-8269 copies from
    // `tileLavaDeath` before the explicit overrides).
    "tileLavaDeath",
];
var mainBools = boolArrays.ToDictionary(n => n, _ => new bool[TileCount]);
var largeFrames = new byte[TileCount];

const int WallCount = 367;
var wallLight = new bool[WallCount];
foreach (Match m in Regex.Matches(mainSrc,
             @"^\s*(?:Main\.)?wallLight\[(\d+)\]\s*=\s*true\s*;",
             RegexOptions.Multiline))
{
    var idx = int.Parse(m.Groups[1].Value);
    if (idx >= 0 && idx < WallCount) wallLight[idx] = true;
}

var wallLargeFrames = new byte[WallCount];
foreach (Match m in Regex.Matches(mainSrc,
             @"^\s*(?:Main\.)?(tileSolid|tileSolidTop|tileBrick|tileStone|tileRope|tilePile|tileMoss|tileBlendAll|tileMergeDirt|tileBlockLight|tileNoSunLight|tileLighted|tileLavaDeath|tileLargeFrames|wallLargeFrames)\[(\d+)\]\s*=\s*(true|false|\d+)\s*;",
             RegexOptions.Multiline))
{
    var arr = m.Groups[1].Value;
    var idx = int.Parse(m.Groups[2].Value);
    var val = m.Groups[3].Value;
    if (arr == "wallLargeFrames")
    {
        if (idx >= 0 && idx < WallCount) wallLargeFrames[idx] = byte.Parse(val);
        continue;
    }
    if (idx < 0 || idx >= TileCount) continue;
    if (arr == "tileLargeFrames")
    {
        largeFrames[idx] = byte.Parse(val);
    }
    else
    {
        mainBools[arr][idx] = val switch
        {
            "true" => true,
            "false" => false,
            _ => int.Parse(val) != 0,
        };
    }
}

// `Main.tileObsidianKill` is the `tileLavaDeath` SNAPSHOT copied in
// `Initialize_TileAndNPCData2` (`Main.cs:8549-8555`), then the explicit
// writes / echo-furniture calls. C# calls `Initialize_TileAndNPCData1`
// (`Main.cs:6894`) BEFORE Data2, so the `:10272-10281` 435-439
// `tileLavaDeath` loop (Data1) is already set when the snapshot runs; Data2's
// `tileLavaDeath` writes AFTER the snapshot (`:8586-8671`) are too late and
// must not leak into this table. Data1 sits after Data2 in the file, so
// replay C# execution order: every literal `tileLavaDeath` write outside
// Data2's post-snapshot tail, then the pre-snapshot loops (435-439).
var mainLines = mainSrc.Split('\n');
var obsSnapshotLine = FindLine(mainLines, "tileObsidianKill[j] = true");
var data1StartLine = FindLine(mainLines, "private static void Initialize_TileAndNPCData1");
var obsidianKill = new bool[TileCount];
for (int i = 0; i < mainLines.Length; i++)
{
    if (i > obsSnapshotLine && i < data1StartLine) continue;
    var om = Regex.Match(mainLines[i],
        @"^\s*(?:Main\.)?tileLavaDeath\[(\d+)\]\s*=\s*(true|false)\s*;");
    if (!om.Success) continue;
    var idx = int.Parse(om.Groups[1].Value);
    if (idx >= 0 && idx < TileCount) obsidianKill[idx] = om.Groups[2].Value == "true";
}
var preSnapshotSrc = string.Join('\n', mainLines[data1StartLine..]) + "\n" +
                     string.Join('\n', mainLines[..(obsSnapshotLine + 1)]);
var obsidianLoopBools = boolArrays.ToDictionary(n => n, _ => new bool[TileCount]);
obsidianLoopBools["tileLavaDeath"] = obsidianKill;
ApplyLoopAssignments(preSnapshotSrc, obsidianLoopBools,
                     new byte[TileCount], new byte[WallCount]);

// B2-1: the static constructors assign `Main.tile*` from counted `for` loops
// too, not only literal indices. `Main.cs:10334-10342` (255-268: gemspark
// `tileSolid`, and the `if (num3 > 261)` guarded `tileLighted`), `:9970-9974`
// (727-732: team-block `tileSolid`/`tileBlockLight`) and `:9986-9995`
// (435-439: team-platform `tileSolid`/`tileSolidTop`/`tileLavaDeath`/...).
// The literal-index regex above cannot see these; expand every simple
// constant-bound loop in file order before deriving `MERGES_WITH_ALL` and the
// consumer tables. The whole-range derived loops (`for l < TileID.Count`,
// e.g. the `:8387-8395` solid -> `tileNoSunLight` sweep) and the
// `tileObsidianKill` copy (`:8263-8269`) keep their existing dedicated paths.
ApplyLoopAssignments(mainSrc, mainBools, largeFrames, wallLargeFrames);

// BlockMergesWithMergeAllBlock is derived in Main.SetupTileMerge.
var mergesWithAll = new bool[TileCount];
for (int j = 0; j < TileCount; j++)
{
    bool excluded = j is 10 or 387 or 541;
    mergesWithAll[j] = !excluded && mainBools["tileSolid"][j] && !mainBools["tileSolidTop"][j];
}

// `Main.Initialize_TileAndNPCData2` sweeps every solid kind into
// `tileNoSunLight` (`Main.cs:8673-8681`) and then applies the post-sweep
// overrides (`:8682-8697`); Data1's `:10270`/`:10280` `false` writes run
// BEFORE that sweep (`:6894-6895`) and are overwritten. The literal pass is
// file order (Data2 before Data1), so replay the sweep over the final
// `tileSolid` table and then the post-sweep lines.
{
    for (int j = 0; j < TileCount; j++)
    {
        if (mainBools["tileSolid"][j]) mainBools["tileNoSunLight"][j] = true;
    }
    var sweepLine = FindLine(mainLines, "if (tileSolid[l])");
    var data1Line = FindLine(mainLines, "private static void Initialize_TileAndNPCData1");
    for (int i = sweepLine + 1; i < data1Line; i++)
    {
        var nm = Regex.Match(mainLines[i],
            @"^\s*(?:Main\.)?tileNoSunLight\[(\d+)\]\s*=\s*(true|false)\s*;");
        if (!nm.Success) continue;
        var id = int.Parse(nm.Groups[1].Value);
        if (id >= 0 && id < TileCount)
            mainBools["tileNoSunLight"][id] = nm.Groups[2].Value == "true";
    }
}

// `Main.SetupTileMerge` (`Main.cs:3825-3829`) fills the `TileID.cs:397`
// `CreateBoolSet()` stub — emit the derived set under that C# name too
// (the populated `MERGES_WITH_ALL` mirrors it).
sets["BlockMergesWithMergeAllBlock"] =
    new SortedSet<int>(Enumerable.Range(0, TileCount).Where(i => mergesWithAll[i]));

// `TileID.Sets.PostSetupContent` (`TileID.cs:427-434`) fills `SaveSlopes`
// from `Main.tileSolid || NonSolidSaveSlopes` after Data1/Data2.
var nonSolidSaveSlopes = sets.TryGetValue("NonSolidSaveSlopes", out var nssSet)
    ? nssSet
    : new SortedSet<int>();
sets["SaveSlopes"] = new SortedSet<int>(Enumerable.Range(0, TileCount)
    .Where(i => mainBools["tileSolid"][i] || nonSolidSaveSlopes.Contains(i)));

// ---------------------------------------------------------------- int sets
// `CreateIntSet(defaultState, id, value, id, value, ...)` — used for
// `TileID.Sets.NeedsGrassFramingDirt` (which dirt a grass variant frames as).
var intSets = new Dictionary<string, int[]>();
foreach (Match m in Regex.Matches(tileIdSrc,
             @"((?:\w+\.)*\w+)\s*=\s*(?:[\w.]+\.)?Factory\.CreateIntSet\((?<args>[^;]*?)\)\s*;",
             RegexOptions.Singleline))
{
    var vals = SplitTopLevel(m.Groups["args"].Value)
        .Select(x => x.Trim())
        .Where(x => x.Length > 0)
        .Select(x => int.TryParse(x, out var v)
            ? v
            : intArrays.TryGetValue(LastSegment(x), out var arr) ? -1 : int.MinValue)
        .ToList();
    if (vals.Count < 1 || vals[0] == int.MinValue) continue;
    var table = Enumerable.Repeat(vals[0], TileCount).ToArray();
    for (int k = 1; k + 1 < vals.Count; k += 2)
    {
        var idx = vals[k];
        if (idx >= 0 && idx < TileCount) table[idx] = vals[k + 1];
    }
    intSets[LastSegment(m.Groups[1].Value)] = table;
}

// ---------------------------------------------------------------- merge relation
// Walk WorldGen.TileFrameCosmetic, tracking `switch (num)` cases so that
// `TileMergeAttempt(num, X, ...)` can be resolved to a concrete tile id.
var merge = new bool[TileCount, TileCount];
for (int i = 0; i < TileCount; i++) merge[i, i] = true;

var wgLines = worldGenSrc.Split('\n');
int bodyStart = FindLine(wgLines, "public static void TileFrameCosmetic");
int switchLine = -1;
for (int i = bodyStart; i < wgLines.Length; i++)
{
    if (wgLines[i].Contains("switch (num)") && i < bodyStart + 120) { switchLine = i; break; }
}

// cases[i] = tile ids whose `case` label is active at line i.
// Tracked with brace depth so nested `switch (num6)` labels (0/1/2) never leak in.
var caseAt = new List<int>?[wgLines.Length];
if (switchLine >= 0)
{
    var stack = new List<(int Depth, List<int> Ids)>();
    int depth = 0;
    bool entered = false;
    for (int i = switchLine; i < wgLines.Length; i++)
    {
        var line = StripComment(wgLines[i]);
        var trimmed = line.Trim();

        if (!entered)
        {
            if (line.Contains('{')) { entered = true; depth = 1; }
            caseAt[i] = [];
            continue;
        }

        // Close any case context that ended before this line.
        while (stack.Count > 0 && stack[^1].Depth > depth) stack.RemoveAt(stack.Count - 1);

        var cm = Regex.Match(trimmed, @"^case\s+(?<ids>[\d\s:case]+):");
        if (cm.Success)
        {
            var ids = Regex.Matches(cm.Groups["ids"].Value, @"\d+")
                .Select(x => int.Parse(x.Value)).ToList();
            if (stack.Count > 0 && stack[^1].Depth == depth) stack[^1] = (depth, ids);
            else stack.Add((depth, ids));
        }
        else if (trimmed.StartsWith("default:"))
        {
            if (stack.Count > 0 && stack[^1].Depth == depth) stack.RemoveAt(stack.Count - 1);
        }

        caseAt[i] = stack.Count > 0 ? stack[^1].Ids : [];

        depth += line.Count(c => c == '{') - line.Count(c => c == '}');
        if (depth <= 0) break;
    }
}

// `Main.tileNoAttach` is the exclude set of the `case 51` merge call
// (`WorldGen.cs:83579`); it is not one of the emitted `mainBools` tables, so
// resolve it locally (literal writes + the pre-snapshot loops, `Main.cs:10277`).
var noAttachBools = new bool[TileCount];
foreach (Match m in Regex.Matches(mainSrc,
             @"^\s*(?:Main\.)?tileNoAttach\[(\d+)\]\s*=\s*(true|false)\s*;",
             RegexOptions.Multiline))
{
    var idx = int.Parse(m.Groups[1].Value);
    if (idx >= 0 && idx < TileCount) noAttachBools[idx] = m.Groups[2].Value == "true";
}
ApplyLoopAssignments(preSnapshotSrc,
                     new Dictionary<string, bool[]> { ["tileSolid"] = new bool[TileCount], ["tileNoAttach"] = noAttachBools },
                     new byte[TileCount], new byte[WallCount]);

var mergeCalls = 0;
for (int i = bodyStart; i < wgLines.Length; i++)
{
    var line = StripComment(wgLines[i]);
    // Match the exact `TileMergeAttempt(` token so `TileMergeAttemptFrametest`
    // (and `TileMergeAttemptWeird`) are not folded into the directed `MERGE`
    // relation — the frametest arms are unconditional frame folds in framing.rs,
    // and a directed `MERGE` row would pre-empt their blend arms.
    var callIdx = line.IndexOf("TileMergeAttempt(", StringComparison.Ordinal);
    if (callIdx < 0) continue;
    var open = line.IndexOf('(', callIdx);
    if (open < 0) continue;
    // collect until balanced
    var sb = new StringBuilder();
    int d = 0, end = open;
    for (int k = open; k < line.Length; k++)
    {
        if (line[k] == '(') d++;
        else if (line[k] == ')') { d--; if (d == 0) { end = k; break; } }
        if (k > open) sb.Append(line[k]);
    }
    var callArgs = SplitTopLevel(sb.ToString()).Select(a => a.Trim()).ToList();
    if (callArgs.Count < 2) continue;

    // The first two arguments are (myType, lookfor). The 6/10-argument
    // overloads continue with `ref` neighbour slots (`WorldGen.cs:82504`,
    // `:82544`, `:82580`); the 11-argument overloads take an `exclude` 3rd
    // argument that drops ids from the lookfor (`:82616` int id, `:82652`
    // bool[] set).
    var myTokens = ResolveMy(callArgs[0], callArgs[1], i, caseAt, wgLines, mainBools);
    if (myTokens.Count == 0) continue;
    var look = ResolveLook(callArgs[1], sets, mainBools, largeFrames);
    if (look.Count == 0) continue;
    if (callArgs.Count >= 3 && !callArgs[2].StartsWith("ref ", StringComparison.Ordinal))
    {
        var excludeToken = callArgs[2];
        var exclude = excludeToken == "Main.tileNoAttach"
            ? Enumerable.Range(0, TileCount).Where(k => noAttachBools[k]).ToList()
            : ResolveLook(excludeToken, sets, mainBools, largeFrames);
        if (exclude.Count == 0)
            throw new Exception(
                $"unresolved TileMergeAttempt exclude '{excludeToken}' (WorldGen.cs:{i + 1})");
        look = look.Where(id => !exclude.Contains(id)).ToList();
        if (look.Count == 0) continue;
    }

    foreach (var mine in myTokens)
        foreach (var other in look)
        {
            if (mine < 0 || mine >= TileCount || other < 0 || other >= TileCount) continue;
            if (mine == other) continue;
            merge[mine, other] = true;
            mergeCalls++;
        }
}

// ---------------------------------------------------------------- base markers
// `TileMergeAttempt(-2, lookfor, …)` rewrites a neighbour id to the `-2`
// sentinel instead of the framed tile; the marker is not a merge target, so
// the rows live in their own sparse table. The lookfor sets are resolved in
// their `CreateBoolSet` argument order (the `IcesSnow` list is not ascending)
// so the emitted rows match the decompiled call order.
var orderedSets = new Dictionary<string, List<int>>();
foreach (Match m in Regex.Matches(tileIdSrc,
             @"((?:\w+\.)*\w+)\s*=\s*(?:[\w.]+\.)?Factory\.CreateBoolSet\((?<args>[^;]*?)\)\s*;",
             RegexOptions.Singleline))
{
    var tokens = SplitTopLevel(m.Groups["args"].Value).Select(x => x.Trim())
        .Where(x => x.Length > 0).ToList();
    if (tokens.Count > 0 && (tokens[0] == "true" || tokens[0] == "false")) tokens.RemoveAt(0);
    var ids = new List<int>();
    foreach (var t0 in tokens)
    {
        var t = t0;
        if (t == "default(int)") { ids.Add(0); continue; }
        if (int.TryParse(t, out var v)) { ids.Add(v); continue; }
        if (t.Contains('.')) t = LastSegment(t);
        if (intArrays.TryGetValue(t, out var arr)) ids.AddRange(arr);
    }
    orderedSets[LastSegment(m.Groups[1].Value)] = ids;
}

// Every `TileMergeAttempt(-2, …)` call inside TileFrameCosmetic, with the
// framed tile ids active at that line (the enclosing `switch (num)` case
// labels, or the `if (num == N)` guard).
int bodyEnd = wgLines.Length;
{
    int d = 0;
    bool started = false;
    for (int i = bodyStart; i < wgLines.Length; i++)
    {
        var line = StripComment(wgLines[i]);
        if (!started)
        {
            if (line.Contains('{')) { started = true; d = 1; }
            continue;
        }
        d += line.Count(c => c == '{') - line.Count(c => c == '}');
        if (d <= 0) { bodyEnd = i; break; }
    }
}

var baseCalls = new List<(int Line, int Src, string Look)>();
for (int i = bodyStart; i <= bodyEnd; i++)
{
    var line = StripComment(wgLines[i]);
    var callIdx = line.IndexOf("TileMergeAttempt(", StringComparison.Ordinal);
    if (callIdx < 0) continue;
    var open = line.IndexOf('(', callIdx);
    if (open < 0) continue;
    var argText = new StringBuilder();
    int d = 0;
    for (int k = open; k < line.Length; k++)
    {
        if (line[k] == '(') d++;
        else if (line[k] == ')') { d--; if (d == 0) break; }
        if (k > open) argText.Append(line[k]);
    }
    var callArgs = SplitTopLevel(argText.ToString()).Select(a => a.Trim()).ToList();
    if (callArgs.Count < 2 || callArgs[0] != "-2") continue;
    var srcs = BaseSrcAt(wgLines, i);
    if (srcs is not { Count: > 0 }) continue;
    foreach (var s in srcs.Distinct())
        baseCalls.Add((i + 1, s, callArgs[1]));
}

// Special normalisations used by the framer (stone variants frame as stone, etc.).
var stone = mainBools["tileStone"];

// ---------------------------------------------------------------- tile light
// `TileLightScanner.ApplyTileLight` lights tiles per type. Most cases just assign a
// constant R/G/B triple at the top level of the case; take the first such triple.
// Grouped labels (`case 17: case 133: case 302:`) share one arm, so the ids are
// accumulated until the first arm statement. Arms that set only some components
// (`case 237: R = 0.1f; G = 0.1f;`) commit the unset components as 0 when the arm
// breaks; arms with conditionally assigned components are still approximated away.
// Frame-dependent / conditional branches (torches, campfires, gem tiles...) are not
// baked here: they are ported procedurally in `crate::tile_light::apply_tile_light`
// (`crates/tr-core/src/tile_light/scanner.rs`), which reads the packed frameX/frameY
// bits per tile.
var scannerSrc = File.ReadAllLines(Path.Combine(decompiled, "Terraria", "Graphics",
                                               "Light", "TileLightScanner.cs"));
var emissive = new float[TileCount, 3];
int atl = FindLine(scannerSrc, "private void ApplyTileLight");
int atlEnd = atl;
{
    int d = 0;
    bool started = false;
    for (int i = atl; i < scannerSrc.Length; i++)
    {
        var line = StripComment(scannerSrc[i]);
        if (!started)
        {
            if (line.Contains('{')) { started = true; d = 1; }
            continue;
        }
        d += line.Count(c => c == '{') - line.Count(c => c == '}');
        if (d <= 0) { atlEnd = i; break; }
    }
}

var switchStack = new List<(int OpenDepth, bool IsType)>();
var pendingSwitch = 0; // 0 = none, 1 = switch (tile.type), 2 = other switch
List<int>? caseIds = null;
int caseDepth = -1;
int ldepth = 0;
float cr = 0, cg = 0, cb = 0;
bool hr = false, hg = false, hb = false;
bool caseArmSeen = false;      // a statement (not a label) opened the current arm
bool nestedComponent = false;  // R/G/B assigned below the arm's top level
bool nonFlatComponent = false; // R/G/B assigned from an expression, not a constant
int litCases = 0;

for (int i = atl; i <= atlEnd; i++)
{
    var line = StripComment(scannerSrc[i]);
    var trimmed = line.Trim();
    if (trimmed.Length == 0) continue;

    // Case labels are matched at their switch's body depth.
    if (trimmed.StartsWith("case ") && switchStack.Count > 0)
    {
        var top = switchStack[^1];
        if (top.IsType && ldepth == top.OpenDepth + 1)
        {
            var ids = Regex.Matches(trimmed[5..trimmed.IndexOf(':')], @"\d+")
                .Select(x => int.Parse(x.Value)).ToList();
            // Consecutive labels at the same depth with no arm statement between
            // them belong to one arm (`case A: case B: ...`), so keep the whole
            // id list instead of overwriting it with the last label.
            if (caseIds != null && caseDepth == ldepth && !caseArmSeen)
            {
                caseIds.AddRange(ids);
            }
            else
            {
                caseIds = ids;
                caseDepth = ldepth;
                caseArmSeen = false;
                nestedComponent = false;
                nonFlatComponent = false;
                cr = cg = cb = 0;
            }
            hr = hg = hb = false;
        }
    }
    else if (trimmed.StartsWith("default:"))
    {
        if (switchStack.Count > 0)
        {
            var top = switchStack[^1];
            if (top.IsType && ldepth == top.OpenDepth + 1)
            {
                caseIds = null;
                caseDepth = -1;
                caseArmSeen = false;
                nestedComponent = false;
                nonFlatComponent = false;
            }
        }
    }
    else if (caseIds != null && ldepth >= caseDepth && caseIds.Count > 0)
    {
        var m = Regex.Match(trimmed, @"^([RGB]) = ([\d.]+)f;$");
        if (m.Success && ldepth == caseDepth)
        {
            var v = float.Parse(m.Groups[2].Value, System.Globalization.CultureInfo.InvariantCulture);
            switch (m.Groups[1].Value)
            {
                case "R": cr = v; hr = true; break;
                case "G": cg = v; hg = true; break;
                default: cb = v; hb = true; break;
            }
            if (hr && hg && hb)
            {
                foreach (var id in caseIds)
                {
                    if (emissive[id, 0] == 0f && emissive[id, 1] == 0f && emissive[id, 2] == 0f)
                    {
                        emissive[id, 0] = cr;
                        emissive[id, 1] = cg;
                        emissive[id, 2] = cb;
                        litCases++;
                    }
                }
                hr = hg = hb = false;
            }
        }
        else if (m.Success)
        {
            // A component assigned inside an `if`/block is not a flat arm value.
            // Keep those arms approximated away rather than emitting a partial
            // triple that the C# may not always produce.
            nestedComponent = true;
        }
        else if (ldepth == caseDepth && Regex.IsMatch(trimmed, @"^[RGB]\s*[*+/-]?="))
        {
            // An expression (`R = 0.4f * Main.demonTorch + ...`) is likewise not
            // a constant arm value; do not commit its other components as a
            // partial triple.
            nonFlatComponent = true;
        }

        if (ldepth == caseDepth)
        {
            caseArmSeen = true;
            // A partial arm (`R = ..; G = ..;`) ends at its `break;`: the
            // unset components are 0, as R/G/B are re-zeroed per call in C#.
            if (trimmed == "break;" && !nestedComponent && !nonFlatComponent && (hr || hg || hb))
            {
                foreach (var id in caseIds)
                {
                    if (emissive[id, 0] == 0f && emissive[id, 1] == 0f && emissive[id, 2] == 0f)
                    {
                        emissive[id, 0] = cr;
                        emissive[id, 1] = cg;
                        emissive[id, 2] = cb;
                        litCases++;
                    }
                }
                hr = hg = hb = false;
            }
        }
    }

    if (trimmed.StartsWith("switch "))
        pendingSwitch = trimmed.StartsWith("switch (tile.type)") ? 1 : 2;

    int opens = line.Count(c => c == '{');
    for (int k = 0; k < opens; k++)
    {
        ldepth++;
        if (pendingSwitch != 0)
        {
            switchStack.Add((ldepth - 1, pendingSwitch == 1));
            pendingSwitch = 0;
        }
    }
    int closes = line.Count(c => c == '}');
    for (int k = 0; k < closes; k++)
    {
        ldepth--;
        while (switchStack.Count > 0 && switchStack[^1].OpenDepth >= ldepth)
        {
            var wasType = switchStack[^1].IsType;
            switchStack.RemoveAt(switchStack.Count - 1);
            if (wasType)
            {
                caseIds = null;
                caseDepth = -1;
            }
        }
    }
}

// ---------------------------------------------------------------- emit
// The output is a module directory (`crates/tr-core/src/tiledata/`):
//   sets.rs     — TileSet bitsets from `Main.tile*` and `TileID.Sets.*`
//   emissive.rs — WALL_LIGHT + EMISSIVE
//   merge.rs    — MERGE relation + the framing tables (LARGE_FRAMES, GRASS_DIRT)
// `mod.rs` (counters, `TileSet`, re-exports) is hand-written and never touched
// here; if the emitted item set changes, update its re-exports.
// Optional second arg: output base directory override (used to diff a
// regeneration against the committed files without touching them).
var outDir = positional.Length > 1 ? positional[1] : Path.Combine(root, "crates", "tr-core", "src");
var tiledataDir = Path.Combine(outDir, "tiledata");
Directory.CreateDirectory(tiledataDir);

var sbSets = new StringBuilder();
EmitHeader(sbSets, "Tile-id bitset tables derived from `Main.tile*` and `TileID.Sets.*`.");
sbSets.AppendLine();
sbSets.AppendLine("use super::TileSet;");

var sbLight = new StringBuilder();
EmitHeader(sbLight, "Per-tile light tables: `Main.wallLight` and `TileLightScanner.ApplyTileLight`.");
sbLight.AppendLine();
sbLight.AppendLine("use super::{TILE_COUNT, WALL_COUNT};");

var sbMerge = new StringBuilder();
EmitHeader(sbMerge, "Directed merge relation from `WorldGen.TileFrameCosmetic` plus the framing",
                 "layout tables (`Main.tileLargeFrames`, `Main.wallLargeFrames`,",
                 "`TileID.Sets.NeedsGrassFramingDirt`).");
sbMerge.AppendLine();
sbMerge.AppendLine("use super::{TILE_COUNT, WALL_COUNT};");

static void EmitHeader(StringBuilder sb, params string[] docLines)
{
    sb.AppendLine("// @generated by tools/GenTileData from the decompiled Terraria sources.");
    sb.AppendLine("// Do not edit by hand.");
    sb.AppendLine();
    foreach (var line in docLines)
        sb.AppendLine($"//! {line}");
}

static void EmitSet(StringBuilder sb, string rustName, IEnumerable<int> ids)
{
    var bits = new ulong[(TileCount + 63) / 64];
    foreach (var id in ids)
    {
        if (id < 0 || id >= TileCount) continue;
        bits[id >> 6] |= 1UL << (id & 63);
    }
    sb.AppendLine();
    sb.AppendLine($"pub static {rustName}: TileSet = TileSet(&[");
    for (int i = 0; i < bits.Length; i += 4)
    {
        sb.Append("    ");
        for (int k = i; k < Math.Min(i + 4, bits.Length); k++)
            sb.Append($"0x{bits[k]:x16}, ");
        sb.AppendLine();
    }
    sb.AppendLine("]);");
}

foreach (var name in boolArrays)
    EmitSet(sbSets, ToRustName(name), Enumerable.Range(0, TileCount).Where(i => mainBools[name][i]));
EmitSet(sbSets, "MERGES_WITH_ALL", Enumerable.Range(0, TileCount).Where(i => mergesWithAll[i]));

// `Main.tileObsidianKill` (`Main.cs:8556-8581` + the echo-furniture helper
// :8712-8717 + the :9994 Data1 write) — the liquid-merge gate's table. The C#
// snapshot copies `tileLavaDeath` into it (:8549-8555), then applies the
// explicit writes in file order (the bed's `tileObsidianKill[88] = false`
// overrides its `tileLavaDeath[88] = true`), then `AddEchoFurnitureTile`'s
// call list (:8698-8706) marks the echo set. The snapshot itself is replayed
// above from the pre-snapshot `tileLavaDeath` state (Data1 + Data2 up to
// :8548, including the 435-439 loop; Data2 post-snapshot writes excluded).
foreach (Match m in Regex.Matches(mainSrc,
             @"^\s*(?:Main\.)?tileObsidianKill\[(\d+)\]\s*=\s*(true|false)\s*;",
             RegexOptions.Multiline))
{
    obsidianKill[int.Parse(m.Groups[1].Value)] = m.Groups[2].Value == "true";
}
foreach (Match m in Regex.Matches(mainSrc,
             @"^\s*(?:Main\.)?AddEchoFurnitureTile\((\d+)\)\s*;",
             RegexOptions.Multiline))
{
    obsidianKill[int.Parse(m.Groups[1].Value)] = true;
}
EmitSet(sbSets, "TILE_OBSIDIAN_KILL", Enumerable.Range(0, TileCount).Where(i => obsidianKill[i]));
// `tileLavaDeath` itself rides the `boolArrays` loop above.

// S1-F-8: the full TileID.Sets emission — every bool set the static
// constructors assign (the old wanted-list filter is retired; the
// regeneration must reproduce the committed tables), plus the value
// sets (`CreateIntSet`/`CreateUshortSet`/`List<int>`) as per-tile
// tables.
foreach (var (name, ids) in sets.OrderBy(kv => kv.Key, StringComparer.Ordinal))
{
    // The dotted paths (`Conversion.Sand`) emit with underscores, exactly
    // the wanted-list's `dot-to-underscore` naming the committed tables use;
    // the `Sets.`-prefixed keys (`TileID.Sets.Ash`'s in-class left side)
    // drop the prefix so `Sets.Ash` emits as SET_ASH, not SET_SETS_ASH.
    var rustName = "SET_" + ToRustName(name.Replace('.', '_')).ToUpperInvariant();
    EmitSet(sbSets, rustName, ids);
}
foreach (var (name, table) in valueSets.OrderBy(kv => kv.Key, StringComparer.Ordinal))
{
    var rustName = "SET_" + ToRustName(name.Replace('.', '_')).ToUpperInvariant();
    sbSets.AppendLine();
    sbSets.AppendLine($"/// `TileID.Sets.{name}` — the per-tile value table.");
    sbSets.AppendLine($"pub static {rustName}: [i32; super::TILE_COUNT] = [");
    for (int i = 0; i < TileCount; i += 8)
    {
        sbSets.Append("    ");
        for (int k = i; k < Math.Min(i + 8, TileCount); k++)
            sbSets.Append($"{table[k]}, ");
        sbSets.AppendLine();
    }
    sbSets.AppendLine("];");
}

// `Main.tileOreFinderPriority` (`Main.cs:6687-6722`, `SetTileValue`; declared
// at `Main.cs:1510`): the metal-detector priority per tile type, written as a
// sparse block of assignments over the zero default (S1-L-1's
// `SceneMetrics.UpdateOreFinder`).
{
    var oreFinder = new short[TileCount];
    foreach (Match m in Regex.Matches(mainSrc,
                 @"^\s*(?:Main\.)?tileOreFinderPriority\[(\d+)\]\s*=\s*(\d+)\s*;",
                 RegexOptions.Multiline))
    {
        var idx = int.Parse(m.Groups[1].Value);
        if (idx >= 0 && idx < TileCount) oreFinder[idx] = short.Parse(m.Groups[2].Value);
    }
    sbSets.AppendLine();
    sbSets.AppendLine("/// `Main.tileOreFinderPriority`: the per-tile metal-detector priority");
    sbSets.AppendLine("/// (`Main.cs:6687-6722`, `SetTileValue`; declared at `Main.cs:1510`), 0 = not an ore.");
    sbSets.AppendLine("pub static ORE_FINDER_PRIORITY: [i16; super::TILE_COUNT] = [");
    for (int i = 0; i < TileCount; i += 16)
    {
        sbSets.Append("    ");
        for (int k = i; k < Math.Min(i + 16, TileCount); k++)
            sbSets.Append($"{oreFinder[k]}, ");
        sbSets.AppendLine();
    }
    sbSets.AppendLine("];");
}

sbLight.AppendLine();
sbLight.AppendLine("/// `Main.wallLight`: walls that transmit sky light.");
sbLight.AppendLine("pub static WALL_LIGHT: [bool; WALL_COUNT] = [");
for (int i = 0; i < WallCount; i += 32)
{
    sbLight.Append("    ");
    for (int k = i; k < Math.Min(i + 32, WallCount); k++)
        sbLight.Append(wallLight[k] ? "true, " : "false, ");
    sbLight.AppendLine();
}
sbLight.AppendLine("];");

sbLight.AppendLine();
sbLight.AppendLine("/// Constant emissive light per tile type, from `TileLightScanner.ApplyTileLight`.");
sbLight.AppendLine("/// Types with frame-dependent light are handled procedurally in");
sbLight.AppendLine("/// [`crate::tile_light::apply_tile_light`] (it reads the packed");
sbLight.AppendLine("/// frameX/frameY bits), not by this constant table.");
sbLight.AppendLine("pub static EMISSIVE: [[f32; 3]; TILE_COUNT] = [");
for (int i = 0; i < TileCount; i++)
{
    sbLight.AppendLine(
        $"    [{Fmt(emissive[i, 0])}, {Fmt(emissive[i, 1])}, {Fmt(emissive[i, 2])}],");
}
sbLight.AppendLine("];");

sbMerge.AppendLine();
sbMerge.AppendLine("/// `Main.tileLargeFrames`: 0 = normal, 1/2 = 4-frame / 2x2 layouts.");
sbMerge.AppendLine("pub static LARGE_FRAMES: [u8; TILE_COUNT] = [");
for (int i = 0; i < TileCount; i += 32)
{
    sbMerge.Append("    ");
    for (int k = i; k < Math.Min(i + 32, TileCount); k++) sbMerge.Append($"{largeFrames[k]}, ");
    sbMerge.AppendLine();
}
sbMerge.AppendLine("];");

sbMerge.AppendLine();
sbMerge.AppendLine("/// `Main.wallLargeFrames`: 0 = normal, 1 = phlebas / 2 = lazure large-wall layouts.");
sbMerge.AppendLine("pub static WALL_LARGE_FRAMES: [u8; WALL_COUNT] = [");
for (int i = 0; i < WallCount; i += 32)
{
    sbMerge.Append("    ");
    for (int k = i; k < Math.Min(i + 32, WallCount); k++) sbMerge.Append($"{wallLargeFrames[k]}, ");
    sbMerge.AppendLine();
}
sbMerge.AppendLine("];");

// NeedsGrassFramingDirt: which base dirt id a grass variant frames as.
if (intSets.TryGetValue("NeedsGrassFramingDirt", out var grassDirt))
{
    sbMerge.AppendLine();
    sbMerge.AppendLine("/// `TileID.Sets.NeedsGrassFramingDirt`: dirt id a grass variant is framed against.");
    sbMerge.AppendLine("pub static GRASS_DIRT: [u16; TILE_COUNT] = [");
    for (int i = 0; i < TileCount; i += 32)
    {
        sbMerge.Append("    ");
        for (int k = i; k < Math.Min(i + 32, TileCount); k++)
            sbMerge.Append($"{grassDirt[k]}, ");
        sbMerge.AppendLine();
    }
    sbMerge.AppendLine("];");
}

// Merge relation.
sbMerge.AppendLine();
sbMerge.AppendLine("/// Directed merge relation: `MERGE[a][b]` means tile `a` treats a neighbouring");
sbMerge.AppendLine("/// tile `b` as part of its own mass when choosing an autotile frame.");
var wordsPerRow = (TileCount + 63) / 64;
var mergeWords = new ulong[TileCount * wordsPerRow];
for (int a = 0; a < TileCount; a++)
    for (int b = 0; b < TileCount; b++)
        if (merge[a, b])
            mergeWords[a * wordsPerRow + (b >> 6)] |= 1UL << (b & 63);

sbMerge.AppendLine($"static MERGE: [u64; {mergeWords.Length}] = [");
for (int i = 0; i < mergeWords.Length; i += 4)
{
    sbMerge.Append("    ");
    for (int k = i; k < Math.Min(i + 4, mergeWords.Length); k++)
        sbMerge.Append($"0x{mergeWords[k]:x16}, ");
    sbMerge.AppendLine();
}
sbMerge.AppendLine("];");
sbMerge.AppendLine();
sbMerge.AppendLine("/// True when tile `a` merges with tile `b` for autotiling purposes.");
sbMerge.AppendLine("#[inline]");
sbMerge.AppendLine("pub fn merges(a: u16, b: u16) -> bool {");
sbMerge.AppendLine($"    let (a, b) = (a as usize, b as usize);");
sbMerge.AppendLine($"    if a >= TILE_COUNT || b >= TILE_COUNT {{ return false; }}");
sbMerge.AppendLine($"    (MERGE[a * {wordsPerRow} + (b >> 6)] >> (b & 63)) & 1 != 0");
sbMerge.AppendLine("}");

// `-2` base-material markers: the sparse `(framed, neighbours)` rows the
// framing chain reads as the `-2` sentinel. The layout below only fixes the
// decompiled call-site comments and grouping; every id is resolved from the
// `TileMergeAttempt(-2, …)` calls collected above.
var baseLayout = new (string[] Comments, (int Src, string[] Looks)[] Rows)[]
{
    (new[] { "// WorldGen.cs:83484 - case 58/75/76 (`TileID.Sets.Ash`, {57})." },
        new[]
        {
            (58, new[] { "TileID.Sets.Ash" }),
            (75, new[] { "TileID.Sets.Ash" }),
            (76, new[] { "TileID.Sets.Ash" }),
        }),
    (new[] { "// WorldGen.cs:83487 - case 57." },
        new[] { (57, new[] { "1" }) }),
    (new[] { "// WorldGen.cs:83509 - case 211 (`TileID.Sets.Mud`, {59})." },
        new[] { (211, new[] { "TileID.Sets.Mud" }) }),
    (new[] { "// WorldGen.cs:83513 - case 225/226 (Mud)." },
        new[]
        {
            (225, new[] { "TileID.Sets.Mud" }),
            (226, new[] { "TileID.Sets.Mud" }),
        }),
    (new[] { "// WorldGen.cs:83522,83526 - case 196/460." },
        new[]
        {
            (196, new[] { "189" }),
            (460, new[] { "189" }),
        }),
    (new[] { "// WorldGen.cs:83530-83539 - case 717/718/719." },
        new[]
        {
            (717, new[] { "189" }),
            (718, new[] { "189" }),
            (719, new[] { "189" }),
        }),
    (new[] { "// WorldGen.cs:83549 - case 161/163/164/200/224." },
        new[]
        {
            (161, new[] { "147" }),
            (163, new[] { "147" }),
            (164, new[] { "147" }),
            (200, new[] { "147" }),
            (224, new[] { "147" }),
        }),
    (new[]
        {
            "// WorldGen.cs:83552 - case 162 (`TileID.Sets.IcesSnow`,",
            "// {161, 200, 163, 164, 147}).",
        },
        new[] { (162, new[] { "TileID.Sets.IcesSnow" }) }),
    (new[] { "// WorldGen.cs:83585,83592 - case 191/383." },
        new[]
        {
            (191, new[] { "192" }),
            (383, new[] { "384" }),
        }),
    (new[] { "// WorldGen.cs:83596-83633 - the 396-404/407 pair family." },
        new[]
        {
            (396, new[] { "397", "53" }),
            (397, new[] { "53" }),
            (398, new[] { "112" }),
            (399, new[] { "234" }),
            (400, new[] { "398", "112" }),
            (401, new[] { "399", "234" }),
            (402, new[] { "116" }),
            (403, new[] { "402", "116" }),
            (404, new[] { "396" }),
            (407, new[] { "404" }),
        }),
    (new[] { "// WorldGen.cs:83668 - case 747." },
        new[] { (747, new[] { "53" }) }),
    (new[] { "// WorldGen.cs:83677,83685 - `TileID.Sets.Snow` ({147}) for 170/738." },
        new[]
        {
            (170, new[] { "TileID.Sets.Snow" }),
            (738, new[] { "TileID.Sets.Snow" }),
        }),
};

sbMerge.AppendLine();
sbMerge.AppendLine("/// `-2` base-material markers from `WorldGen.TileFrameCosmetic`'s");
sbMerge.AppendLine("/// `TileMergeAttempt(-2, lookfor, …)` calls: while framing tile `a`, a");
sbMerge.AppendLine("/// neighbour id listed for `a` is rewritten to the `-2` sentinel instead of");
sbMerge.AppendLine("/// `a`, and the generic transition tables (`WorldGen.cs:84932-85752`) read");
sbMerge.AppendLine("/// that sentinel. The relation is not keyed by `MERGE` (`-2` is a marker, not");
sbMerge.AppendLine("/// a replacement id), so it lives in this separate sparse table.");
sbMerge.AppendLine("///");
sbMerge.AppendLine("/// Hand-added from the decompiled calls (`WorldGen.cs:83484-83685`); the");
sbMerge.AppendLine("/// `tileMergeDirt` arm (`TileMergeAttempt(-2, Sets.Dirt)`, `:83467`) and the");
sbMerge.AppendLine("/// rock-layer-gated `case 59` `-2 -> 1` arm (`:83491-83494`) stay in the");
sbMerge.AppendLine("/// framing merge chain.");
sbMerge.AppendLine("#[allow(dead_code)] // no consumer yet: framing.rs still carries hand-coded arms");
sbMerge.AppendLine("static BASE_MARKERS: &'static [(u16, &'static [u16])] = &[");

var consumedBase = new HashSet<string>();
foreach (var (comments, rows) in baseLayout)
{
    foreach (var c in comments) sbMerge.AppendLine("    " + c);
    foreach (var (src, looks) in rows)
    {
        var ids = new List<int>();
        foreach (var look in looks)
        {
            var key = $"{src}|{look}";
            if (!consumedBase.Add(key))
                throw new Exception($"duplicate -2 base marker row: {src} <- {look}");
            var matches = baseCalls.Where(c => c.Src == src && c.Look == look).ToList();
            if (matches.Count != 1)
                throw new Exception($"-2 base marker row not in source once: {src} <- {look}");
            var lt = look;
            if (int.TryParse(lt, out var lit)) ids.Add(lit);
            else
            {
                if (lt.StartsWith("TileID.Sets.")) lt = lt["TileID.Sets.".Length..];
                if (lt.StartsWith("Sets.")) lt = lt["Sets.".Length..];
                if (!orderedSets.TryGetValue(lt, out var setIds))
                    throw new Exception($"unknown -2 lookfor set '{look}'");
                ids.AddRange(setIds);
            }
        }
        sbMerge.AppendLine($"    ({src}, &[{string.Join(", ", ids)}]),");
    }
}
sbMerge.AppendLine("];");
foreach (var leftover in baseCalls.Where(c => !consumedBase.Contains($"{c.Src}|{c.Look}")))
{
    // The rock-layer-gated `case 59` `-2 -> 1` arm stays in the framing chain.
    if (leftover is { Src: 59, Look: "1", Line: 81983 }) continue;
    throw new Exception(
        $"unemitted -2 base marker: {leftover.Src} <- {leftover.Look} (WorldGen.cs:{leftover.Line})");
}

sbMerge.AppendLine();
sbMerge.AppendLine("/// True when framing tile `a` rewrites a `b` neighbour to the `-2`");
sbMerge.AppendLine("/// base-material marker (`TileMergeAttempt(-2, lookfor, …)`).");
sbMerge.AppendLine("#[inline]");
sbMerge.AppendLine("#[allow(dead_code)] // see `BASE_MARKERS`: the framing chain is not wired yet");
sbMerge.AppendLine("pub fn marks_base(a: u16, b: u16) -> bool {");
sbMerge.AppendLine("    BASE_MARKERS");
sbMerge.AppendLine("        .iter()");
sbMerge.AppendLine("        .any(|(src, ids)| *src == a && ids.contains(&b))");
sbMerge.AppendLine("}");

// S1-F-8: `--check` mode — regenerate into memory and compare with the
// committed tables, exiting 1 on drift (the AGENTS "regen must produce an
// empty diff" pattern; a hand-edited or lossy-merged table fails here).
if (check)
{
    var committed = new (string path, string fresh)[]
    {
        ("sets.rs", sbSets.ToString()),
        ("emissive.rs", sbLight.ToString()),
        ("merge.rs", sbMerge.ToString()),
    };
    var drifted = false;
    foreach (var (path, fresh) in committed)
    {
        var full = Path.Combine(tiledataDir, path);
        if (!File.Exists(full))
        {
            Console.Error.WriteLine($"drift: {path} is missing");
            drifted = true;
            continue;
        }
        var current = File.ReadAllText(full);
        if (current != fresh)
        {
            var curLines = current.Split('\n');
            var freshLines = fresh.Split('\n');
            for (int i = 0; i < Math.Max(curLines.Length, freshLines.Length); i++)
            {
                var a = i < curLines.Length ? curLines[i] : "<eof>";
                var b = i < freshLines.Length ? freshLines[i] : "<eof>";
                if (a != b)
                {
                    Console.Error.WriteLine($"drift: {path}:{i + 1}");
        Console.Error.WriteLine($"  committed: {a.Trim()}");
        Console.Error.WriteLine($"  generated: {b.Trim()}");
                    break;
                }
            }
            drifted = true;
        }
    }
    if (drifted) return 1;
}

File.WriteAllText(Path.Combine(tiledataDir, "sets.rs"), sbSets.ToString());
File.WriteAllText(Path.Combine(tiledataDir, "emissive.rs"), sbLight.ToString());
File.WriteAllText(Path.Combine(tiledataDir, "merge.rs"), sbMerge.ToString());

Console.WriteLine($"sets: {sets.Count}, merge calls resolved: {mergeCalls}, output: {tiledataDir}");
Console.WriteLine($"  emissive tile types: {litCases}");
Console.WriteLine($"  wallLight: {wallLight.Count(v => v)}/{WallCount}");
Console.WriteLine($"  Dirt={sets.GetValueOrDefault("Dirt")?.Count ?? 0} " +
                  $"Mud={sets.GetValueOrDefault("Mud")?.Count ?? 0} " +
                  $"Snow={sets.GetValueOrDefault("Snow")?.Count ?? 0}");
Console.WriteLine($"  tileSolid={mainBools["tileSolid"].Count(v => v)} " +
                  $"tileBrick={mainBools["tileBrick"].Count(v => v)} " +
                  $"tileMergeDirt={mainBools["tileMergeDirt"].Count(v => v)} " +
                  $"stone={stone.Count(v => v)}");

// ---------------------------------------------------------------- helpers
// Expand the simple `for (T v = A; v <op> B; v++)` loops of the static
// constructors. The C# `Main.tile*` tables are written from literal indices
// AND from such loops (`Main.cs:10334-10342`, `:9970-9974`, `:9986-9995`,
// `:18991-18994`); this pass applies the tracked arrays in iteration order.
// Conditions inside the body (`if (num3 > 261)`, `if (Main.tileSolid[l])`) are
// evaluated per iteration; unknown assignments (tileShine2, tileFrame, ...)
// are ignored because the table is not tracked.
static void ApplyLoopAssignments(string src, Dictionary<string, bool[]> mainBools,
                                 byte[] largeFrames, byte[] wallLargeFrames)
{
    int tileCount = mainBools["tileSolid"].Length;
    int wallCount = wallLargeFrames.Length;
    var lines = src.Split('\n');
    for (int i = 0; i < lines.Length; i++)
    {
        var head = StripComment(lines[i]).Trim();
        var lm = Regex.Match(head,
            @"^for\s*\(\s*(?:int|uint|short|ushort|long|ulong|byte|sbyte)\s+(?<var>\w+)\s*=\s*(?<init>-?\d+)\s*;\s*\k<var>\s*(?<op><=|<|>=|>)\s*(?<bound>-?\d+)\s*;\s*\k<var>\s*(?:\+\+|\+=\s*(?<step>\d+))\s*\)\s*\{?$");
        if (!lm.Success) continue;
        var varName = lm.Groups["var"].Value;
        int init = int.Parse(lm.Groups["init"].Value);
        int bound = int.Parse(lm.Groups["bound"].Value);
        int step = lm.Groups["step"].Success ? int.Parse(lm.Groups["step"].Value) : 1;
        if (step <= 0) continue;

        // Locate the body: the opening brace is on the header line or the next
        // non-empty line; brace matching then yields the body lines.
        int j = i;
        if (!head.Contains('{'))
        {
            j = i + 1;
            while (j < lines.Length && StripComment(lines[j]).Trim().Length == 0) j++;
            if (j >= lines.Length || !StripComment(lines[j]).Contains('{')) continue;
        }
        var body = new List<string>();
        bool started = false;
        int depth = 0;
        int end = j;
        for (int k = j; k < lines.Length; k++)
        {
            var line = StripComment(lines[k]);
            if (!started)
            {
                if (!line.Contains('{')) continue;
                started = true;
                depth = 1;
                var after = line[(line.IndexOf('{') + 1)..];
                if (after.Trim().Length > 0) body.Add(after);
                continue;
            }
            depth += line.Count(c => c == '{') - line.Count(c => c == '}');
            if (depth <= 0)
            {
                var before = line[..Math.Max(0, line.LastIndexOf('}'))];
                if (before.Trim().Length > 0) body.Add(before);
                end = k;
                break;
            }
            body.Add(line);
        }
        if (!started) continue;

        for (int v = init, guard = 0; guard < 10000 && EvalLoopCond(v, lm.Groups["op"].Value, bound);
             v += step, guard++)
        {
            ApplyLoopBody(body, varName, v, mainBools, largeFrames, wallLargeFrames,
                          tileCount, wallCount);
        }
        i = end; // do not re-scan the expanded body
    }
}

static bool EvalLoopCond(int v, string op, int bound) => op switch
{
    "<=" => v <= bound,
    "<" => v < bound,
    ">=" => v >= bound,
    ">" => v > bound,
    _ => false,
};

static void ApplyLoopBody(List<string> body, string varName, int value,
                          Dictionary<string, bool[]> mainBools, byte[] largeFrames,
                          byte[] wallLargeFrames, int tileCount, int wallCount)
{
    int depth = 0;
    var guards = new List<(int Depth, bool Active)>();
    foreach (var raw in body)
    {
        var t = StripComment(raw).Trim();
        if (t.Length == 0) continue;
        bool active = guards.All(g => g.Active);

        // `if (cond) statement;` on one line.
        var one = Regex.Match(t, @"^if\s*\((?<c>.*)\)\s*(?<stmt>[^;]+;)$");
        if (one.Success)
        {
            if (active && EvalLoopGuard(one.Groups["c"].Value, varName, value, mainBools))
                TryApplyLoopAssignment(one.Groups["stmt"].Value, varName, value, mainBools,
                                       largeFrames, wallLargeFrames, tileCount, wallCount);
            continue;
        }
        // `if (cond)` / `if (cond) {` opens a guarded block.
        var im = Regex.Match(t, @"^if\s*\((?<c>.*)\)\s*\{?$");
        if (im.Success)
        {
            guards.Add((depth, EvalLoopGuard(im.Groups["c"].Value, varName, value, mainBools)));
            depth += t.Count(c => c == '{');
            continue;
        }

        if (active)
            TryApplyLoopAssignment(t, varName, value, mainBools, largeFrames, wallLargeFrames,
                                   tileCount, wallCount);

        depth += t.Count(c => c == '{');
        for (int k = 0; k < t.Count(c => c == '}'); k++)
        {
            depth--;
            while (guards.Count > 0 && guards[^1].Depth >= depth)
                guards.RemoveAt(guards.Count - 1);
        }
    }
}

static bool EvalLoopGuard(string cond, string varName, int value,
                          Dictionary<string, bool[]> mainBools)
{
    cond = cond.Trim();
    var lm = Regex.Match(cond, @"^(?<lhs>\w+)\s*(?<op><=|>=|==|!=|<|>)\s*(?<rhs>-?\d+)$");
    if (lm.Success && lm.Groups["lhs"].Value == varName)
    {
        int rhs = int.Parse(lm.Groups["rhs"].Value);
        return lm.Groups["op"].Value switch
        {
            "<=" => value <= rhs,
            "<" => value < rhs,
            ">=" => value >= rhs,
            ">" => value > rhs,
            "==" => value == rhs,
            _ => value != rhs,
        };
    }
    // `Main.tileSolid[l]` style derived conditions.
    var am = Regex.Match(cond, @"^(?:Main\.)?(?<arr>\w+)\[(?<idx>\w+)\]$");
    if (am.Success && am.Groups["idx"].Value == varName
        && mainBools.TryGetValue(am.Groups["arr"].Value, out var table)
        && value >= 0 && value < table.Length)
        return table[value];
    // Unknown guard: false keeps a guarded write from firing.
    return false;
}

static void TryApplyLoopAssignment(string stmt, string varName, int value,
                                   Dictionary<string, bool[]> mainBools, byte[] largeFrames,
                                   byte[] wallLargeFrames, int tileCount, int wallCount)
{
    var m = Regex.Match(stmt.Trim(),
        @"^(?:Main\.)?(?<arr>\w+)\[(?<idx>[^\]]+)\]\s*=\s*(?<val>true|false|\d+)\s*;$");
    if (!m.Success) return;
    int? idx = EvalLoopIndex(m.Groups["idx"].Value, varName, value);
    if (idx is not int id || id < 0) return;
    var arr = m.Groups["arr"].Value;
    var val = m.Groups["val"].Value;
    if (arr == "wallLargeFrames")
    {
        if (id < wallCount) wallLargeFrames[id] = byte.Parse(val);
        return;
    }
    if (arr == "tileLargeFrames")
    {
        if (id < tileCount) largeFrames[id] = byte.Parse(val);
        return;
    }
    if (!mainBools.TryGetValue(arr, out var table) || id >= tileCount) return;
    table[id] = val switch
    {
        "true" => true,
        "false" => false,
        _ => int.Parse(val) != 0,
    };
}

static int? EvalLoopIndex(string expr, string varName, int value)
{
    expr = expr.Replace("(ushort)", "").Trim();
    var m = Regex.Match(expr, @"^(?<name>[A-Za-z_]\w*|\d+)(?:\s*(?<op>[+-])\s*(?<c>\d+))?$");
    if (!m.Success) return null;
    int baseValue;
    var name = m.Groups["name"].Value;
    if (name == varName) baseValue = value;
    else if (int.TryParse(name, out var literal)) baseValue = literal;
    else return null;
    if (m.Groups["op"].Success)
    {
        int c = int.Parse(m.Groups["c"].Value);
        baseValue = m.Groups["op"].Value == "+" ? baseValue + c : baseValue - c;
    }
    return baseValue;
}

static int FindLine(string[] lines, string needle)
{
    for (int i = 0; i < lines.Length; i++)
        if (lines[i].Contains(needle)) return i;
    throw new Exception($"not found: {needle}");
}

static string StripComment(string line)
{
    var i = line.IndexOf("//", StringComparison.Ordinal);
    return i >= 0 ? line[..i] : line;
}

static List<string> SplitTopLevel(string s)
{
    var parts = new List<string>();
    int depth = 0;
    var cur = new StringBuilder();
    foreach (var c in s)
    {
        switch (c)
        {
            case '(' or '[' or '{': depth++; cur.Append(c); break;
            case ')' or ']' or '}': depth--; cur.Append(c); break;
            case ',' when depth == 0: parts.Add(cur.ToString()); cur.Clear(); break;
            default: cur.Append(c); break;
        }
    }
    if (cur.Length > 0) parts.Add(cur.ToString());
    return parts;
}

static List<int> ResolveMy(string token, string lookToken, int line, List<int>?[] caseAt,
                           string[] lines, Dictionary<string, bool[]> mainBools)
{
    var t = token.Trim();
    if (int.TryParse(t, out var lit)) return lit < 0 ? [] : [lit];
    // `type` / `tileCache.type` are the framed tile itself. The `numN` family
    // covers the `TileID.Sets.NeedsGrassFramingDirt[num]` local that decompilers
    // keep renaming (num11 in the previous decompilation, num9 in the current
    // one); it is approximated by the active case ids (the grass id itself),
    // which is what the framer expects grass variants to merge against.
    if (t == "type" || t == "tileCache.type" || Regex.IsMatch(t, @"^num\d*$"))
    {
        var cases = caseAt[line];
        if (cases is { Count: > 0 }) return cases;
        // `WorldGen.cs:81537-81559`: the outer `switch (num)` default arm frames
        // every brick / pile id against its own family (`TileMergeAttempt(num,
        // Main.tileBrick)` / `Main.tilePile`). These lines carry no active `case`
        // label, so resolve the framed ids from the lookfor bool array.
        var look = lookToken.Trim();
        if ((look == "Main.tileBrick" || look == "Main.tilePile")
            && mainBools.TryGetValue(look["Main.".Length..], out var family))
            return Enumerable.Range(0, TileCount).Where(i => family[i]).ToList();
        return [];
    }
    return [];
}

static List<int> ResolveLook(string token, Dictionary<string, SortedSet<int>> sets,
                             Dictionary<string, bool[]> mainBools, byte[] largeFrames)
{
    var t = token.Trim();
    if (int.TryParse(t, out var lit)) return [lit];
    if (t.StartsWith("TileID.Sets.")) t = t["TileID.Sets.".Length..];
    if (t.StartsWith("Main.")) t = t["Main.".Length..];
    if (sets.TryGetValue(t, out var s)) return s.ToList();
    if (mainBools.TryGetValue(t, out var arr))
        return Enumerable.Range(0, TileCount).Where(i => arr[i]).ToList();
    if (t == "tileLargeFrames")
        return Enumerable.Range(0, TileCount).Where(i => largeFrames[i] != 0).ToList();
    return [];
}

// The framed tile ids for a `TileMergeAttempt(-2, …)` call line: the nearest
// `switch (num)` case labels in the same arm, or the enclosing `if (num == N)`.
static List<int>? BaseSrcAt(string[] lines, int callLine)
{
    var labels = new List<int>();
    for (int i = callLine - 1; i >= 0 && callLine - i < 60; i--)
    {
        var t = StripComment(lines[i]).Trim();
        if (t.Length == 0) continue;
        var cm = Regex.Match(t, @"^case\s+(?<ids>[\d\s:case]+):");
        if (cm.Success)
        {
            var ids = Regex.Matches(cm.Groups["ids"].Value, @"\d+")
                .Select(x => int.Parse(x.Value)).ToList();
            labels.InsertRange(0, ids);
            continue;
        }
        if (labels.Count > 0) break;
        if (t.Contains('{') || t.Contains('}') || t.StartsWith("break;")
            || t.StartsWith("switch") || t.StartsWith("default:")
            || t.StartsWith("if") || t.StartsWith("else") || t.StartsWith("for")
            || t.StartsWith("while") || t.StartsWith("return"))
            break;
    }
    if (labels.Count > 0) return labels;

    for (int i = callLine - 1; i >= 0 && callLine - i < 60; i--)
    {
        var t = StripComment(lines[i]).Trim();
        if (t.Length == 0) continue;
        var im = Regex.Match(t, @"^(?:else\s+)?if\s*\(\s*num\s*==\s*(?<n>\d+)\s*\)$");
        if (im.Success) return [int.Parse(im.Groups["n"].Value)];
        if (t.StartsWith("case") || t.StartsWith("switch") || t.StartsWith("break;")
            || t.StartsWith("default:") || t.StartsWith("if") || t.StartsWith("else")
            || t.StartsWith("for") || t.StartsWith("while") || t.StartsWith("return"))
            break;
    }
    return null;
}

static string LastSegment(string qualified)
{
    var dot = qualified.LastIndexOf('.');
    return dot >= 0 ? qualified[(dot + 1)..] : qualified;
}

// Shortest round-trippable fixed form for the emitted table. The previous
// `0.0#####` pattern rounded the one ULP-different literal (`0.96000004f`)
// back to `0.96`; "R" keeps the exact f32 value while still printing the same
// text (`0.6`, `1.026`, `0.0`) for every other constant.
static string Fmt(float v)
{
    if (v == 0f) return "0.0";
    var s = v.ToString("R", System.Globalization.CultureInfo.InvariantCulture);
    if (!s.Contains('.') && !s.Contains('E') && !s.Contains('e')) s += ".0";
    return s;
}

static string ToRustName(string name) =>
    Regex.Replace(name, "(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_").ToUpperInvariant();

return 0;
