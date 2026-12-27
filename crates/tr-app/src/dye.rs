//! The armor-dye registry: the hand port of `DyeInitializer.LoadArmorDyes`
//! (`Initializers/DyeInitializer.cs:44-141`) plus `LoadBasicColorDyes`
//! (`:27-42`). C# assigns every item its dye generically at the end of
//! `SetDefaults` — `this.dye = (byte)GameShaders.Armor.GetShaderIdFromItemId(
//! this.type)` (`Item.cs:40903`) - so the whole item→shader mapping lives in
//! this one binding table, exactly like the vanilla `_shaderLookupDictionary`
//! (`ArmorShaderDataSet.cs:10-16`).
//!
//! The vanilla passes compile from `Main.Assets["PixelShader"]`
//! (`Main.cs:11107`) and the .fx bytecode is **not** part of the decompile —
//! every entry records its C# pass name and the core the port renders it
//! with (`sprite.wgsl`'s dye dispatch). The reconstruction is logged in
//! `docs/ANALYSIS.md` ("The dye plumbing (M3-EQUIP-4)"); every pass mode
//! 1..=41 has its reconstructed core there (A01-0009).

/// The pixel core a binding renders with (`sprite.wgsl`'s dye dispatch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DyeCore {
    /// `ArmorColored` / `ArmorColoredAndBlack` / `ArmorColoredAndSilverTrim` /
    /// `ArmorBrightnessColored`: the texel's luminance carries the texture
    /// detail, the dye color washes it (the reconstruction shared with the
    /// tile-paint `paint_recolor`, `sprite.wgsl`).
    Colored,
    /// `Armor*Gradient`: vertical lerp uColor → uSecondaryColor over the
    /// sprite, then the luminance wash.
    Gradient,
    /// Every other explicit `LoadArmorDyes` pass (`DyeInitializer.cs:80-140`):
    /// bound verbatim (pass name + parameters recorded), rendered by its own
    /// reconstructed core in `sprite.wgsl` (mode 9..=41, A01-0009; ANALYSIS
    /// "The dye plumbing (M3-EQUIP-4)").
    Explicit,
}

/// One `GameShaders.Armor.BindShader` call
/// (`ArmorShaderDataSet.BindShader`, `ArmorShaderDataSet.cs:14-19`).
// `csharp_pass`/`csharp_id`/`saturation` are the C#-diff anchors — the tests
// read them, the renderer consumes only the deduped core parameters.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct DyeEntry {
    /// The dye item the shader binds to (`GetShaderIdFromItemId`'s key).
    pub(crate) item: u16,
    /// The `ArmorShaderData` pass name — the C#-side anchor.
    pub(crate) csharp_pass: &'static str,
    /// The 1-based `BindShader` position (`_shaderDataCount` order). Not used
    /// by the renderer — the port's uniform slots are deduped parameters —
    /// kept so the table can be diffed against the C# binding order.
    pub(crate) csharp_id: u8,
    pub(crate) core: DyeCore,
    /// `UseColor(r, g, b)` (linear floats straight from the C# call).
    pub(crate) color: [f32; 3],
    /// `UseSecondaryColor(r, g, b)` — `[1, 1, 1]` when the C# binding omits
    /// it (`ArmorShaderData.cs:12` `Vector3.One`).
    pub(crate) secondary: [f32; 3],
    /// `UseSaturation(s)` — the C# setter stores it in
    /// `ArmorShaderData._uSaturation` (`ArmorShaderData.cs:14`, `:172-176`) and
    /// `Apply` uploads it on every pass (`ArmorShaderData.cs:78`);
    /// `DyeInitializer.cs:29-40` binds 1.2/1.3 for the basic families and
    /// `:52-79` binds 1.2/1.5 for the gradients. The port sends it to the GPU
    /// in `DyeParamGpu.sat` and `sprite.wgsl`'s `dye_recolor` applies it.
    pub(crate) saturation: f32,
}

// The binding macros mirror the C# calls one-to-one; each expands to the
// matching `push`es in `BindShader` order.

/// `LoadBasicColorDye(baseDyeItem, r, g, b, saturation)`'s four `BindShader`
/// calls (`DyeInitializer.cs:13-20`): base, +12 black, +31 bright
/// (`r*0.5+0.5`), +44 silver.
macro_rules! bind_basic {
    ($v:ident, $base:expr, $id:expr, $r:expr, $g:expr, $b:expr, $sat:expr) => {
        $v.push(DyeEntry {
            item: $base,
            csharp_pass: "ArmorColored",
            csharp_id: $id,
            core: DyeCore::Colored,
            color: [$r, $g, $b],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
        $v.push(DyeEntry {
            item: $base + 12,
            csharp_pass: "ArmorColoredAndBlack",
            csharp_id: $id + 1,
            core: DyeCore::Colored,
            color: [$r, $g, $b],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
        $v.push(DyeEntry {
            item: $base + 31,
            csharp_pass: "ArmorColored",
            csharp_id: $id + 2,
            core: DyeCore::Colored,
            color: [$r * 0.5 + 0.5, $g * 0.5 + 0.5, $b * 0.5 + 0.5],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
        $v.push(DyeEntry {
            item: $base + 44,
            csharp_pass: "ArmorColoredAndSilverTrim",
            csharp_id: $id + 3,
            core: DyeCore::Colored,
            color: [$r, $g, $b],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
    };
}

/// The explicit-item overload `LoadBasicColorDye(baseDyeItem, blackDyeItem,
/// brightDyeItem, silverDyeItem, r, g, b, saturation)` — same four passes,
/// ids given verbatim (the brown family, `DyeInitializer.cs:41`).
macro_rules! bind_basic4 {
    ($v:ident, $base:expr, $black:expr, $bright:expr, $silver:expr, $id:expr, $r:expr, $g:expr, $b:expr, $sat:expr) => {
        $v.push(DyeEntry {
            item: $base,
            csharp_pass: "ArmorColored",
            csharp_id: $id,
            core: DyeCore::Colored,
            color: [$r, $g, $b],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
        $v.push(DyeEntry {
            item: $black,
            csharp_pass: "ArmorColoredAndBlack",
            csharp_id: $id + 1,
            core: DyeCore::Colored,
            color: [$r, $g, $b],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
        $v.push(DyeEntry {
            item: $bright,
            csharp_pass: "ArmorColored",
            csharp_id: $id + 2,
            core: DyeCore::Colored,
            color: [$r * 0.5 + 0.5, $g * 0.5 + 0.5, $b * 0.5 + 0.5],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
        $v.push(DyeEntry {
            item: $silver,
            csharp_pass: "ArmorColoredAndSilverTrim",
            csharp_id: $id + 3,
            core: DyeCore::Colored,
            color: [$r, $g, $b],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
    };
}

macro_rules! bind_colored {
    ($v:ident, $item:expr, $id:expr, $pass:expr, $r:expr, $g:expr, $b:expr, $sat:expr) => {
        $v.push(DyeEntry {
            item: $item,
            csharp_pass: $pass,
            csharp_id: $id,
            core: DyeCore::Colored,
            color: [$r, $g, $b],
            secondary: [1.0, 1.0, 1.0],
            saturation: $sat,
        });
    };
}

macro_rules! bind_grad {
    ($v:ident, $item:expr, $id:expr, $pass:expr, $r:expr, $g:expr, $b:expr, $r2:expr, $g2:expr, $b2:expr, $sat:expr) => {
        $v.push(DyeEntry {
            item: $item,
            csharp_pass: $pass,
            csharp_id: $id,
            core: DyeCore::Gradient,
            color: [$r, $g, $b],
            secondary: [$r2, $g2, $b2],
            saturation: $sat,
        });
    };
}

macro_rules! bind_raw {
    ($v:ident, $item:expr, $id:expr, $pass:expr, $r:expr, $g:expr, $b:expr, $r2:expr, $g2:expr, $b2:expr, $sat:expr) => {
        $v.push(DyeEntry {
            item: $item,
            csharp_pass: $pass,
            csharp_id: $id,
            core: DyeCore::Explicit,
            color: [$r, $g, $b],
            secondary: [$r2, $g2, $b2],
            saturation: $sat,
        });
    };
}

/// The full `LoadBasicColorDyes` + `LoadArmorDyes` binding table
/// (`DyeInitializer.cs:27-141`), in `BindShader` order (the C# 1-based
/// shader ids). 13 basic families × 4 + 68 explicit = 120 entries.
fn build_registry() -> Vec<DyeEntry> {
    let mut v = Vec::with_capacity(120);
    bind_basic!(v, 1007, 1, 1.0, 0.0, 0.0, 1.2);
    bind_basic!(v, 1008, 5, 1.0, 0.5, 0.0, 1.2);
    bind_basic!(v, 1009, 9, 1.0, 1.0, 0.0, 1.2);
    bind_basic!(v, 1010, 13, 0.5, 1.0, 0.0, 1.2);
    bind_basic!(v, 1011, 17, 0.0, 1.0, 0.0, 1.2);
    bind_basic!(v, 1012, 21, 0.0, 1.0, 0.5, 1.2);
    bind_basic!(v, 1013, 25, 0.0, 1.0, 1.0, 1.2);
    bind_basic!(v, 1014, 29, 0.2, 0.5, 1.0, 1.2);
    bind_basic!(v, 1015, 33, 0.0, 0.0, 1.0, 1.2);
    bind_basic!(v, 1016, 37, 0.5, 0.0, 1.0, 1.2);
    bind_basic!(v, 1017, 41, 1.0, 0.0, 1.0, 1.2);
    bind_basic!(v, 1018, 45, 1.0, 0.1, 0.5, 1.3);
    // The brown family binds its four ids explicitly (`DyeInitializer.cs:41`,
    // `LoadBasicColorDye(2874, 2875, 2876, 2877, ...)`, default saturation 1).
    bind_basic4!(v, 2874, 2875, 2876, 2877, 49, 0.4, 0.2, 0.0, 1.0);
    // The BrightnessColored entries bind outside the basic families; each
    // pass keeps its own GPU mode (`dye::dye_mode` 3..8, `sprite.wgsl`): the
    // AndBlack / SilverTrim / Brightness families are distinct from Colored.
    bind_colored!(v, 1050, 53, "ArmorBrightnessColored", 0.6, 0.6, 0.6, 1.0);
    bind_colored!(v, 1037, 54, "ArmorBrightnessColored", 1.0, 1.0, 1.0, 1.0);
    bind_colored!(v, 3558, 55, "ArmorBrightnessColored", 1.5, 1.5, 1.5, 1.0);
    bind_colored!(v, 2871, 56, "ArmorBrightnessColored", 0.05, 0.05, 0.05, 1.0);
    bind_colored!(v, 3559, 57, "ArmorColoredAndBlack", 1.0, 1.0, 1.0, 1.2);
    bind_grad!(
        v,
        1031,
        58,
        "ArmorColoredGradient",
        1.0,
        0.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.2
    );
    bind_grad!(
        v,
        1032,
        59,
        "ArmorColoredAndBlackGradient",
        1.0,
        0.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.5
    );
    bind_grad!(
        v,
        3550,
        60,
        "ArmorColoredAndSilverTrimGradient",
        1.0,
        0.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.5
    );
    bind_grad!(
        v,
        1063,
        61,
        "ArmorBrightnessGradient",
        1.0,
        0.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.0
    );
    bind_grad!(
        v,
        1035,
        62,
        "ArmorColoredGradient",
        0.0,
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        1.2
    );
    bind_grad!(
        v,
        1036,
        63,
        "ArmorColoredAndBlackGradient",
        0.0,
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        1.5
    );
    bind_grad!(
        v,
        3552,
        64,
        "ArmorColoredAndSilverTrimGradient",
        0.0,
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        1.5
    );
    bind_grad!(
        v,
        1065,
        65,
        "ArmorBrightnessGradient",
        0.0,
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        1.0
    );
    bind_grad!(
        v,
        1033,
        66,
        "ArmorColoredGradient",
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.2
    );
    bind_grad!(
        v,
        1034,
        67,
        "ArmorColoredAndBlackGradient",
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.5
    );
    bind_grad!(
        v,
        3551,
        68,
        "ArmorColoredAndSilverTrimGradient",
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.5
    );
    bind_grad!(
        v,
        1064,
        69,
        "ArmorBrightnessGradient",
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.0
    );
    bind_grad!(
        v,
        1068,
        70,
        "ArmorColoredGradient",
        0.5,
        1.0,
        0.0,
        1.0,
        0.5,
        0.0,
        1.5
    );
    bind_grad!(
        v,
        1069,
        71,
        "ArmorColoredGradient",
        0.0,
        1.0,
        0.5,
        0.0,
        0.5,
        1.0,
        1.5
    );
    bind_grad!(
        v,
        1070,
        72,
        "ArmorColoredGradient",
        1.0,
        0.0,
        0.5,
        0.5,
        0.0,
        1.0,
        1.5
    );
    // Colors omitted in C# stay at `ArmorShaderData`'s `Vector3.One` default
    // (`ArmorShaderData.cs:10-12`) — recorded as [1,1,1], not [0,0,0].
    bind_raw!(
        v,
        1066,
        73,
        "ArmorColoredRainbow",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        1067,
        74,
        "ArmorBrightnessRainbow",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3556,
        75,
        "ArmorMidnightRainbow",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        2869,
        76,
        "ArmorLivingFlame",
        1.0,
        0.9,
        0.0,
        1.0,
        0.2,
        0.0,
        1.0
    );
    bind_raw!(
        v,
        2870,
        77,
        "ArmorLivingRainbow",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        2873,
        78,
        "ArmorLivingOcean",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3026,
        79,
        "ArmorReflectiveColor",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3027,
        80,
        "ArmorReflectiveColor",
        1.5,
        1.2,
        0.5,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3553,
        81,
        "ArmorReflectiveColor",
        1.35,
        0.7,
        0.4,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3554,
        82,
        "ArmorReflectiveColor",
        0.25,
        0.0,
        0.7,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3555,
        83,
        "ArmorReflectiveColor",
        0.4,
        0.4,
        0.4,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3190,
        84,
        "ArmorReflective",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    // `TeamArmorShaderData` binds pass "ArmorColored" but overrides the color
    // per team at apply time (default Vector3.One recorded here); without a
    // team C# runs its "Default" pass (`TeamArmorShaderData.cs:36-39`), which
    // `sprite.wgsl` mode 17 renders plain.
    bind_raw!(
        v,
        1969,
        85,
        "ArmorColored",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        2864,
        86,
        "ArmorMartian",
        0.0,
        2.0,
        3.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        2872,
        87,
        "ArmorInvert",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        2878,
        88,
        "ArmorWisp",
        0.7,
        1.0,
        0.9,
        0.35,
        0.85,
        0.8,
        1.0
    );
    bind_raw!(v, 2879, 89, "ArmorWisp", 1.0, 1.2, 0.0, 1.0, 0.6, 0.3, 1.0);
    bind_raw!(v, 2885, 90, "ArmorWisp", 1.2, 0.8, 0.0, 0.8, 0.2, 0.0, 1.0);
    bind_raw!(v, 2884, 91, "ArmorWisp", 1.0, 0.0, 1.0, 1.0, 0.3, 0.6, 1.0);
    bind_raw!(
        v,
        2883,
        92,
        "ArmorHighContrastGlow",
        0.0,
        1.0,
        0.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(v, 3025, 93, "ArmorFlow", 1.0, 0.5, 1.0, 0.6, 0.1, 1.0, 1.0);
    bind_raw!(
        v,
        3039,
        94,
        "ArmorTwilight",
        0.5,
        0.1,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(v, 3040, 95, "ArmorAcid", 0.5, 1.0, 0.3, 1.0, 1.0, 1.0, 1.0);
    bind_raw!(
        v,
        3041,
        96,
        "ArmorMushroom",
        0.05,
        0.2,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(v, 3042, 97, "ArmorPhase", 0.4, 0.2, 1.5, 1.0, 1.0, 1.0, 1.0);
    bind_raw!(v, 3560, 98, "ArmorAcid", 0.9, 0.2, 0.2, 1.0, 1.0, 1.0, 1.0);
    bind_raw!(v, 3561, 99, "ArmorGel", 0.4, 0.7, 1.4, 0.0, 0.0, 0.1, 1.0);
    bind_raw!(
        v, 3562, 100, "ArmorGel", 1.4, 0.75, 1.0, 0.45, 0.1, 0.3, 1.0
    );
    bind_raw!(
        v, 3024, 101, "ArmorGel", -0.5, -1.0, 0.0, 1.5, 1.0, 2.2, 1.0
    );
    bind_raw!(
        v, 4663, 102, "ArmorGel", 2.6, 0.6, 0.6, 0.2, -0.2, -0.2, 1.0
    );
    bind_raw!(
        v, 4662, 103, "ArmorFog", 0.95, 0.95, 0.95, 0.3, 0.3, 0.3, 1.0
    );
    bind_raw!(
        v,
        4778,
        104,
        "ArmorHallowBoss",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3534,
        105,
        "ArmorMirage",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(v, 3028, 106, "ArmorAcid", 0.5, 0.7, 1.5, 1.0, 1.0, 1.0, 1.0);
    bind_raw!(
        v,
        3557,
        107,
        "ArmorPolarized",
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(v, 3978, 108, "ColorOnly", 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0);
    bind_raw!(
        v,
        3038,
        109,
        "ArmorHades",
        0.5,
        0.7,
        1.3,
        0.5,
        0.7,
        1.3,
        1.0
    );
    bind_raw!(
        v,
        3600,
        110,
        "ArmorHades",
        0.7,
        0.4,
        1.5,
        0.7,
        0.4,
        1.5,
        1.0
    );
    bind_raw!(
        v,
        3597,
        111,
        "ArmorHades",
        1.5,
        0.6,
        0.4,
        1.5,
        0.6,
        0.4,
        1.0
    );
    bind_raw!(
        v,
        3598,
        112,
        "ArmorHades",
        0.1,
        0.1,
        0.1,
        0.4,
        0.05,
        0.025,
        1.0
    );
    bind_raw!(v, 3599, 113, "ArmorLoki", 0.1, 0.1, 0.1, 1.0, 1.0, 1.0, 1.0);
    bind_raw!(
        v,
        3533,
        114,
        "ArmorShiftingSands",
        1.1,
        1.0,
        0.5,
        0.7,
        0.5,
        0.3,
        1.0
    );
    bind_raw!(
        v,
        3535,
        115,
        "ArmorShiftingPearlsands",
        1.1,
        0.8,
        0.9,
        0.35,
        0.25,
        0.44,
        1.0
    );
    bind_raw!(
        v,
        3526,
        116,
        "ArmorSolar",
        1.0,
        0.0,
        0.0,
        1.0,
        1.0,
        0.0,
        1.0
    );
    bind_raw!(
        v,
        3527,
        117,
        "ArmorNebula",
        1.0,
        0.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3528,
        118,
        "ArmorVortex",
        0.1,
        0.5,
        0.35,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(
        v,
        3529,
        119,
        "ArmorStardust",
        0.4,
        0.6,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0
    );
    bind_raw!(v, 3530, 120, "ArmorVoid", 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0);
    v
}

static REGISTRY: std::sync::OnceLock<Vec<DyeEntry>> = std::sync::OnceLock::new();

fn registry() -> &'static [DyeEntry] {
    REGISTRY.get_or_init(build_registry)
}

/// One uniform-table row (`sprite.wgsl`'s `DyeParam`): the core selector, the
/// C# `_uSaturation` (`ArmorShaderData.cs:14,78,172-176`) and the two colors,
/// 16-byte aligned for the buffer upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DyeParamGpu {
    /// The `dye_mode` pass selector (`1..=8` Colored/Gradient families,
    /// `9..=41` explicit `LoadArmorDyes` passes; `sprite.wgsl` dispatch).
    pub(crate) mode: u32,
    /// `ArmorShaderData._uSaturation` (default 1.0, `DyeInitializer` 1.2/1.3/1.5).
    pub(crate) sat: f32,
    pub(crate) _pad: [u32; 2],
    /// rgb + unused w.
    pub(crate) color: [f32; 4],
    pub(crate) secondary: [f32; 4],
}

/// The uniform table's hard cap (`sprite.rs` uploads must fit). One row per
/// C# `BindShader` binding (120), so the table holds 120 live rows; 128
/// leaves headroom (`sprite.wgsl`'s `array<DyeParam, 128>`).
pub(crate) const MAX_DYE_SLOTS: usize = 128;

static PARAMS: std::sync::OnceLock<Vec<DyeParamGpu>> = std::sync::OnceLock::new();

/// The parameter table: index `i` is the per-instance dye value `i + 1`
/// (0 stays "no dye"). Every binding has its own pass `mode` (`dye_mode`), so
/// each C# binding keeps its own row (the `all()` guard only skips a true
/// duplicate row, of which there are none today) and slot `i + 1` equals the
/// C# 1-based shader id (`ArmorShaderDataSet.cs:14-19`). `UseSaturation`
/// rides `DyeParamGpu.sat` into `sprite.wgsl`'s `dye_recolor`.
fn build_params() -> Vec<DyeParamGpu> {
    let mut out: Vec<DyeParamGpu> = Vec::new();
    for e in registry() {
        let (mode, color, secondary) = entry_row(e);
        let sat = if mode == 0 { 1.0 } else { e.saturation };
        if out.iter().any(|p| {
            p.mode == mode && p.color == color && p.secondary == secondary && p.sat == sat
        }) {
            continue;
        }
        out.push(DyeParamGpu {
            mode,
            sat,
            _pad: [0; 2],
            color,
            secondary,
        });
    }
    // A07-0274 — `TeamArmorShaderData.Apply` (`TeamArmorShaderData.cs:36-42`,
    // `DyeInitializer.cs:92`): with a team and `Main.netMode != 0` C# runs the
    // mode-1 ArmorColored pass with `Main.teamColor[player.team]`
    // (`Main.cs:6942-6947`). One row per team 1..=5 sits after the 120
    // bindings (`team_dye_slot` = 121..=125); item 1969's own row stays mode
    // 17 (the Default pass for team 0 / singleplayer).
    for team in 1..=5u8 {
        let [r, g, b] = crate::chat::team_color(team);
        out.push(DyeParamGpu {
            mode: 1,
            sat: 1.0,
            _pad: [0; 2],
            color: [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                1.0,
            ],
            secondary: [1.0, 1.0, 1.0, 1.0],
        });
    }
    assert!(out.len() <= MAX_DYE_SLOTS, "dye param slots overflow");
    out
}

/// A07-0274 — the first team row's 0-based index in the dye table: five
/// `Main.teamColor[1..=5]` rows are appended after the 120 C# bindings.
pub(crate) const TEAM_DYE_SLOT_BASE: usize = 120;

/// A07-0274 / `TeamArmorShaderData.Apply` (`TeamArmorShaderData.cs:36-42`):
/// the 1-based dye slot carrying `Main.teamColor[team]` when `net_mode != 0`
/// and `team` is 1..=5, else 0 (C# takes the "Default" pass: `player == null
/// || player.team == 0 || Main.netMode == 0`).
pub(crate) fn team_dye_slot(team: i32, net_mode: u8) -> u32 {
    if net_mode != 0 && (1..=5).contains(&team) {
        (TEAM_DYE_SLOT_BASE + team as usize) as u32
    } else {
        0
    }
}

/// The entry's `UseColor` (rgb + unused w). `UseSaturation` is not folded
/// here: it travels in `DyeParamGpu.sat` and is applied by `sprite.wgsl`'s
/// `dye_recolor` (`ArmorShaderData.cs:78,172-176`; `DyeInitializer.cs:29-40`,
/// `:52-79`).
fn dye_color(e: &DyeEntry) -> [f32; 4] {
    let [r, g, b] = e.color;
    [r, g, b, 1.0]
}

fn dye_secondary(e: &DyeEntry) -> [f32; 4] {
    let [r, g, b] = e.secondary;
    [r, g, b, 1.0]
}

/// The `sprite.wgsl` dye-pass selector for one binding. C# stores one
/// `ArmorShaderData` per `BindShader` call (`ArmorShaderDataSet.cs:14-19`)
/// and `Apply` runs that shader's `Passes[_passName]` (`ShaderData.cs`), so
/// the pass identity is carried into the GPU row and distinct passes never
/// share a slot. 1..8 = the Colored/Gradient families (`DyeInitializer.cs:16-19`,
/// `:48-79`); 9..41 = the explicit `LoadArmorDyes` passes (`:80-140`);
/// 0 = plain (no binding uses it: every dye item has a nonzero shader id).
fn dye_mode(e: &DyeEntry) -> u32 {
    match e.core {
        DyeCore::Colored => match e.csharp_pass {
            "ArmorColoredAndBlack" => 3,
            "ArmorColoredAndSilverTrim" => 5,
            "ArmorBrightnessColored" => 7,
            _ => 1,
        },
        DyeCore::Gradient => match e.csharp_pass {
            "ArmorColoredAndBlackGradient" => 4,
            "ArmorColoredAndSilverTrimGradient" => 6,
            "ArmorBrightnessGradient" => 8,
            _ => 2,
        },
        DyeCore::Explicit => match e.csharp_pass {
            "ArmorColoredRainbow" => 9,
            "ArmorBrightnessRainbow" => 10,
            "ArmorMidnightRainbow" => 11,
            "ArmorLivingFlame" => 12,
            "ArmorLivingRainbow" => 13,
            "ArmorLivingOcean" => 14,
            "ArmorReflectiveColor" => 15,
            "ArmorReflective" => 16,
            // `TeamArmorShaderData` (1969, `DyeInitializer.cs:92`) — overrides
            // the color per team at apply time.
            "ArmorColored" => 17,
            "ArmorMartian" => 18,
            "ArmorInvert" => 19,
            "ArmorWisp" => 20,
            "ArmorHighContrastGlow" => 21,
            "ArmorFlow" => 22,
            "ArmorTwilight" => 23,
            "ArmorAcid" => 24,
            "ArmorMushroom" => 25,
            "ArmorPhase" => 26,
            "ArmorGel" => 27,
            "ArmorFog" => 28,
            "ArmorHallowBoss" => 29,
            "ArmorMirage" => 30,
            "ArmorPolarized" => 31,
            "ColorOnly" => 32,
            "ArmorHades" => 33,
            "ArmorLoki" => 34,
            "ArmorShiftingSands" => 35,
            "ArmorShiftingPearlsands" => 36,
            "ArmorSolar" => 37,
            "ArmorNebula" => 38,
            "ArmorVortex" => 39,
            "ArmorStardust" => 40,
            "ArmorVoid" => 41,
            _ => 0,
        },
    }
}

fn dye_unset(v: [f32; 3]) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}

/// The `(mode, color, secondary)` row a binding contributes to the uniform
/// table. Every binding keeps its own pass `mode` (`dye_mode`), so the
/// table's rows are 1:1 with the C# `_shaderData` entries (no dedupe collapse
/// of distinct passes; `shader_id_for` then equals the C# 1-based shader id).
/// `DyeCore::Explicit` entries restore C#'s `Vector3.One` defaults for a
/// zero `UseColor`/`UseSecondaryColor` (`ArmorShaderData.cs:10-12`; the
/// `bind_raw!` calls at `DyeInitializer.cs:80-140` record `[1,1,1]` there).
fn entry_row(e: &DyeEntry) -> (u32, [f32; 4], [f32; 4]) {
    let mode = dye_mode(e);
    match e.core {
        DyeCore::Colored => (mode, dye_color(e), dye_secondary(e)),
        DyeCore::Gradient => (mode, dye_color(e), dye_secondary(e)),
        DyeCore::Explicit => {
            let color = if dye_unset(e.color) {
                [1.0, 1.0, 1.0]
            } else {
                e.color
            };
            let secondary = if dye_unset(e.secondary) {
                [1.0, 1.0, 1.0]
            } else {
                e.secondary
            };
            (
                mode,
                [color[0], color[1], color[2], 1.0],
                [secondary[0], secondary[1], secondary[2], 1.0],
            )
        }
    }
}

/// The deduped uniform table, in first-binding order.
pub(crate) fn dye_params() -> &'static [DyeParamGpu] {
    PARAMS.get_or_init(build_params)
}

/// `GameShaders.Armor.GetShaderIdFromItemId(type)` (`Item.cs:40903`) — 0 = not
/// a dye, else the 1-based dye slot, which with one row per binding equals the
/// C# 1-based `BindShader` id (`ArmorShaderDataSet.cs:14-19,54-61`). The
/// per-tick `c*` cache and the per-instance render channel both carry this
/// value.
pub(crate) fn shader_id_for(kind: u16) -> u32 {
    let Some(e) = registry().iter().find(|e| e.item == kind) else {
        return 0;
    };
    let (mode, color, secondary) = entry_row(e);
    let sat = if mode == 0 { 1.0 } else { e.saturation };
    dye_params()
        .iter()
        .position(|p| {
            p.mode == mode && p.color == color && p.secondary == secondary && p.sat == sat
        })
        .map_or(0, |i| i as u32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DW-1.1: the registry mirrors `LoadBasicColorDyes` + `LoadArmorDyes`
    /// call-for-call — 13×4 basic + 68 explicit bindings, unique items, the
    /// C# ids contiguous from 1.
    #[test]
    fn registry_mirrors_load_armordyes() {
        let reg = registry();
        assert_eq!(reg.len(), 120);
        for (i, e) in reg.iter().enumerate() {
            assert_eq!(e.csharp_id as usize, i + 1, "binding order at {}", e.item);
        }
        let mut items: Vec<u16> = reg.iter().map(|e| e.item).collect();
        items.sort_unstable();
        items.dedup();
        assert_eq!(items.len(), reg.len(), "duplicate item binding");
        // The basic family arithmetic: Red Dye 1007, "and Black" +12, Bright
        // +31, "and Silver" +44 (`LoadBasicColorDye`, `DyeInitializer.cs:13-20`).
        let red = |item: u16| reg.iter().find(|e| e.item == item).unwrap();
        assert_eq!(red(1007).csharp_pass, "ArmorColored");
        assert_eq!(red(1019).csharp_pass, "ArmorColoredAndBlack");
        assert_eq!(red(1038).csharp_pass, "ArmorColored");
        assert_eq!(red(1038).color, [1.0, 0.5, 0.5], "bright = r*0.5+0.5");
        assert_eq!(red(1051).csharp_pass, "ArmorColoredAndSilverTrim");
        // The brown family binds its ids explicitly (`:41`).
        assert_eq!(red(2876).csharp_pass, "ArmorColored");
        assert_eq!(red(2876).color, [0.7, 0.6, 0.5]);
        // Pinned explicit entries (`:48-52`, `:140`).
        assert_eq!(red(2871).csharp_pass, "ArmorBrightnessColored");
        assert_eq!(red(2871).color, [0.05, 0.05, 0.05]);
        assert_eq!(red(3530).csharp_pass, "ArmorVoid");
        assert_eq!(red(3530).core, DyeCore::Explicit);
    }

    /// DW-1.2: `shader_id_for` is 1:1 with the C# 1-based `BindShader` ids
    /// (`ArmorShaderDataSet.cs:14-19`) and returns 0 for non-dyes.
    #[test]
    fn shader_ids_match_csharp_ids_and_default_to_zero() {
        assert_eq!(shader_id_for(89), 0, "Copper Helmet is not a dye");
        assert_eq!(shader_id_for(0), 0);
        for e in registry() {
            assert_eq!(shader_id_for(e.item), e.csharp_id as u32, "item {}", e.item);
        }
        // Distinct C# passes never share a slot: Silver Dye (1037,
        // ArmorBrightnessColored id 54) vs white "and Black" (3559, id 57),
        // and the red gradients 1031/1032/3550/1063 (ids 58/59/60/61).
        assert_ne!(shader_id_for(1037), 0);
        assert_ne!(shader_id_for(1037), shader_id_for(3559));
        let red_grad = shader_id_for(1031);
        assert_ne!(red_grad, 0);
        assert_ne!(red_grad, shader_id_for(1032));
        assert_ne!(red_grad, shader_id_for(3550));
        assert_ne!(red_grad, shader_id_for(1063));
        // Bright Red (1038) differs from Red (1007).
        assert_ne!(shader_id_for(1038), shader_id_for(1007));
        // Every binding (unported passes included, F7) keeps a distinct nonzero
        // shader id — the table's rows are 1:1 with the 120 bindings.
        assert_ne!(shader_id_for(1066), 0, "unported Rainbow keeps a nonzero id");
        let mut ids: Vec<u32> = registry().iter().map(|e| shader_id_for(e.item)).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 120, "shader ids must be 1:1 with the bindings");
    }

    /// DW-1.3: registry sanity ONLY — every binding with a non-default
    /// `UseSaturation` has HSL-saturated input colors. The saturation itself
    /// is carried in `DyeParamGpu.sat` to `sprite.wgsl`'s `dye_recolor`
    /// (C# `ArmorShaderData.cs:78,172-176`); `param_table_fits_and_round_trips`
    /// pins that it reaches the GPU row.
    #[test]
    fn vanilla_dye_colors_are_saturated() {
        let saturated = |c: [f32; 3]| {
            let [r, g, b] = c.map(|v: f32| v.clamp(0.0, 1.0));
            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            let l = (max + min) / 2.0;
            if l <= 0.0 || l >= 1.0 {
                return true; // black/white cannot saturate further
            }
            let s0 = if l > 0.5 {
                (max - min) / (2.0 - max - min)
            } else {
                (max - min) / (max + min)
            };
            s0 >= 0.999
        };
        for e in registry() {
            if e.saturation == 1.0 {
                continue; // the fold is trivially a no-op here
            }
            assert!(saturated(e.color), "item {} color {:?}", e.item, e.color);
            assert!(
                saturated(e.secondary),
                "item {} secondary {:?}",
                e.item,
                e.secondary
            );
        }
    }

    /// c0619: the raw `UseSaturation` values stay recorded verbatim for the
    /// future GPU parameter (`DyeInitializer.cs:29` red 1.2, `:40` pink 1.3,
    /// `:54-56` gradient 1.2/1.5; 3526 keeps `ArmorShaderData.cs:14`'s 1.0).
    #[test]
    fn saturation_values_are_recorded_for_the_gpu_follow_up() {
        let sat = |item: u16| {
            registry()
                .iter()
                .find(|e| e.item == item)
                .unwrap()
                .saturation
        };
        assert_eq!(sat(1007), 1.2);
        assert_eq!(sat(1018), 1.3);
        assert_eq!(sat(1031), 1.2);
        assert_eq!(sat(1032), 1.5);
        assert_eq!(sat(3526), 1.0);
    }

    /// The uniform table stays inside the buffer cap and keeps its contract:
    /// one row per binding (120) plus the 5 A07-0274 team-color rows, every
    /// pass mode 1..=41 present (no pass collapses onto the plain mode 0),
    /// `shader_id_for` round-trips through it.
    #[test]
    fn param_table_fits_and_round_trips() {
        let params = dye_params();
        assert!(!params.is_empty());
        assert!(params.len() <= MAX_DYE_SLOTS);
        assert_eq!(
            params.len(),
            TEAM_DYE_SLOT_BASE + 5,
            "one uniform row per C# binding (120) + the five team rows"
        );
        for p in params {
            // 0 = plain (unused: every dye binding carries a pass mode);
            // 1..=8 = Colored/Gradient families, 9..=41 = explicit passes.
            assert!((1..=41).contains(&p.mode), "mode {}", p.mode);
        }
        for mode in 1..=41u32 {
            assert!(params.iter().any(|p| p.mode == mode), "mode {} missing", mode);
        }
        for e in registry() {
            let id = shader_id_for(e.item);
            let p = &params[(id - 1) as usize];
            assert_eq!(p.mode, dye_mode(e), "item {}", e.item);
            assert_eq!(p.color[3], 1.0);
            assert_eq!(p.sat, e.saturation, "saturation reaches the GPU row");
        }
        // Distinct UseSaturation values get distinct rows (1007 sat 1.2 vs
        // the sat-1.0 defaults; 1032 sat 1.5 vs 1031 sat 1.2).
        let sat_of = |item: u16| params[(shader_id_for(item) - 1) as usize].sat;
        assert_eq!(sat_of(1007), 1.2);
        assert_eq!(sat_of(1018), 1.3);
        assert_eq!(sat_of(1031), 1.2);
        assert_eq!(sat_of(1032), 1.5);
        assert_eq!(sat_of(1037), 1.0);
        assert_eq!(sat_of(3559), 1.2);
        assert_eq!(sat_of(3526), 1.0);
        // No binding collapses onto the plain mode-0 row any more.
        assert!(params.iter().all(|p| p.mode != 0));
    }

    /// A01-0009: every explicit `dye_mode` (1..=41) has its own core in
    /// `sprite.wgsl`'s `dye_recolor` before the unknown-mode wash fallback,
    /// the shader receives the sprite-local `grad_u` for the time/noise
    /// cores, and representative bindings carry their C# pass mode and
    /// colors (source-scan — no GPU needed; the formula bodies themselves are
    /// reconstructions pinned by `sprite_wgsl_compiles_headless`).
    #[test]
    fn a01_0009_every_dye_mode_has_a_shader_core() {
        let src = include_str!("../../tr-render/src/sprite.wgsl");
        let fallback = src
            .find("// Fallback for an unknown mode only")
            .expect("the unknown-mode wash fallback must stay documented");
        let mut emitted: Vec<u32> = registry().iter().map(dye_mode).collect();
        emitted.sort_unstable();
        emitted.dedup();
        assert_eq!(emitted, (1..=41).collect::<Vec<u32>>(), "dye_mode 1..=41");
        for mode in &emitted {
            let needle = format!("p.mode == {mode}u");
            let pos = src
                .find(&needle)
                .unwrap_or_else(|| panic!("sprite.wgsl has no core for dye mode {mode}"));
            assert!(
                pos < fallback,
                "dye mode {mode} only reaches the wash fallback"
            );
        }
        // The pass cores read `in.grad_u` (sprite-local x) alongside grad_v.
        assert!(src.contains("fn dye_recolor(tex: vec4<f32>, dye: u32, grad_v: f32, grad_u: f32)"));
        assert!(src.contains("in.grad_v, in.grad_u)"));
        // Representative explicit bindings: C# pass mode + recorded colors
        // (`DyeInitializer.cs:83,95,106,130,140`).
        let row = |item: u16| {
            let id = shader_id_for(item);
            assert_ne!(id, 0);
            dye_params()[(id - 1) as usize]
        };
        let living_flame = row(2869);
        assert_eq!(living_flame.mode, 12);
        assert_eq!(living_flame.color, [1.0, 0.9, 0.0, 1.0]);
        assert_eq!(living_flame.secondary, [1.0, 0.2, 0.0, 1.0]);
        let wisp = row(2878);
        assert_eq!(wisp.mode, 20);
        assert_eq!(wisp.color, [0.7, 1.0, 0.9, 1.0]);
        assert_eq!(wisp.secondary, [0.35, 0.85, 0.8, 1.0]);
        let gel = row(3561);
        assert_eq!(gel.mode, 27);
        assert_eq!(gel.color, [0.4, 0.7, 1.4, 1.0]);
        assert_eq!(gel.secondary, [0.0, 0.0, 0.1, 1.0]);
        let solar = row(3526);
        assert_eq!(solar.mode, 37);
        assert_eq!(solar.color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(solar.secondary, [1.0, 1.0, 0.0, 1.0]);
        assert_eq!(row(3530).mode, 41);
        // The wash fallback is still the closing branch of `dye_recolor`.
        assert!(src[fallback..].contains("return vec4<f32>(srgb_decode_rgb(c) * lum, tex.a);"));
    }

    /// A07-0136 — the registry keeps `DyeInitializer`'s out-of-unit uColors
    /// verbatim (`DyeInitializer.cs:50,93,106-113,121`): no CPU clamp to
    /// [0,1], so the brightness/gel/phase/hades multipliers reach the shader.
    #[test]
    fn a07_0136_dye_rows_keep_out_of_unit_colors() {
        let row = |item: u16| dye_params()[(shader_id_for(item) - 1) as usize];
        let bright = row(3558);
        assert_eq!(bright.mode, 7);
        assert_eq!(bright.color, [1.5, 1.5, 1.5, 1.0]);
        let martian = row(2864);
        assert_eq!(martian.mode, 18);
        assert_eq!(martian.color, [0.0, 2.0, 3.0, 1.0]);
        let gel = row(3024);
        assert_eq!(gel.mode, 27);
        assert_eq!(gel.color, [-0.5, -1.0, 0.0, 1.0]);
        assert_eq!(gel.secondary, [1.5, 1.0, 2.2, 1.0]);
        let phase = row(3042);
        assert_eq!(phase.mode, 26);
        assert_eq!(phase.color, [0.4, 0.2, 1.5, 1.0]);
        let hades = row(3038);
        assert_eq!(hades.mode, 33);
        assert_eq!(hades.color, [0.5, 0.7, 1.3, 1.0]);

        // The shader's `dye_saturate` no longer clamps; the only clamp left on
        // the dye path is the final store in `fs_main`.
        let src = include_str!("../../tr-render/src/sprite.wgsl").replace("\r\n", "\n");
        let src = src.as_str();
        let start = src.find("fn dye_saturate(").expect("dye_saturate");
        let body = &src[start..start + src[start..].find("\n}\n").unwrap() + 3];
        assert!(!body.contains("clamp"), "dye_saturate must not clamp:\n{body}");
        assert!(src.contains("return vec4<f32>(clamp(tint, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);"));
    }

    /// A07-0273 — ColorOnly (3978, pass mode 32) keeps the default One uColor;
    /// the gamma-domain byte product is formed in `sprite.wgsl` mode 32.
    #[test]
    fn a07_0273_color_only_row_is_default_white() {
        let row = dye_params()[(shader_id_for(3978) - 1) as usize];
        assert_eq!(row.mode, 32);
        assert_eq!(row.color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(row.secondary, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(row.sat, 1.0);
    }

    /// A07-0274 — Team Dye (1969) keeps its mode-17 plain row for team 0 /
    /// singleplayer, and five mode-1 ArmorColored rows carry
    /// `Main.teamColor[1..=5]` (`Main.cs:6942-6947`) as slots 121..=125.
    #[test]
    fn a07_0274_team_dye_selects_the_team_color_row_in_multiplayer() {
        let team_id = shader_id_for(1969);
        assert_eq!(team_id, 85);
        let own = dye_params()[(team_id - 1) as usize];
        assert_eq!(own.mode, 17, "team 0 / singleplayer is the Default pass");
        let params = dye_params();
        assert!(params.len() <= MAX_DYE_SLOTS);
        assert_eq!(params.len(), TEAM_DYE_SLOT_BASE + 5);
        for team in 1..=5u8 {
            let slot = team_dye_slot(team as i32, 2);
            assert_eq!(slot, (TEAM_DYE_SLOT_BASE + team as usize) as u32);
            let p = params[(slot - 1) as usize];
            let [r, g, b] = crate::chat::team_color(team);
            assert_eq!(p.mode, 1, "team {team} runs the ArmorColored wash");
            assert_eq!(
                p.color,
                [
                    f32::from(r) / 255.0,
                    f32::from(g) / 255.0,
                    f32::from(b) / 255.0,
                    1.0
                ],
                "team {team} color"
            );
            assert_eq!(p.sat, 1.0);
            assert_eq!(team_dye_slot(team as i32, 1), slot, "client netMode 1");
            assert_eq!(team_dye_slot(team as i32, 0), 0, "singleplayer Default");
        }
        assert_eq!(team_dye_slot(0, 2), 0, "team 0 takes Default");
        assert_eq!(team_dye_slot(6, 2), 0, "out of Main.teamColor range");
        assert_eq!(team_dye_slot(-1, 2), 0);

        // The player draw remaps Team Dye on the body and the dodge-ghost
        // copies; the shader's mode 17 row stays the plain Default texel.
        let entities = include_str!("render/entities.rs").replace("\r\n", "\n");
        assert!(entities.contains("remap_team_dye(&mut layers, player.team, net_mode);"));
        assert!(entities.contains("remap_team_dye(&mut layers, copy.team, net_mode);"));
        let wgsl = include_str!("../../tr-render/src/sprite.wgsl").replace("\r\n", "\n");
        let at = wgsl.find("if (p.mode == 17u) {").expect("mode 17 core");
        let block = &wgsl[at..at + wgsl[at..].find("\n    }\n").unwrap()];
        assert!(block.contains("return tex;"), "team 0 / SP keeps the plain texel");
    }
}
