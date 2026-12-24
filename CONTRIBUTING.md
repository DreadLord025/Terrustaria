# Contributing to Terrustaria

Start with **one observable change**. Find its caller, reproduce the current
result, then change the smallest part that owns the decision. Keep a behavior
fix, a refactor and a performance experiment in separate reviews.

[First checks](#first-checks-without-game-files) · [Run the app](#local-inputs-and-first-run) ·
[Verify](#verify-the-branch) · [PR checklist](#open-a-pull-request) ·
[Developer guide](docs/README.md) · [Agent workflow](docs/engineering/AGENT_WORKFLOW.md)

## Start a task

Use Git, PowerShell 7 and stable Rust via rustup. The [workspace](Cargo.toml)
declares Rust 1.89 and edition 2024. On Windows use the MSVC toolchain with
the C++ build tools and Windows SDK. Run these commands one at a time.

```powershell
git clone https://github.com/DreadLord025/Terrustaria.git
Set-Location Terrustaria
git fetch origin --prune
git status --short
git branch -a
git worktree list
```

Already cloned? Skip the first two lines. Here `origin` is the project;
if it is your fork, use the project's remote (often `upstream`) for fetches
and the base branch below. Leave the primary checkout clean and on `main`.

Pick an unclaimed [catalog row](docs/ROADMAP.md#task-catalog) or an agreed
request. Read its dependencies, evidence and **verify** column. Replace the
example slug and choose an unused directory:

```powershell
$task = 'docs-example'
git worktree add --no-track -b $task ..\Terrustaria-task origin/main
Set-Location ..\Terrustaria-task
```

Collaborators claim a row by publishing the task branch to the shared remote
as agreed in [AGENTS.md](AGENTS.md). A fork branch is not visible there;
coordinate the claim with maintainers. Run the rest from the task worktree.

For code navigation, use the [Graphify CLI](AGENTS.md#knowledge-graph-graphify--use-it-before-grepping):
run `graphify update .`, then a focused query such as
`graphify query 'torch support' --context calls`. This covers Rust only
until the two local reference graphs are merged. Check the source at each call site.

## First checks without game files

```powershell
cargo test --locked -p tr-content --lib
git ls-tree --name-only HEAD -- anchors.txt
Test-Path -LiteralPath .\anchors.txt -PathType Leaf
cargo check --locked -p tr-core --lib --message-format=short
```

The first command runs decoder unit tests; ignored retail tests do not count
as asset coverage. The next two should print `anchors.txt` and `True`.

**If `anchors.txt` is missing:** at `47feaed` the file is absent from the
commit itself. The [core build script](crates/tr-core/build.rs) stops before
the app can build. If Git lists the file but the disk check fails, inspect
`git status --short -- anchors.txt` for a local change. If Git lists nothing,
report `git rev-parse HEAD` and request the maintained list from the project.
Docs and the decoder tests can proceed independently. Do not invent rows or
set `TR_SKIP_ANCHORS` to pass verification: even `0` bypasses the build check,
and the [integration test](crates/tr-app/tests/main_anchors.rs) reads the file separately.

## Local inputs and first run

Use your own retail copy. Agree on the reference build before comparing
results. The [roadmap](docs/ROADMAP.md) starts from a 1.4.5.8 audit;
[S2-7](docs/ROADMAP.md#s2-7--crate-adoption-plan-2026-11-27) calls for a
1.4.6.1 comparison. Record the version of the sources and assets you used.

| Worktree path | What belongs there | Used for |
| --- | --- | --- |
| `assets/Content/` | Retail `Content` directory, with `Images` directly inside | App resources and asset tests |
| `decompiled/` | Matching source tree with `Terraria/Main.cs`, `Terraria.Localization.Content.en-US.json`, other language resources and `Terraria.Libraries.JSON.NET.Newtonsoft.Json.dll` | Source tracing, localization and fixture generation |
| `decompiled-libs/` | Matching library sources including `ReLogic/` | Library behavior and cross-language navigation |
| `assets/test/` | Generated files local to this worktree | Compile-time inputs for test targets |

On Windows, replace the three example targets with existing directories.
Create only missing links. Inspect existing links rather than replacing them.
Keep `assets` itself local so fixture generation cannot write into a game install.

```powershell
if (!(Test-Path .\assets)) { New-Item -ItemType Directory -Path .\assets }
New-Item -ItemType Junction -Path .\assets\Content -Target 'D:\Retail\Content'
New-Item -ItemType Junction -Path .\decompiled -Target 'D:\Reference\src'
New-Item -ItemType Junction -Path .\decompiled-libs -Target 'D:\Reference\libs-src'
```

Once the core check passes, build the default binary or build and run with
the F3 workbench enabled:

```powershell
cargo build --locked -p tr-app --bin terraria-rust
cargo run --locked -p tr-app --bin terraria-rust --features debug
```

For a normal menu launch, start without `TR_WORLD`, `TR_SEED`, `TR_REGEN`,
`TR_SHOT` or `TR_BENCH`. Use a disposable character and world, never your
only save. Omit `--features debug` for the default build. If assets are
missing, check [the search paths](crates/tr-app/src/app/mod.rs):
`TR_CONTENT` is for [explicit retail decoder tests](crates/tr-content/src/lib.rs),
not app startup. For missing translations, check `decompiled/` and `TR_LOCALE`.

## Make one change

1. **Check dependencies.** Follow the
   [roadmap order](docs/ROADMAP.md#recommended-order-of-attack). Establish tick
   and random draw order before judging dependent mechanics. Verify each
   through its caller. For Stage 2, complete the [version comparison](docs/ROADMAP.md#s2-7--crate-adoption-plan-2026-11-27),
   measure again, then follow the [engine and network design gates](docs/ROADMAP.md#s2-6--process-gates).
2. **Record the baseline.** Trace the [reference symbol](docs/PORT_MAP.md)
   and its callers into the [Rust frame](docs/ARCHITECTURE.md#frame-flow).
   Write down the starting state, action, expected result and first affected
   reader. Reproduce a failure before fixing it; for a refactor, freeze the
   existing result before moving code.
3. **Implement under the current [golden rule](AGENTS.md#the-golden-rule-port-the-c-first).**
   For missing behavior, match the C# structure, math and order first, cite
   the source lines and verify the result before refactoring.
4. **Test the rule and its caller.** For example, after [preparing fixtures](#verify-the-branch),
   `cargo test --locked -p tr-core --lib unsupported_torch_is_removed` checks
   [one unsupported tile](crates/tr-core/src/torch.rs). Confirm the named
   test ran. It does not prove that mining a support delivers one item or
   updates light. Mine the block under a torch with no wall or side support.
   Repeat with a second valid support. Check the tile, item and light in
   both cases, then reload. Report each result separately.

### Rust decisions

Use the [current crate map](docs/ARCHITECTURE.md#project-tree) and
[code standards](docs/code-standards.md). Ask these questions in review:

| Question | Default | When to do more |
| --- | --- | --- |
| Who writes the state? | Borrow just the inputs and give one owner `&mut` access. | Return a result for another layer to execute, as in [`TileKill`](crates/tr-core/src/edit/kill.rs). Do not pass `App` into core. |
| Does the value need to outlive the call? | Borrow or move it. | `clone` for an independent snapshot, not to silence a borrow error. Check frequent allocations in the tick or draw loop. |
| Must threads share it? | Transfer ownership or send a result. | `Arc` shares ownership, not mutation. Keep `Mutex` guards short and away from I/O. See [worker progress and cancellation](crates/tr-app/src/app/worldgen_job.rs). |
| Function, module, trait or crate? | Start with a function in the owning module. Split a module around an invariant. | A trait needs a real interchangeable behavior; a crate needs an independent dependency boundary. Explain what the split prevents. |
| Is `unsafe` necessary? | Prefer safe APIs. | Isolate any unavoidable operation behind a safe interface. Document why bounds, lifetimes and aliasing hold, and test boundary cases. |

## Verify the branch

Before compiling **core or app test targets** in a fresh worktree, use the
.NET 10 SDK to run the [fixture script](tools/ensure_fixtures.ps1) first:
Rust embeds the files at compile time. It reuses existing files; keep inputs
from different versions separate. `-Force` regenerates all five, not just
the missing ones. [tools/test.ps1](tools/test.ps1) uses nextest by default;
plain Cargo works after fixture generation.

```powershell
dotnet --list-sdks
pwsh -File tools/ensure_fixtures.ps1
cargo check --workspace --all-targets --locked --message-format=short
cargo test --workspace -- --skip migrates_version_2_kinds_to_item_ids
cargo test -p tr-app --test main_anchors
```

Run these on the **synced** task branch. For workbench changes repeat affected
checks with `--features tr-app/debug` before any `--`. Keep exit codes and suite
summaries; investigate any mismatch. A partial run is not a workspace pass.
The named skip is the project's known migration failure.

- For items or recipes use Python 3: `python tools/gen_recipes.py --check`,
  `python tools/test_gen_recipes.py` and `python tools/GenItemData/gen.py --check`.
  Fix the generator, not its output.
- Follow the [verification protocol](docs/ROADMAP.md#verification-protocol)
  for deterministic state, screenshots and benchmarks. The [pixel diff](tools/pixel_diff.py)
  needs Pillow and NumPy. Report live observations separately from unit tests.

## Open a pull request

Review `git status --short` (including new files) and `git diff`. Format only
touched, hand-written files. Stage paths explicitly and inspect `git diff --cached`.
Never include retail files, reference sources, private saves or local captures.
Update affected docs and [feature anchors](docs/MAIN-RULES.md#3-the-tripwire-anchorstxt).
Use short imperative commits.

Fetch again and merge `origin/main` **into the task branch** if it advanced.
Resolve conflicts by checking both changes against the reference. Refresh
the [local graph](AGENTS.md#knowledge-graph-graphify--use-it-before-grepping)
and rerun the checks above. Review `git diff --stat origin/main...HEAD` and
`git diff --check origin/main...HEAD`. Push only the task branch to your
fork or agreed remote and open the PR against the project's `main`.

- **Scope:** task ID, intended change and what stays unchanged.
- **Reproduction:** reference build, base revision, setup and action.
- **Evidence:** expected vs actual results, tests, live observations and measurements.
- **Limits:** skipped or blocked checks, known differences and remaining risk.

Stop at review. [Landing on main](docs/MAIN-RULES.md#1-the-only-merge-procedure)
is a separate maintainer operation.
