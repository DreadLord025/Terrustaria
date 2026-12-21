# Giving an agent one task

Use [CONTRIBUTING.md](../../CONTRIBUTING.md) for setup and checks.
[AGENTS.md](../../AGENTS.md) defines the repository rules. A task to
investigate, edit or prepare a PR is not a request to land it on `main`.

## Task brief

```text
Task: <catalog ID or direct request> in <task worktree and branch>
Mode: <read-only review | local edits | explicitly authorized Git actions>
Reference: <build, symbol, caller and starting Rust revision>
Expected: <starting state, action, next reader and observable result>
Scope: <allowed paths, non-goals, inputs that must stay local>
Verify: <catalog check, focused test and any live comparison>
Stop if: <missing evidence, conflicting behavior or a required decision>
```

## Before editing

1. Check the worktree, branch, status and ownership of existing changes.
   Never use the primary checkout for task work. If the task is already
   claimed, coordinate before changing it.
2. Follow the [sync and graph steps](../../AGENTS.md) within the granted
   scope. Run one graph update at a time. If the local C# graphs are absent,
   label the query Rust-only. Confirm results in the actual source; a missing
   graph edge does not prove a caller is absent.
3. Read the task row, its cited evidence and the relevant callers. Follow
   the current [porting rule](../../AGENTS.md#the-golden-rule-port-the-c-first).
   If the reference is missing or mismatched, report
   which claim is blocked rather than guessing a constant or expected result.

## Handoff

Report changed paths, behavior before and after, commands and outcomes,
and any unverified live behavior. Distinguish a missing prerequisite from
a regression. Never bypass a failed check, repin a baseline to match the
candidate or mark a blocked task complete.

Stop at the authorized boundary. List any pending commit, branch publication,
PR, merge or cleanup instead of assuming permission. For **explicitly assigned
maintainer landing only**, follow [MAIN-RULES §1](../MAIN-RULES.md#1-the-only-merge-procedure).
Never manufacture a merge from a saved tree. Verify the remote content as
well as ancestry before reporting that a change landed.
