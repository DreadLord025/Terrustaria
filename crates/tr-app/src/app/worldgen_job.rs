//! The world-generation worker — `WorldGen.CreateNewWorld`'s
//! `Task.Factory.StartNew(worldGenCallback)` (`WorldGen.cs:6607-6625`) and
//! the `worldGenCallback` body (`:6591-6605`): the generation runs off the
//! frame thread while `UIWorldLoad` draws the progress, then the callback
//! saves (`WorldFile.SaveNewWorld`, `:6597` — only on the completed arm)
//! and the menu hops to 6 (`:6599-6602`), which the next `UpdateMenu`
//! turns into the world select (`Main.cs:49468-49472`).
//!
//! The progress/controller pair is the C#'s `WorldGenerator.
//! CurrentGenerationProgress` / `CurrentController` statics
//! (`WorldGenerator.cs:398-400`): the port parks them on the one live job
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
/// (`WorldGen.cs:6594-6604`): the saved path on the completed arm, the
/// abort flag (`GenerateWorld` returned false, `:6594-6598` — no save), or
/// the save error (the port's own arm; the vanilla `SaveNewWorld` failure
/// throws into the task).
#[derive(Clone, Debug)]
pub(crate) enum JobResult {
    /// `WorldFile.SaveNewWorld` succeeded (`:6597`).
    Saved(PathBuf),
    /// `QueuedAbort` broke the pass loop (`WorldGenerator.cs:433-437`);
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
    /// `UIWorldGenDebug.cs:245`) — "" between steps / before the first.
    /// The `UIWorldGenDebug` driver's `PassState.running` reads it
    /// (W4-f23 closeout item 1).
    pub current_step: String,
    /// The completed-step count (`WorldGen.Manifest.GenPassResults.Count`,
    /// `UIWorldGenDebug.cs:247`) — `PassState.completed` is `count > index`.
    pub completed_steps: usize,
}

/// `WorldFile.CreateMetadata`'s identity stamp (`WorldFile.cs:600-608`):
/// `CreationTime = DateTime.Now`, `WorldGeneratorVersion`, `UniqueId =
/// Guid.NewGuid()`. `FinishCreatingWorld` runs `CreateMetadata` BEFORE
/// `WorldGen.CreateNewWorld` launches the worker (`UIWorldCreation.cs:985`,
/// `:1004`), so the creation clock is the moment the player started creating
/// the world — not the end of generation (c0429). `WorldId` is rolled
/// separately out of `genRand` (`WorldGen.cs:11337`).
#[derive(Clone, Copy, Debug)]
struct CreatedIdentity {
    creation_time: i64,
    generator_version: u64,
    unique_id: [u8; 16],
}

/// Takes the `CreateMetadata` stamp (`WorldFile.cs:600-608`) through the
/// shared `tr_core::wld::stamp_created_identity` (single source for the Utc
/// creation clock, the `1413044240385` generator-version literal and the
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
/// + `CurrentGenerationProgress` pair (`WorldGenerator.cs:398-400`) and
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
    /// The `WorldGen` seed statics the loading screen's message overrides
    /// read (`UIWorldLoad.cs:93-116`) — resolved from the draft's seed at
    /// start (`WorldGen.Reset`, `WorldGen.cs:11115-11138`).
    pub flags: WorldLoadFlags,
    /// The classic `SeedFlags` the draft resolved (`opts.flags`) — the debug
    /// pass-list's real-flag skip count (a01-s16-3).
    pub seed_flags: tr_core::seeds::SeedFlags,
    /// `WorldGen.crimson` / `generatingRandomEvil`
    /// (`WorldGen.cs:11305-11316`) — the bar's colour pick
    /// (`UIGenProgressBar.cs:61-62`).
    pub crimson: bool,
    pub random_evil: bool,
    /// `Controller.CurrentPass.Name` (`UIWorldGenDebug.cs:245`) — the debug
    /// driver's running-step marker (W4-f23 closeout item 1).
    current_step: Arc<Mutex<String>>,
    /// `WorldGen.Manifest.GenPassResults.Count` (`UIWorldGenDebug.cs:247`).
    completed_steps: Arc<std::sync::atomic::AtomicUsize>,
    /// The draft's micro-seed flags — the debug driver's pass-list enable
    /// gate (`pass_disabled_by_special_seeds`, `WorldGen.cs:22493-22509`).
    pub micro_flags: tr_core::seeds::MicroSeedFlags,
    /// The `WorldFile.CreateMetadata` identity captured when the job started
    /// (`WorldFile.cs:600-608`) — copied onto the world on the Completed arm
    /// (c0429).
    created: CreatedIdentity,
}

/// The worker-side hook: `RunPass`'s `Start`/`End` bookends
/// (`WorldGenerator.cs:498`/`:507`) plus the pass body's `progress.Message`
/// assignment, resolved through the step message table
/// (`worldgen::progress::step_message` — the `WorldGen.cs` per-pass sites).
struct WorkerHook {
    progress: Arc<Mutex<GenerationProgress>>,
    queued_abort: Arc<AtomicBool>,
    /// `Controller.CurrentPass.Name` (`UIWorldGenDebug.cs:245`) — the running
    /// step's display name, "" between steps. The debug driver reads it.
    current_step: Arc<Mutex<String>>,
    /// `WorldGen.Manifest.GenPassResults.Count` (`UIWorldGenDebug.cs:247`) —
    /// the completed-step count, bumped by `end_step`.
    completed_steps: Arc<std::sync::atomic::AtomicUsize>,
    /// The seed flags the `progress.Message` overrides read (`a01-s55-4`:
    /// `noTrapsWorldGen` → `Lang.gen[91]`, `dontStarve` → `MarblePiles`, …).
    flags: tr_core::seeds::SeedFlags,
    /// The micro-seed flags the same table reads (`EXTRA_LIQUID`,
    /// `NO_SURFACE`, `ROUND_LANDMASSES` — `WorldGeneration.WaterFeatures`).
    micro_flags: tr_core::seeds::MicroSeedFlags,
}

impl GenProgressHook for WorkerHook {
    fn begin_generation(&mut self, total_weight: f64) {
        // `GenerateWorld`'s `TotalWeight` sum (`WorldGenerator.cs:424`).
        self.progress.lock().unwrap_or_else(|e| e.into_inner()).total_weight = total_weight;
    }
    fn begin_step(&mut self, name: &str, weight: f64) {
        let mut p = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        p.start(weight);
        if let Some(msg) = tr_core::worldgen::progress::step_message_with_flags(
            name,
            self.flags,
            self.micro_flags,
        ) {
            // The pass body's `progress.Message = Lang.gen[i].Value` /
            // `Language.GetTextValue(key)` — the language manager is the
            // process-global mutex, safe from the worker thread.
            p.set_message(&msg.resolve(&crate::lang::text));
        }
        // `Controller.CurrentPass = pass` (`WorldGenerator.cs:498`'s RunPass
        // head) — the debug driver's running-row marker.
        *self.current_step.lock().unwrap_or_else(|e| e.into_inner()) = name.to_string();
    }
    fn end_step(&mut self) {
        self.progress.lock().unwrap_or_else(|e| e.into_inner()).end();
        // `Controller.CurrentPass = null` + the GenPassResult append
        // (`WorldGenerator.cs:507`'s RunPass tail) — the row completes.
        self.current_step.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.completed_steps.fetch_add(1, Ordering::Relaxed);
    }
    fn should_abort(&self) -> bool {
        self.queued_abort.load(Ordering::Relaxed)
    }
}

/// Runs the worker body with the C# task's fault semantics: a panic anywhere
/// in the pipeline becomes [`JobResult::Failed`] instead of skipping the
/// result-slot write (the loading screen's `take_result()` poll would stay
/// `None` forever, c0428). The C# `RunPass` catches each pass's exception and
/// keeps going (`WorldGenerator.cs:501-508`); the pass loop lives in tr-core,
/// so this is the in-file worker-level catch. The `Failed` arm surfaces the
/// failure through `front_hint` and leaves the loading screen
/// (`session.rs:373-375`).
fn run_worker_guarded(body: impl FnOnce() -> JobResult) -> JobResult {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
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
    /// `WorldGen.CreateNewWorld` (`WorldGen.cs:6607-6625`) minus the
    /// `UIWorldLoad` SetState (the caller enters the screen): resolve the
    /// draft's generation options, spawn the `worldGenCallback` task.
    /// Returns `None` when the worlds dir cannot resolve (the port's
    /// `Main.WorldPath` stand-in, `save.rs:155-164`).
    pub(crate) fn start(draft: &NewWorldDraft) -> Option<Self> {
        let dir = tr_core::save::default_world_dir()?;
        let name = draft.name.trim().to_string();
        let (width, height) = world_creation::size_dimensions(draft.size);
        // W4-d85: `FinishCreatingWorld`'s seed join (`UIWorldCreation.cs:
        // 991-995`) — the entered micro-seed texts prepend the base seed.
        // K5-11/K5-12: the same trim/random-base resolution as the
        // synchronous `create_world_in` (`finish_seed_text`).
        let seed_text = draft.finish_seed_text(&name);
        let seed = world_creation::seed_value(&name, &seed_text);
        let (text_flags, micro_flags) = world_creation::seed_identity(&seed_text);
        // The Advanced tab's toggled options carry the classic flags the
        // seed text does not name (`WorldGenerationOptions`' live Enabled
        // states, `WorldGen.Reset()`'s read); a special seed TEXT takes
        // `SetSeedToRandomWithCurrentEvents` instead (`:983-985`) — the
        // shared `finish_seed_text` chooses the deterministic random base
        // (K5-12) and the option flags still apply.
        let flags = text_flags | draft.option_flags();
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
        // booleans ride the flag bits. `placingTraps` is a pass-runtime
        // static (`:18662`) the port's compact pipeline never sets — it
        // stays false (documented, ANALYSIS "The loading screen").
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
        let current_step = Arc::new(Mutex::new(String::new()));
        let completed_steps = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let micro_flags = opts.micro_flags;
        // `FinishCreatingWorld` calls `WorldFile.CreateMetadata` BEFORE
        // `WorldGen.CreateNewWorld` starts the worker (`UIWorldCreation.cs:985`,
        // `:1004`): the creation time, generator version and GUID are stamped
        // at the creation start, not at the generation's end (c0429). The
        // `WorldId` roll stays in the Completed arm (`WorldGen.cs:11337`).
        let mut identity = tr_core::wld::identity_rng();
        let created = capture_created_identity(&mut identity);
        // `WorldGen.CreateNewWorld` sets `isGeneratingOrLoadingWorld = true`
        // before the task starts (`WorldGen.cs:6558`; the synchronous
        // `GenerateWorld` head sets it at `:11100` and its `finally` clears it
        // at `:11121`). While it is up the crash report prepends the options
        // line (`Program.cs:253-262`, c0715): `WorldGenParam_Evil` is
        // -1 random / 0 corrupt / 1 crimson (`Main.cs:50922-50938`) and
        // `Main.expertMode` is GameMode >= 1.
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
            expert: opts.game_mode >= 1,
        }));
        let job = WorldGenJob {
            progress: progress.clone(),
            queued_abort: queued_abort.clone(),
            result: result.clone(),
            flags,
            seed_flags: opts.flags,
            crimson,
            random_evil,
            current_step: current_step.clone(),
            completed_steps: completed_steps.clone(),
            micro_flags,
            created,
        };
        let remix = opts.flags.contains(tr_core::seeds::SeedFlags::REMIX);
        let step_flags = opts.flags;
        let step_micro = opts.micro_flags;
        let seed = opts.seed;
        let created = job.created;
        std::thread::spawn(move || {
            // `worldGenCallback` (`WorldGen.cs:6591-6605`): GenerateWorld,
            // then SaveNewWorld on the completed arm only (`:6595-6598`).
            // The guard turns any panic below into `JobResult::Failed` so the
            // result slot is always filled (c0428; the C# `RunPass` catches a
            // pass exception, `WorldGenerator.cs:501-508`).
            let r = run_worker_guarded(move || {
                let mut hook = WorkerHook {
                    progress,
                    queued_abort,
                    current_step,
                    completed_steps,
                    flags: step_flags,
                    micro_flags: step_micro,
                };
                let mut chest_stock = crate::chest_gen::chest_stock_hook(seed, remix);
                let (mut world, outcome) = tr_core::worldgen::generate_with_progress(
                    &opts,
                    Some(&mut chest_stock),
                    &mut hook,
                );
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
                        // here; the WorldId roll (`WorldGen.cs:11337`) is the
                        // only draw left in the Completed arm.
                        world.creation_time = created.creation_time;
                        world.generator_version = created.generator_version;
                        world.unique_id = created.unique_id;
                        world.world_id = identity.next_max(i32::MAX);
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
                        // pass). `World.starter_npcs` is a dead seam — the ledger
                        // the pass actually fills is `world.gen_npcs` (vanilla
                        // netIDs; `starter_npcs.rs:168`), decoded here through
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
                                        super::starter_npc_name(rec.kind, rec.name_roll)
                                    } else {
                                        crate::lang::text(rec.given_name_key)
                                    },
                                    x: rec.x - w * 0.5,
                                    y: rec.y - h,
                                    // Every starter spawn is homeless
                                    // (`NPC.homeless = true` on each worldgen
                                    // write; `home_x`/`home_y` are the independent
                                    // fallback, not a housed anchor).
                                    homeless: true,
                                    home_x: rec.home_x,
                                    home_y: rec.home_y,
                                    // -1 is the "untouched" sentinel; the C#
                                    // `SaveNPCs` writes 0 for a default
                                    // `townNpcVariationIndex`.
                                    variation_index: rec.variation.max(0),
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
                    // `:6595-6598` — the abort skips SaveNewWorld; the partial
                    // world drops with the task.
                    GenOutcome::Aborted => JobResult::Aborted,
                }
            });
            // `GenerateWorld`'s finally clears `isGeneratingOrLoadingWorld`
            // (`WorldGen.cs:11121`): the crash report stops carrying the
            // creating-world context once the worker has returned (a caught
            // panic's hook ran before this, so it still saw the context).
            crate::set_world_gen_crash_context(None);
            *result.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        });
        job
    }

    /// `WorldGenerator.CurrentGenerationProgress`'s three drawn fields
    /// (`UIWorldLoad.cs:83-85`) — the frame's snapshot latch.
    pub(crate) fn snapshot(&self) -> ProgressSnapshot {
        let p = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        ProgressSnapshot {
            total_progress: p.total_progress(),
            value: p.value(),
            message: p.message(),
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
        let registered = tr_core::worldgen::pipeline::executed_steps(micro_flags)
            .iter()
            .filter(|s| s.enabled && s.vanilla != "Dual Dungeons Dither Snake")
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
        // Completed arm only applies the captured values + rolls the WorldId
        // stand-in.
        assert_eq!(world.generator_version, tr_core::wld::WORLD_GENERATOR_VERSION);
        assert_ne!(world.unique_id, [0u8; 16], "the GUID is stamped");
        assert!(world.world_id >= 0, "the WorldId roll is in [0, int.MaxValue)");
        assert!(world.creation_time > tr_core::clock::TICKS_AT_UNIX_EPOCH);
        assert_eq!(
            world.creation_time, job.created.creation_time,
            "the saved CreationTime is the pre-spawn stamp, not the worker tail"
        );
        assert!(
            job.created.creation_time >= before,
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
}
