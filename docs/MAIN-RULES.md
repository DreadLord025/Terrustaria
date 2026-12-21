# Working with `main` in this repo — rules for every agent

**For maintainers assigned to land a task.** For an ordinary contribution,
stop at [PR review](../CONTRIBUTING.md#open-a-pull-request).

**Read this before you merge anything.** It exists because landed work has been
silently deleted by other agents' merges **four times** in one day:

| # | what was lost | killer |
|---|---------------|--------|
| 1 | `App::enter_loaded_world` (BUG-21) | a ref-update merge from a stale tree |
| 2 | `App::enter_loaded_world` again (BUG-21 re-landed) | another stale-tree merge |
| 3 | `worldgen/dungeon_features.rs` + `touch_damage.rs` (spikes + contact damage) | `9f89c99` |
| 4 | `worldgen/dungeon_features.rs` (spikes + lights + wall variants) | `cc6298a`, 20 minutes after landing |

Nobody was malicious. Every loss came from the same two habits:

* building the merge **from a tree you made earlier** (`git commit-tree` over your
  branch's tree, `git read-tree`, `git merge -s ours`, restoring a stash, or
  copy-pasting files back), and
* trusting a **successful push** as proof that your work survived.

`git commit-tree` accepts a supplied tree and parents without merging their
contents. Both parents can appear in history even though the supplied tree
omits one side's work. That is why the check below verifies content as well
as ancestry.

---

## 1. The only merge procedure

Start in your clean task worktree, on the committed task branch. Confirm
`origin` is the project, not a fork. Replace placeholders and run one command
at a time. Stop on conflicts or failed checks; do not paste through to a push.

**Step 0.** Sync and verify the task branch. Resolve conflicts by reading
the reference and both changes, never by choosing a side wholesale.

```powershell
$task = git branch --show-current
git fetch origin
git merge origin/main
cargo test --workspace -- --skip migrates_version_2_kinds_to_item_ids
cargo test -p tr-app --test main_anchors
git push origin $task
```

**Step 1.** Fetch again. The ancestry check must exit 0; otherwise repeat
step 0. Create a fresh merge branch from that `origin/main` so it is the
first parent. If retrying, use a new merge branch name.

```powershell
git fetch origin
git merge-base --is-ancestor origin/main HEAD
git switch --no-track -c "merge-$task" origin/main
git merge --no-ff $task -m "Merge branch '$task': <summary>"
cargo test --workspace -- --skip migrates_version_2_kinds_to_item_ids
cargo test -p tr-app --test main_anchors
```

If already up to date, skip the push and verify the **task tip** in step 2.
Otherwise, after verification, `git push origin HEAD:main` advances the remote
to the tested merge commit. If rejected, return to the task branch and
resync; never force the push.

**Step 2.** Verify that the merge is in the remote history **and** the change
is present. Require exit 0 for ancestry and inspect the actual matches.
For a feature, check its anchor too.

```powershell
git fetch origin
git merge-base --is-ancestor HEAD origin/main   # use $task instead of HEAD if already contained
git show 'origin/main:<changed-path>' | Select-String -SimpleMatch '<changed symbol or text>'
git show origin/main:anchors.txt | Select-String -SimpleMatch '<added or renamed row, if applicable>'
```

## 2. Never do these

* `git commit-tree` / `git read-tree` / `git merge -s ours` / `git reset --hard
  origin/main` + copying files back — these *replace* a tree instead of merging
  one, and silently delete every other agent's landed work.
* `git merge -X ours` / `-X theirs` on a shared branch, or resolving a conflict by
  picking a side wholesale.
* `git push --force` to `main`, ever. If the push is rejected, `git fetch` and
  repeat the sync and checks from step 0, then merge from the new tip.
* Editing or deleting rows in `anchors.txt` to make a build pass (§3).
* Working in the **primary checkout**. Use your own worktree and its
  [local inputs](../CONTRIBUTING.md#local-inputs-and-first-run).
* Declaring a task done because the push succeeded. Landed-check (§1 step 2) or
  it is not landed.

## 3. The tripwire: `anchors.txt`

`anchors.txt` (repo root) holds one row per landed feature:

```
path|marker|feature name
```

It is checked in two places, so a lossy merge cannot ship:

* `crates/tr-core/build.rs` — **the build fails** with the lost feature's name
  (escape hatch for experiments: `TR_SKIP_ANCHORS=1`),
* `cargo test -p tr-app --test main_anchors` — the same rows, readable failure.

When you land a feature: **add a row** (one per major module or entry point).
When a refactor legitimately renames a marker: update the row in the same commit.

If the check fails, distinguish a [missing list](../CONTRIBUTING.md#first-checks-without-game-files)
from a changed marker or dropped code. Check the history before attributing
a loss. For confirmed dropped work, follow §4.

## 4. Re-landing dropped work (without touching anyone's checkout)

```powershell
git log --oneline --all -- '<dropped-file>'      # find the commit that had it
git worktree add ../TR-RELAND -b RELAND origin/main
cd ../TR-RELAND                                   # prepare local inputs and fixtures
git cherry-pick '<original-commit>'               # or: -m 1 '<merge-commit>'
cargo test --workspace -- --skip migrates_version_2_kinds_to_item_ids
# then §1 from step 0, including the anchors check
```

Resolve cherry-pick conflicts the same way as a merge conflict: read the C#
source, decide what the port needs, keep both sides' intent.

## 5. Before you open a terminal, in one line

`worktree, not the primary checkout` → `commit + push your branch` → `merge
origin/main forward` → `tests + anchors` → `merge-<task> from origin/main, --no-ff`
→ `push HEAD:main` → `landed-check`.

## 6. Copy-paste prompt for an AI agent

Only for an authorized landing. For normal tasks, use the
[agent brief](engineering/AGENT_WORKFLOW.md#task-brief).

> Land the reviewed task branch `<branch>` from its own worktree, not the
> primary checkout. Follow `AGENTS.md` and `docs/MAIN-RULES.md` §1 in order.
> Stop for a semantic conflict, failed check or missing anchor. Do not bypass
> checks, replace a tree or force-push. Report the tested revision, test and
> live results, remote ancestry and content checks, and what remains unverified.
