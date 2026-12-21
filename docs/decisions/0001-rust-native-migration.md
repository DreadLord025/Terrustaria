# RFC 0001: Preserve behavior without requiring a structural translation

**Proposed** · [Current architecture](../ARCHITECTURE.md) · [Port map](../PORT_MAP.md)

## Decision requested

Allow contributors to implement a **missing rule directly in Rust** when
they can specify and independently verify its behavior. Apply the same
criteria across the project. Keep faithful translation as the fallback
when the evidence is incomplete.

Today the [golden rule](../../AGENTS.md#the-golden-rule-port-the-c-first)
and [code standards](../code-standards.md#2-code-examples) require matching
the C# structure before verification and refactoring. This proposal changes
only that intermediate step. Those rules remain in force until maintainers
explicitly amend them. Accepting this document for discussion does not
authorize an implementation, engine rewrite or change of target version.

## Review guide

1. [Engine boundaries](../architecture/ENGINE.md) — who can change state, and when?
2. [Reference and compatibility](../gameplay/REFERENCE.md) — which build, caller and file direction are we comparing?
3. [Gameplay contracts](../gameplay/GAMEPLAY_CONTRACTS.md) — what could expose a difference during play or after a restart?
4. [Testing and measurements](../engineering/TESTING.md) — what evidence would justify accepting or rejecting a change?

## Why change the rule?

Reading the original tells us what the game does. Rust ownership should
then tell us where the state lives and who can change it. When those
boundaries differ, requiring an intermediate copy of the C# structure
can mean writing the same rule twice. The trade-off is that reviewers
lose a line-by-line comparison and need stronger evidence at the caller.

**The same branch can mean different things.** In Windows Host & Play, the
client can skip saving the world because a separate server owns it. In
Terrustaria the server lives in the player's process. A test that the client
skips a write cannot tell us whether the last edit survives. Follow the
[actual shutdown paths](../gameplay/REFERENCE.md#host-shutdown) and check
[the world after restart](../gameplay/GAMEPLAY_CONTRACTS.md#save-01).

**Different order can change the game.** Moving a drop before checking its
neighbors can put it out of range. Preserving the distance
formula alone is insufficient. The [moving-stack case](../gameplay/GAMEPLAY_CONTRACTS.md#drop-01)
shows why order, intermediate state and the next reader belong in the contract.

## Proposed rule

> Read and cite the matching C# implementation and its callers first. For
> a missing rule, a different Rust structure is acceptable if the task names
> the reference build, state owner, inputs, branches, first affected readers,
> ordered effects and failure cases. Establish expected results independently
> of the candidate. Verify both the rule and its production caller. If an
> important dependency cannot be accounted for, port faithfully first.

Preserve constants, arithmetic and rounding, iteration and tie order,
same-tick visibility, random draws, pixels, audio cues and supported data.
This includes surprising behavior. A balance change or deliberate departure
needs its own review and [deviation record](../ANALYSIS.md).

The exception applies only to missing behavior. For working code, **keep**
what already fits, **isolate** a dependency that blocks testing or reuse,
and **replace** an implementation only when a smaller change cannot meet a
specific correctness or measured performance target. Separate refactors,
fixes and optimizations: [each needs a different comparison](../engineering/TESTING.md).

**Example:** suppose manual cursor limits are missing but a controller
input path is available. A contributor could compute bounds from explicit
player, item and view data. Test every edge against the agreed build,
including the first tile outside it, then exercise actual tool use in
[REACH-01](../gameplay/GAMEPLAY_CONTRACTS.md#reach-01). A bounds fixture
alone is insufficient. By contrast, [isolating movement input](../architecture/ENGINE.md#movement-input)
is an ordinary refactor. It cannot validate a policy for new ports.

## Rollout and reversal

1. **Decide the policy separately from the version.** If adopted, amend the
   structural requirement in both governing documents together. Keep the
   [verification protocol](../ROADMAP.md#verification-protocol). Treat
   [Windows 1.4.6.2](../gameplay/REFERENCE.md#version-markers) as additional
   evidence, not a silent upgrade of the audit or the Stage 2 baseline.
2. **Start with an eligible missing rule in the catalog.** Confirm it is
   absent in the current checkout. Agree on the expected results before
   coding. Keep working Rust in place. Do not combine a new rule with a new
   scheduler, storage layout, save format or protocol.
3. **Review the first result before expanding.** Require [comparison evidence](../engineering/TESTING.md#comparison-record),
   one production implementation and a test independent of the application
   shell. If the caller reveals an unexplained difference, stop, keep the
   reproducer and revert the isolated change. Use the faithful path instead.
   If the criteria repeatedly miss dependencies, withdraw the exception.

Stage 1A/1B and the [S2-7 version comparison](../ROADMAP.md#s2-7--crate-adoption-plan-2026-11-27)
still precede Stage 2. Take [fresh measurements](../ROADMAP.md#s2-0--fresh-measurements-first-task-of-stage-2),
then follow [S2-6](../ROADMAP.md#s2-6--process-gates): engine design, network
design, joint review, approval, then implementation planning. This RFC
replaces neither specification.

## What success looks like

Start a new character and world. Explore, build, craft, fight, die and
recover. Defeat the Wall of Flesh, see the terrain and encounters change,
and continue through Moon Lord without debug shortcuts. Restart and reconnect
with a friend. Buildings, items, character progress and world progress should
still agree. [PLAY-01](../gameplay/GAMEPLAY_CONTRACTS.md#play-01) tests that
route; it does not certify every mechanic.

The Rust game runs without executing the original game code. Each migrated
rule has one owner and can be tested with explicit inputs. A supported
save survives a restart; a failed write leaves a recoverable last good state.
Performance claims include long frames, memory and load or save costs where
relevant. The [existing exclusions](../ROADMAP.md#non-goals-updated-2026-11-12)
remain unchanged.
