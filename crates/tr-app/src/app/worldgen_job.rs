//! The world-generation worker — `WorldGen.CreateNewWorld`'s
//! `Task.Factory.StartNew(worldGenCallback)` (`WorldGen.cs:6553-6571`;
//! `StartNew` at `:6567-6570`) and the `worldGenCallback` body
//! (`:6537-6551`): the generation runs off the
//! frame thread while `UIWorldLoad` draws the progress, then the callback
//! saves (`WorldFile.SaveNewWorld`, `:6543` — only on the completed arm)
//! and the menu hops to 6 (`:6545-6548`), which the next `UpdateMenu`
//! turns into the world select (`Main.cs:49468-49472`).
//!
//! The progress/controller pair is the C#'s `WorldGenerator.
//! CurrentGenerationProgress` / `CurrentController` statics
//! (`WorldGenerator.cs:400-402`): the port parks them on the one live job
//! the App owns (`App.world_gen_job`). The worker implements
//! [`tr_core::worldgen::pipeline::GenProgressHook`] over the shared
//! `GenerationProgress` (the S1-E-17 seam); `QueuedAbort` is the atomic the
//! loading screen's Inventory trigger sets (`UIWorldLoad.cs:54-58`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tr_core::generation_progress::GenerationProgress;
use tr_core::worldgen::pipeline::{GenOutcome, GenProgressHook};

use crate::ui::world_creation::{self, NewWorldDraft};
use crate::ui::world_load::WorldLoadFlags;

/// The worker's outcome — `worldGenCallback`'s tail state
/// (`WorldGen.cs:6540-6550`): the saved path on the completed arm, the
/// abort flag (`GenerateWorld` returned false, `:6540-6544` — no save), or
/// the save error (the port's own arm; the vanilla `SaveNewWorld` failure
/// throws into the task).
#[derive(Clone, Debug)]
pub(crate) enum JobResult {
    /// `WorldFile.SaveNewWorld` succeeded (`:6543`).
    Saved(PathBuf),
    /// `QueuedAbort` broke the pass loop (`WorldGenerator.cs:435-439`);
    /// the partial world is discarded, exactly as the C# skips the save.
    Aborted,
    /// The save failed or the worker panicked (`run_worker_guarded`, c0428;
    /// the port surfaces the error through `front_hint`).
    Failed(String),
}

/// The shared progress snapshot the loading screen reads —
/// `UIWorldLoad.Draw`'s `_progress` latch (`UIWorldLoad.cs:69`, `:83-85`).
#[derive(Clone, Debug, Default)]
pub(crate) struct ProgressSnapshot {
    pub total_progress: f64,
    pub value: f64,
    pub message: String,
    /// The running step's display name (`Controller.CurrentPass.Name`,
    /// `UIWorldGenDebug.cs:241`) — "" between steps / before the first.
    /// The `UIWorldGenDebug` driver's `PassState.running` reads it
    /// (W4-f23 closeout item 1).
    pub current_step: String,
    /// The completed-step count (`WorldGen.Manifest.GenPassResults.Count`,
    /// `UIWorldGenDebug.cs:243`) — `PassState.completed` is `count > index`.
    pub completed_steps: usize,
}

/// `WorldFile.CreateMetadata`'s identity stamp (`WorldFile.cs:594-608`):
/// `CreationTime = DateTime.Now` (`:604`), `WorldGeneratorVersion` (`:607`), `UniqueId =
/// Guid.NewGuid()` (`:608`). `FinishCreatingWorld` runs `CreateMetadata` BEFORE
/// `WorldGen.CreateNewWorld` launches the worker (`UIWorldCreation.cs:985`,
/// `:1004`), so the creation clock is the moment the player started creating
/// the world — not the end of generation (c0429). `WorldId` is drawn from
/// `genRand` in the pipeline's Reset replay (`WorldGen.cs:11364`).
#[derive(Clone, Copy, Debug)]
struct CreatedIdentity {
    creation_time: i64,
    generator_version: u64,
    unique_id: [u8; 16],
}

/// Takes the `CreateMetadata` stamp (`WorldFile.cs:594-608`) through the
/// shared `tr_core::wld::stamp_created_identity` (single source for the
/// CreationTime Local-kind clock, the `1413044240385` generator-version literal and the
/// v4-shaped `Guid.NewGuid` stand-in). A throwaway 1×1 `World` carries the
/// stamp; the real world is built later by the pipeline and stamped from the
/// captured values.
fn capture_created_identity(identity: &mut tr_core::UnifiedRandom) -> CreatedIdentity {
    let mut stamp = tr_core::world::World::new(String::new(), 1, 1);
    tr_core::wld::stamp_created_identity(&mut stamp, identity);
    CreatedIdentity {
        creation_time: stamp.creation_time,
        generator_version: stamp.generator_version,
        unique_id: stamp.unique_id,
    }
}

/// The live generation job — the App's `WorldGenerator.CurrentController`
/// + `CurrentGenerationProgress` pair (`WorldGenerator.cs:400-402`) and
/// the `CreateNewWorld` task handle. One job at a time (the C# statics are
/// single-slot too).
pub(crate) struct WorldGenJob {
    /// `GenerationProgress` behind the worker/frame lock — the C# fields
    /// are plain statics the two threads read/write without a lock (a
    /// benign race in the original); the port's Mutex keeps the snapshot
    /// coherent without changing the math.
    progress: Arc<Mutex<GenerationProgress>>,
    /// `Controller.QueuedAbort` (`WorldGenerator.cs:80`).
    queued_abort: Arc<AtomicBool>,
    /// The task's result slot — `None` while the worker runs.
    result: Arc<Mutex<Option<JobResult>>>,
    /// A09-0326 / `WorldGenerator.cs:463`: `CurrentGenerationProgress =
    /// null` at the end of `GenerateWorld`, before `worldGenCallback`'s
    /// `WorldFile.SaveNewWorld()` (`WorldGen.cs:6541-6544`). True while the
    /// worker is in the save tail; `UIWorldLoad.Draw` then skips the progress
    /// screen (`UIWorldLoad.cs:69-73`).
    saving: Arc<AtomicBool>,
    /// The `WorldGen` seed statics the loading screen's message overrides
    /// read (`UIWorldLoad.cs:93-116`) — resolved from the draft's seed at
    /// start (`WorldGen.Reset`, `WorldGen.cs:11135-11164`).
    pub flags: WorldLoadFlags,
    /// The classic `SeedFlags` the draft resolved (`opts.flags`) — the debug
    /// pass-list's real-flag skip count (a01-s16-3).
    pub seed_flags: tr_core::seeds::SeedFlags,
    /// `WorldGen.crimson` / `generatingRandomEvil`
    /// (`WorldGen.cs:11332-11343`) — the bar's colour pick
    /// (`UIGenProgressBar.cs:61-62`).
    pub crimson: bool,
    pub random_evil: bool,
    /// `Controller.CurrentPass.Name` (`UIWorldGenDebug.cs:241`) — the debug
    /// driver's running-step marker (W4-f23 closeout item 1).
    current_step: Arc<Mutex<String>>,
    /// `WorldGen.Manifest.GenPassResults.Count` (`UIWorldGenDebug.cs:243`).
    completed_steps: Arc<std::sync::atomic::AtomicUsize>,
    /// The draft's micro-seed flags — the debug driver's pass-list enable
    /// gate (`pass_disabled_by_special_seeds`, `WorldGen.cs:22691-22707`).
    pub micro_flags: tr_core::seeds::MicroSeedFlags,
    /// `GenPass.Enabled` toggles clicked on the F5 `UIWorldGenDebug` pass rows
    /// (`UIWorldGenDebug.cs:520-553` → `Pass.Enable()`/`Pass.Disable()`
    /// `:690-713`): `GenPassNameID` → enabled. Shared with the worker's hook
    /// (`WorkerHook::pass_enabled_override`), read by `apply_step` (A08-0020).
    pass_overrides: Arc<Mutex<std::collections::HashMap<String, bool>>>,
    /// The `WorldFile.CreateMetadata` identity captured when the job started
    /// (`WorldFile.cs:594-608`) — copied onto the world on the Completed arm
    /// (c0429).
    created: CreatedIdentity,
}

/// The worker-side hook: `RunPass`'s `Start`/`End` bookends
/// (`WorldGenerator.cs:500`/`:509`) plus the pass body's `progress.Message`
/// assignment, resolved through the step message table
/// (`worldgen::progress::step_message` — the `WorldGen.cs` per-pass sites).
struct WorkerHook {
    progress: Arc<Mutex<GenerationProgress>>,
    queued_abort: Arc<AtomicBool>,
    /// `Controller.CurrentPass.Name` (`UIWorldGenDebug.cs:241`) — the running
    /// step's display name, "" between steps. The debug driver reads it.
    current_step: Arc<Mutex<String>>,
    /// `WorldGen.Manifest.GenPassResults.Count` (`UIWorldGenDebug.cs:243`) —
    /// the completed-step count, bumped by `end_step`.
    completed_steps: Arc<std::sync::atomic::AtomicUsize>,
    /// The seed flags the `progress.Message` overrides read (`a01-s55-4`:
    /// `noTrapsWorldGen` → `Lang.gen[91]`, `dontStarve` → `MarblePiles`, …).
    flags: tr_core::seeds::SeedFlags,
    /// The micro-seed flags the same table reads (`EXTRA_LIQUID`,
    /// `NO_SURFACE`, `ROUND_LANDMASSES` — `WorldGeneration.WaterFeatures`).
    micro_flags: tr_core::seeds::MicroSeedFlags,
    /// The resolved `WorldGen.crimson` — the evil step's message pick
    /// (`WorldGen.cs:14001-14009`, `:14345-14351`, c3740).
    crimson: bool,
    /// Shared `GenPass.Enabled` overrides from the F5 overlay's row clicks
    /// (`WorldGenJob::pass_overrides`); `pass_enabled_override` reads it in
    /// `apply_step` (A08-0020).
    pass_overrides: Arc<Mutex<std::collections::HashMap<String, bool>>>,
}

impl GenProgressHook for WorkerHook {
    fn begin_generation(&mut self, total_weight: f64) {
        // `GenerateWorld`'s `TotalWeight` sum (`WorldGenerator.cs:426`).
        self.progress.lock().unwrap_or_else(|e| e.into_inner()).total_weight = total_weight;
    }
    fn begin_step(&mut self, name: &str, weight: f64) {
        let mut p = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        p.start(weight);
        if let Some(msg) = tr_core::worldgen::progress::step_message_with_crimson(
            name,
            self.flags,
            self.micro_flags,
            self.crimson,
        ) {
            // The pass body's `progress.Message = Lang.gen[i].Value` /
            // `Language.GetTextValue(key)` — the language manager is the
            // process-global mutex, safe from the worker thread.
            p.set_message(&msg.resolve(&crate::lang::text));
        }
        // `Controller.CurrentPass = pass` (`WorldGenerator.cs:500`'s RunPass
        // head) — the debug driver's running-row marker.
        *self.current_step.lock().unwrap_or_else(|e| e.into_inner()) = name.to_string();
    }
    fn end_step(&mut self) {
        self.progress.lock().unwrap_or_else(|e| e.into_inner()).end();
        // `Controller.CurrentPass = null` + the GenPassResult append
        // (`WorldGenerator.cs:509`'s RunPass tail) — the row completes.
        self.current_step.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.completed_steps.fetch_add(1, Ordering::Relaxed);
    }
    fn should_abort(&self) -> bool {
        self.queued_abort.load(Ordering::Relaxed)
    }
    fn pass_enabled_override(&self, vanilla: &str) -> Option<bool> {
        if vanilla.is_empty() {
            return None;
        }
        self.pass_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(vanilla)
            .copied()
    }
    fn set_progress(&mut self, fraction: f64) {
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set(fraction);
    }
    fn mid_step_progress(
        &mut self,
        message: tr_core::worldgen::progress::PassMessage,
        fraction: Option<f64>,
    ) {
        // `DungeonUtils.UpdateDungeonProgress` (`:1661`/`:1663`) and the
        // OceanCaves per-side `progress.Message = Lang.gen[90]` (`:15252`).
        let mut p = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        p.set_message(&message.resolve(&crate::lang::text));
        if let Some(fraction) = fraction {
            p.set(fraction);
        }
    }
}

/// Runs the worker body with the C# task's fault semantics: a panic anywhere
/// in the pipeline becomes [`JobResult::Failed`] instead of skipping the
/// result-slot write (the loading screen's `take_result()` poll would stay
/// `None` forever, c0428). Each pass's panic is caught inside tr-core's
/// `apply_step`, mirroring `RunPass`'s per-pass try/catch
/// (`WorldGenerator.cs:501-508`, c3742-c3745), so this outer guard only
/// covers panics outside pass application (e.g. the save). The `Failed` arm
/// surfaces the failure through `front_hint` and leaves the loading screen
/// (`session.rs:373-375`).
fn run_worker_guarded(body: impl FnOnce() -> JobResult) -> JobResult {
    // Inside `scope_panic_recovery` the global panic hook skips the crash log
    // and modal dialog: this panic is recovered into `JobResult::Failed`, like
    // C#'s per-pass `RunPass` catch (`WorldGenerator.cs:501-508`), never a
    // fatal `DisplayException` (`Program.cs:238-241`).
    match crate::scope_panic_recovery(|| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(body))
    }) {
        Ok(result) => result,
        Err(payload) => {
            let detail = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "worker panicked".to_string());
            JobResult::Failed(format!("world generation panicked: {detail}"))
        }
    }
}

impl WorldGenJob {
    /// `WorldGen.CreateNewWorld` (`WorldGen.cs:6553-6571`) minus the
    /// `UIWorldLoad` SetState (the caller enters the screen): resolve the
    /// draft's generation options, spawn the `worldGenCallback` task.
    /// Returns `None` when the worlds dir cannot resolve (the port's
    /// `Main.WorldPath` stand-in, `save.rs:155-164`).
    pub(crate) fn start(draft: &NewWorldDraft) -> Option<Self> {
        let dir = tr_core::save::default_world_dir()?;
        let name = draft.name.trim().to_string();
        let (width, height) = world_creation::size_dimensions(draft.size);
        // W4-d85: `FinishCreatingWorld`'s seed join (`UIWorldCreation.cs:
        // 981-995`) — the entered micro-seed texts prepend the base seed.
        // c3746/c3747: mirror `create_world_in` — the Halloween window and
        // the live `WorldGenerationOptions`/`SecretSeed` state (`WorldGen.Reset`,
        // `WorldGen.cs:11141-11150`), never a re-parse of the joined text.
        let (month, day) = tr_core::season::now_month_day();
        let halloween = tr_core::season::is_halloween_date(month, day);
        let seed_text = draft.finish_seed_text_on(&name, halloween);
        let seed = world_creation::seed_value(&name, &seed_text);
        let (flags, micro_flags) = draft.creation_seed_identity(halloween);
        let crimson = match draft.evil {
            1 => false,
            2 => true,
            _ => tr_core::worldgen::roll_crimson(seed, flags, micro_flags),
        };
        let opts = tr_core::worldgen::GenOptions {
            name: name.clone(),
            width,
            height,
            seed,
            crimson,
            // `_optionDifficulty` (`UIWorldCreation.cs:129`): Main.GameMode.
            game_mode: draft.difficulty as i32,
            flags,
            micro_flags,
        };
        // `WorldGen.Reset`'s derived statics (`WorldGen.cs:11115-11138`):
        // drunkWorldGenText = drunkWorldGen (`:11138`); the secret-seed
        // booleans ride the flag bits. `placingTraps` (`:18662`) starts false
        // and is tracked live from the running step (`"traps"`) in
        // `update_world_load` (c3750), not hard-coded for the whole run.
        let load_flags = WorldLoadFlags {
            drunk_world_gen: flags.contains(tr_core::seeds::SeedFlags::DRUNK),
            not_the_bees: flags.contains(tr_core::seeds::SeedFlags::NOT_THE_BEES),
            get_good_world_gen: flags.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            no_traps_world_gen: flags.contains(tr_core::seeds::SeedFlags::NO_TRAPS),
            placing_traps: false,
            zenith_world: flags.contains(tr_core::seeds::SeedFlags::ZENITH),
            tenth_anniversary_world_gen: flags
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
        };
        // `generatingRandomEvil` (`WorldGen.cs:11305-11316`): true only
        // for the Random evil choice (the draft's 0).
        let random_evil = draft.evil == 0;
        Some(Self::spawn(
            opts,
            tr_core::save::world_path_in_dir(&dir, &name),
            load_flags,
            crimson,
            random_evil,
            seed_text,
        ))
    }

    /// The task body — `Task.Factory.StartNew(() => worldGenCallback(...))`
    /// (`WorldGen.cs:6621-6624`). Split out so the tests can drive a small
    /// world through the same path.
    pub(crate) fn spawn(
        opts: tr_core::worldgen::GenOptions,
        path: PathBuf,
        flags: WorldLoadFlags,
        crimson: bool,
        random_evil: bool,
        seed_text: String,
    ) -> Self {
        Self::spawn_with_abort(opts, path, flags, crimson, random_evil, seed_text, false)
    }

    /// [`Self::spawn`] with the abort flag pre-set (the tests' deterministic
    /// abort arm — the flag lands before the worker's first head poll).
    fn spawn_with_abort(
        opts: tr_core::worldgen::GenOptions,
        path: PathBuf,
        flags: WorldLoadFlags,
        crimson: bool,
        random_evil: bool,
        seed_text: String,
        pre_abort: bool,
    ) -> Self {
        let progress = Arc::new(Mutex::new(GenerationProgress::new()));
        let queued_abort = Arc::new(AtomicBool::new(pre_abort));
        let result = Arc::new(Mutex::new(None));
        let saving = Arc::new(AtomicBool::new(false));
        let current_step = Arc::new(Mutex::new(String::new()));
        let completed_steps = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let pass_overrides = Arc::new(Mutex::new(std::collections::HashMap::new()));
        let micro_flags = opts.micro_flags;
        // `FinishCreatingWorld` calls `WorldFile.CreateMetadata` BEFORE
        // `WorldGen.CreateNewWorld` starts the worker (`UIWorldCreation.cs:985`,
        // `:1004`): the creation time, generator version and GUID are stamped
        // at the creation start, not at the generation's end (c0429). The
        // `WorldId` rides the pipeline's Reset draw (`WorldGen.cs:11364`).
        let mut identity = tr_core::wld::identity_rng();
        let created = capture_created_identity(&mut identity);
        // `WorldGen.CreateNewWorld` sets `isGeneratingOrLoadingWorld = true`
        // before the task starts (`WorldGen.cs:6558`; the synchronous
        // `GenerateWorld` head sets it at `:11100` and its `finally` clears it
        // at `:11121`). While it is up the crash report prepends the options
        // line (`Program.cs:253-262`, c0715): `WorldGenParam_Evil` is
        // -1 random / 0 corrupt / 1 crimson (`Main.cs:50922-50938`) and
        // `Main.expertMode` is `Difficulty >= Expert` (`Main.cs:2899-2926`):
        // Expert/Master or For the Worthy, never Journey alone.
        crate::set_world_gen_crash_context(Some(crate::WorldGenCrashContext {
            seed_text: seed_text.clone(),
            width: opts.width,
            height: opts.height,
            evil: if random_evil {
                -1
            } else if crimson {
                1
            } else {
                0
            },
            expert: matches!(opts.game_mode, 1 | 2)
                || opts.flags.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        }));
        let job = WorldGenJob {
            progress: progress.clone(),
            queued_abort: queued_abort.clone(),
            result: result.clone(),
            saving: saving.clone(),
            flags,
            seed_flags: opts.flags,
            crimson,
            random_evil,
            current_step: current_step.clone(),
            completed_steps: completed_steps.clone(),
            micro_flags,
            pass_overrides: pass_overrides.clone(),
            created,
        };
        let remix = opts.flags.contains(tr_core::seeds::SeedFlags::REMIX);
        let step_flags = opts.flags;
        let step_micro = opts.micro_flags;
        let seed = opts.seed;
        let created = job.created;
        std::thread::spawn(move || {
            // `worldGenCallback` (`WorldGen.cs:6537-6551`): GenerateWorld
            // (`:6540`), then SaveNewWorld on the completed arm only
            // (`:6541-6544`). The per-pass panic catch lives in tr-core's
            // `apply_step` (`RunPass`, `WorldGenerator.cs:501-508`); this outer
            // guard is the last-resort slot filler (c0428).
            let r = run_worker_guarded(move || {
                let mut hook = WorkerHook {
                    progress,
                    queued_abort,
                    current_step,
                    completed_steps,
                    flags: step_flags,
                    micro_flags: step_micro,
                    crimson,
                    pass_overrides,
                };
                let mut chest_stock = crate::chest_gen::chest_stock_hook(seed, remix);
                let mut chest_prefix_sweep = crate::chest_gen::chest_prefix_sweep_hook();
                let (mut world, outcome) = tr_core::worldgen::generate_with_progress_and_sweep(
                    &opts,
                    Some(&mut chest_stock),
                    Some(&mut chest_prefix_sweep),
                    Some(crate::registry::item_rare),
                    &mut hook,
                );
                // A09-0326 / `WorldGenerator.cs:463`: `GenerateWorld`'s tail
                // nulls `CurrentGenerationProgress` (`:461-464`), so the
                // loading screen stops drawing before `worldGenCallback` runs
                // `WorldFile.SaveNewWorld()` (`WorldGen.cs:6541-6544`). The
                // flag stays false through the pass loop; both the Completed
                // and Aborted arms reach the clear, like the C# `return !flag`.
                saving.store(true, Ordering::Relaxed);
                // `GenerateWorld`'s finally clears `isGeneratingOrLoadingWorld`
                // (`WorldGen.cs:11121`) before `worldGenCallback` runs
                // `SaveNewWorld` (`:6597`): the Completed-arm save below runs
                // WITHOUT the creating-world crash context (c3762).
                crate::set_world_gen_crash_context(None);
                match outcome {
                    GenOutcome::Completed => {
                        // The header records the draft's seed (`create_world_in`'s
                        // `world.seed = seed`, the `save.rs` header write).
                        world.seed = seed;
                        // D1-2: the same `FinishCreatingWorld` seed-text fill as
                        // `create_world_in` (an entered special-seed text stays
                        // verbatim; a blank seed falls back to the numeric form).
                        world.set_seed_text(if seed_text.is_empty() {
                            seed.to_string()
                        } else {
                            seed_text.clone()
                        });
                        // `WorldFile.CreateMetadata:600-608` (c0429): the
                        // identity captured when the job started is applied
                        // here; the WorldId already rides the pipeline's
                        // Reset draw (`WorldGen.cs:11364`, c3751/c3754).
                        world.creation_time = created.creation_time;
                        world.generator_version = created.generator_version;
                        world.unique_id = created.unique_id;
                        // `WorldFile.SaveNewWorld` → `SaveWorld(resetTime: true)`
                        // (`WorldFile.cs:851-855`): `ResetTempsToDayTime`
                        // (`:1006-1038`, applied before the write at `:915-918`)
                        // forces 8:15 am, moon phase 0, the 86400 cultist delay
                        // and the party/lantern/sandstorm/weather clears over the
                        // generator's noon clock (L6-4).
                        world.reset_temps_to_day_time();
                        // a11-save-01-8: `SaveWorldFlags` writes
                        // `DateTime.UtcNow.ToBinary()` on every save
                        // (`WorldFile.cs:1268`), so the fresh world stamps
                        // `LastPlayed` before the write.
                        world.last_played = tr_core::clock::utc_now_binary();
                        // `WorldGen.SavedOreTiers` (`WorldGen.cs:3283-3297`): the
                        // generation-time metal rolls (`:11266-11297`) ride the
                        // save's flags block (`WorldFile.cs:1315-1317` +
                        // `:1388-1391`); a default `WorldSide` drops them, so the
                        // new world would reload at the static defaults instead of
                        // its own roll (worldgen_job_281). Same layout as
                        // `saveglue.rs`'s `Some([...])` quartet.
                        let ore = world.ore_tiers;
                        // W4-g38 C5 / a01-s64-1: the gen-time starter town NPCs
                        // ride the save's native section (the SpawnStarterNPCs
                        // pass). The ledger the pass fills is `world.gen_npcs`
                        // (the single starter roster; vanilla netIDs;
                        // `starter_npcs.rs:168`), decoded here through
                        // `kind_from_net_id` exactly as the load materialisation
                        // does (`app/mod.rs:5934-5966`). A record stores the port's
                        // internal kind id (`NpcKind::to_u16`) and the top-left
                        // position; the ledger carries `NPC.NewNPC`'s bottom-centre
                        // anchor, so shift by the kind's size. Kinds the bestiary
                        // lacks skip (same as the load path).
                        let npcs: Vec<tr_core::save::NpcRecord> = world
                            .gen_npcs
                            .iter()
                            .filter_map(|rec| {
                                let (kind, _) = crate::npc::kind_from_net_id(rec.kind as i32)?;
                                let (w, h) = kind.size();
                                Some(tr_core::save::NpcRecord {
                                    kind: kind.to_u16(),
                                    // `getNewNPCName`: a fixed key (the anniversary
                                    // arms) resolves through the language table,
                                    // otherwise the rolled category pick.
                                    given_name: if rec.given_name_key.is_empty() {
                                        super::starter_npc_name(
                                            rec.kind,
                                            rec.name_roll,
                                            rec.name_variation,
                                        )
                                    } else {
                                        crate::lang::text(rec.given_name_key)
                                    },
                                    x: rec.x - w * 0.5,
                                    y: rec.y - h,
                                    // The ledger's `NPC.homeless` bit
                                    // (A08-0171): `SpawnStarterNPCs` and the
                                    // frozen-finish / error-world rewrites set
                                    // it true; only the default dungeon's Old
                                    // Man is housed (`DungeonUtils.cs:1677`).
                                    homeless: rec.homeless,
                                    home_x: rec.home_x,
                                    home_y: rec.home_y,
                                    // -1 is the "untouched" sentinel; the C#
                                    // `SaveNPCs` writes 0 for a default
                                    // `townNpcVariationIndex`.
                                    variation_index: rec.variation.max(0),
                                    // Starter records are never `homelessDespawn`.
                                    homeless_despawn: false,
                                    // A09-0156: a generated world has no
                                    // assigned uids yet (first tick assigns).
                                    uid: 0,
                                })
                            })
                            .collect();
                        let side = tr_core::save::WorldSide {
                            chests: world.chests.clone(),
                            // W4-g38 C5: the gen-time starter town NPCs ride the
                            // save's native section (the SpawnStarterNPCs pass).
                            npcs,
                            ore_tiers: Some([
                                ore.copper,
                                ore.iron,
                                ore.silver,
                                ore.gold,
                                ore.cobalt,
                                ore.mythril,
                                ore.adamantite,
                            ]),
                            ..Default::default()
                        };
                        match tr_core::save::save(&path, &world, &side) {
                            Ok(()) => JobResult::Saved(path),
                            Err(e) => JobResult::Failed(format!("{e:#}")),
                        }
                    }
                    // `:6540-6544` — the abort skips SaveNewWorld; the partial
                    // world drops with the task.
                    GenOutcome::Aborted => JobResult::Aborted,
                }
            });
            // Last-resort clear (the `GenerateWorld` finally normally fired
            // right after `generate_with_progress` returned above, before the
            // save): a panic caught by the guard still saw the context.
            crate::set_world_gen_crash_context(None);
            *result.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        });
        job
    }

    /// `WorldGenerator.CurrentGenerationProgress`'s three drawn fields
    /// (`UIWorldLoad.cs:83-85`) — the frame's snapshot latch.
    pub(crate) fn snapshot(&self) -> ProgressSnapshot {
        // `GenerationProgress.Message`'s `string.Format` runs under the UI
        // thread's active language culture (`LanguageManager.cs:95-98`).
        // Read the culture BEFORE locking `progress` (the worker holds the
        // progress lock while calling `lang::text`).
        let culture = crate::lang::active_culture();
        let p = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        ProgressSnapshot {
            total_progress: p.total_progress(),
            value: p.value(),
            message: p.message_for_culture(culture),
            current_step: self
                .current_step
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
            completed_steps: self.completed_steps.load(Ordering::Relaxed),
        }
    }

    /// `Controller.QueuedAbort = true` (`UIWorldLoad.cs:56`).
    pub(crate) fn queue_abort(&self) {
        self.queued_abort.store(true, Ordering::Relaxed);
    }

    /// `Controller.QueuedAbort`'s read (`UIWorldLoad.cs:54`, `:86`).
    pub(crate) fn queued_abort(&self) -> bool {
        self.queued_abort.load(Ordering::Relaxed)
    }

    /// A09-0326 / `WorldGenerator.cs:463`: `CurrentGenerationProgress = null`
    /// — the pass loop is over and the worker is in its `SaveNewWorld` tail
    /// (`WorldGen.cs:6541-6544`), so `UIWorldLoad.Draw` renders nothing
    /// (`UIWorldLoad.cs:69-73`).
    pub(crate) fn saving(&self) -> bool {
        self.saving.load(Ordering::Relaxed)
    }

    /// `GenPass.Enable()` / `GenPass.Disable()` (`UIWorldGenDebug.cs:690-713`)
    /// from the F5 overlay's pass-row clicks: store the `GenPass.Enabled`
    /// override the worker's `apply_step` reads on its next step
    /// (`WorkerHook::pass_enabled_override`, A08-0020).
    pub(crate) fn set_pass_enabled(&self, name: &str, enabled: bool) {
        if name.is_empty() {
            return;
        }
        self.pass_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(name.to_string(), enabled);
    }

    /// The click-set `GenPass.Enabled` overrides (`name → enabled`) for the
    /// overlay's `PassRow.enabled` feed.
    pub(crate) fn pass_overrides(&self) -> Vec<(String, bool)> {
        self.pass_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect()
    }

    /// The task's result, taken once — `None` while the worker runs.
    pub(crate) fn take_result(&self) -> Option<JobResult> {
        self.result.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worker runs the real pipeline through the hook and saves: the
    /// completed arm produces a loadable `.trwld` and the progress reaches
    /// 1.0 (`WorldGenerator.cs:424`'s weight sum + the Start/End bookends).
    #[test]
    fn s1_e_17_the_worker_generates_and_saves_a_world() {
        // The language lock: the worker reads `lang::text` (the step
        // messages); pin the culture against the tooltip tests.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let dir = std::env::temp_dir().join(format!("tr-s1-e-17-job-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let opts = tr_core::worldgen::GenOptions {
            name: "job".into(),
            width: 512,
            height: 512,
            seed: 3,
            ..Default::default()
        };
        let path = dir.join("job.trwld");
        let micro_flags = opts.micro_flags;
        let seed_text = opts.seed.to_string();
        // c0429: the creation identity is stamped when the job starts —
        // before the worker runs (`WorldFile.CreateMetadata`,
        // `UIWorldCreation.cs:985`) — not on the Completed arm.
        let before = tr_core::clock::utc_now_binary();
        let job = WorldGenJob::spawn(
            opts,
            path.clone(),
            WorldLoadFlags::default(),
            false,
            false,
            seed_text,
        );
        // Poll until the task lands (the 512² world generates in <1 s). The
        // deadline is a safety net only: a worker panic lands as
        // `JobResult::Failed` via `run_worker_guarded` (c0428), so the poll
        // always completes. The other s1-e-17 loop tests use the same guard.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let result = loop {
            if let Some(r) = job.take_result() {
                break r;
            }
            assert!(std::time::Instant::now() < deadline, "the worker must finish");
            std::thread::yield_now();
        };
        assert!(matches!(result, JobResult::Saved(p) if p == path));
        let snap = job.snapshot();
        assert_eq!(snap.total_progress, 1.0);
        // The message is the last pass's label (the world tail's
        // `Lang.gen[87]`, WorldGen.cs:22489) — resolved or the raw key.
        assert!(!snap.message.is_empty());
        // W4-f23 closeout item 1: the debug driver's per-step feed — every
        // REGISTERED step completed, none running after the task lands.
        // `GenPassResults` gets one row per applied pass (`WorldGenerator.cs:
        // 507`); a gate-closed pass is never `AddGenerationPass`ed and appends
        // nothing (`:488-495`). A classic world never registers the Dual
        // Dungeons Dither Snake (`WorldGen.cs:14753-14755`), so the pass-list
        // row for it is a row the loop never runs — count the registered rows.
        // A classic world never registers the Skyblock slot either (it is
        // `AddGenerationPass`ed only under `if (skyblockWorldGen)`,
        // `WorldGen.cs:11539-11550`).
        let registered = tr_core::worldgen::pipeline::executed_steps(micro_flags)
            .iter()
            .filter(|s| {
                s.enabled
                    && s.vanilla != "Dual Dungeons Dither Snake"
                    && s.vanilla != "Skyblock"
            })
            .count();
        assert_eq!(
            snap.completed_steps, registered,
            "every registered step appended a GenPassResult"
        );
        assert!(snap.current_step.is_empty(), "no pass runs after completion");
        // The saved world loads.
        let (world, _) = tr_core::save::load(&path).unwrap();
        assert_eq!(world.width, 512);
        // W4-c43 + c0429: `CreateMetadata`'s identity (`WorldFile.cs:600-608`)
        // is stamped when the job starts — before the worker runs — and the
        // Completed arm only applies the captured values (the WorldId rides
        // the pipeline's Reset draw, `WorldGen.cs:11364`).
        assert_eq!(world.generator_version, tr_core::wld::WORLD_GENERATOR_VERSION);
        assert_ne!(world.unique_id, [0u8; 16], "the GUID is stamped");
        assert!(world.world_id >= 0, "the WorldId roll is in [0, int.MaxValue)");
        assert!(
            tr_core::clock::from_binary_ticks(world.creation_time)
                > tr_core::clock::TICKS_AT_UNIX_EPOCH
        );
        assert_ne!(
            world.creation_time & (0x8000_0000_0000_0000u64 as i64),
            0,
            "DateTime.Now.ToBinary() carries the Local kind bit"
        );
        assert_eq!(
            world.creation_time, job.created.creation_time,
            "the saved CreationTime is the pre-spawn stamp, not the worker tail"
        );
        // Both stamps are compared as their stored UTC ticks (the kind bits
        // masked off): the created stamp is Local-kind and `from_binary_ticks`
        // adds the host offset, while `before` is Utc-kind.
        let utc_ticks = |binary: i64| binary & !(0xC000_0000_0000_0000u64 as i64);
        assert!(
            utc_ticks(job.created.creation_time) >= utc_ticks(before),
            "the stamp was taken after the pre-spawn clock read"
        );
        assert_eq!(world.unique_id, job.created.unique_id);
        assert_eq!(world.generator_version, job.created.generator_version);
        // a4 L6-4 — `WorldFile.SaveNewWorld` → `SaveWorld(resetTime: true)`
        // (`WorldFile.cs:851-855`, `ResetTempsToDayTime` `:1006-1038`): the
        // saved new world is 8:15 am, not the generator's noon (`pipeline.rs`
        // leaves `time = 27000.0`), with the event clock cleared.
        assert_eq!(world.time, 13500.0, "the new-world clock is 8:15 am");
        assert!(world.day_time);
        assert_eq!(world.moon_phase, 0);
        assert!(!world.blood_moon && !world.eclipse);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The abort arm: `QueuedAbort` set before the worker's first head poll
    /// breaks the loop immediately — no save, `JobResult::Aborted`
    /// (`WorldGen.cs:6595-6598` skips SaveNewWorld).
    #[test]
    fn s1_e_17_the_abort_arm_skips_the_save() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let dir = std::env::temp_dir().join(format!("tr-s1-e-17-abort-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let opts = tr_core::worldgen::GenOptions {
            name: "abort".into(),
            width: 512,
            height: 512,
            seed: 3,
            ..Default::default()
        };
        let path = dir.join("abort.trwld");
        let seed_text = opts.seed.to_string();
        let job = WorldGenJob::spawn_with_abort(
            opts,
            path.clone(),
            WorldLoadFlags::default(),
            false,
            false,
            seed_text,
            true,
        );
        assert!(job.queued_abort());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let result = loop {
            if let Some(r) = job.take_result() {
                break r;
            }
            assert!(std::time::Instant::now() < deadline, "the worker must finish");
            std::thread::yield_now();
        };
        assert!(matches!(result, JobResult::Aborted));
        assert!(!path.exists(), "the abort saves nothing");
        // The progress never left zero — no pass ran.
        assert_eq!(job.snapshot().total_progress, 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// c0428 — a panic in the detached worker must land as
    /// `JobResult::Failed` instead of leaving the result slot `None` (the
    /// loading screen's `take_result` poll would hang forever). The C#
    /// `RunPass` catches a pass exception (`WorldGenerator.cs:501-508`).
    #[test]
    fn c0428_a_worker_panic_becomes_a_failed_result() {
        let result = run_worker_guarded(|| panic!("boom"));
        match result {
            JobResult::Failed(msg) => assert!(
                msg.contains("boom"),
                "the panic payload rides the failure message: {msg}"
            ),
            other => panic!("expected Failed, got {other:?}"),
        }
        // A String payload keeps its text too.
        let result = run_worker_guarded(|| std::panic::panic_any(String::from("kaboom")));
        assert!(
            matches!(result, JobResult::Failed(ref m) if m.contains("kaboom")),
            "the String payload rides the failure message"
        );
        // A normal result passes through unchanged.
        assert!(matches!(
            run_worker_guarded(|| JobResult::Aborted),
            JobResult::Aborted
        ));
    }

    /// A09-0326 / `WorldGenerator.cs:463`, `WorldGen.cs:6541-6544`,
    /// `UIWorldLoad.cs:69-73`: once the pass loop is over the worker nulls
    /// `CurrentGenerationProgress` (the port's `saving` flag) before
    /// `SaveNewWorld`; the loading screen must stop drawing the 100% bar and
    /// message while the save runs (a `None` latch, not the last pass's
    /// snapshot), and a real worker reaching its result has the flag up.
    #[test]
    fn a09_0326_saving_phase_hides_the_loading_screen() {
        use crate::app::flow::front_flow_tests::flow_app;
        use crate::app::flow::FrontScreen;
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // A live job before its worker has finished the passes (no thread:
        // the test walks update_world_load by hand).
        let job = WorldGenJob {
            progress: Arc::new(Mutex::new(GenerationProgress::new())),
            queued_abort: Arc::new(AtomicBool::new(false)),
            result: Arc::new(Mutex::new(None)),
            saving: Arc::new(AtomicBool::new(false)),
            flags: WorldLoadFlags::default(),
            seed_flags: tr_core::seeds::SeedFlags::default(),
            crimson: false,
            random_evil: false,
            current_step: Arc::new(Mutex::new(String::new())),
            completed_steps: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            micro_flags: tr_core::seeds::MicroSeedFlags::default(),
            pass_overrides: Arc::new(Mutex::new(std::collections::HashMap::new())),
            created: CreatedIdentity {
                creation_time: 0,
                generator_version: 0,
                unique_id: [0u8; 16],
            },
        };
        let mut app = flow_app(None, vec![], vec![]);
        app.enter_front(FrontScreen::WorldLoad(Box::new(
            crate::ui::world_load::WorldLoadState::new(),
        )));
        app.world_gen_job = Some(job);
        // Generating: the snapshot latches and the screen draws.
        assert!(!app.world_gen_job.as_ref().unwrap().saving());
        app.update_world_load();
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the loading screen is live");
        };
        assert!(state.draws(), "progress is latched while the passes run");
        // Save tail: `CurrentGenerationProgress = null` -> `_progress == null`.
        app.world_gen_job
            .as_ref()
            .unwrap()
            .saving
            .store(true, Ordering::Relaxed);
        assert!(app.world_gen_job.as_ref().unwrap().saving());
        app.update_world_load();
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the loading screen stays until the result lands");
        };
        assert!(
            !state.draws(),
            "UIWorldLoad.Draw skips the bar and header while saving (`:70-73`)"
        );
        // A real worker reaching its result has the flag up: the store sits
        // ahead of the result slot write on both arms.
        let dir = std::env::temp_dir().join(format!("tr-a09-0326-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let opts = tr_core::worldgen::GenOptions {
            name: "saving".into(),
            width: 512,
            height: 512,
            seed: 3,
            ..Default::default()
        };
        let path = dir.join("saving.trwld");
        let seed_text = opts.seed.to_string();
        let real = WorldGenJob::spawn_with_abort(
            opts,
            path,
            WorldLoadFlags::default(),
            false,
            false,
            seed_text,
            true,
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while real.take_result().is_none() {
            assert!(std::time::Instant::now() < deadline, "the worker must finish");
            std::thread::yield_now();
        }
        assert!(
            real.saving(),
            "the worker cleared the progress after GenerateWorld (`WorldGenerator.cs:463`)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
