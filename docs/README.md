# Terrustaria developer guide

To set up a worktree, run the first tests and open a PR, start with
[Contributing](../CONTRIBUTING.md). For a delegated task, use the
[agent workflow](engineering/AGENT_WORKFLOW.md). For installation and
controls, see the [player README](../README.md).

## Working on the current port

| Question | Where to look |
| --- | --- |
| What is missing, and how do I verify it? | [Task catalog](ROADMAP.md#task-catalog), the row's cited audit and the [verification protocol](ROADMAP.md#verification-protocol). |
| Which rules apply? | [Repository instructions](../AGENTS.md), [code standards](code-standards.md) and [merge safety](MAIN-RULES.md). |
| Where does the change belong? | [Project tree](ARCHITECTURE.md#project-tree), [module index](ARCHITECTURE.md#where-to-look), [frame flow](ARCHITECTURE.md#frame-flow) and [UI map](UI.md). |
| What does the original do? | [C# to Rust map](PORT_MAP.md). Locate the symbol in the relevant build before relying on a line number. |
| Why might the result differ? | [Analysis and deviations](ANALYSIS.md), [RNG order](ANALYSIS.md#the-rng-order-contract-s1-a-10), [bug reports](BUG_REPORT.md) and [screenshot baselines](GOLDEN_REPIN.md). |
| What has already been decided? | [Stage 2](ROADMAP.md#stage-2--engine--performance), its [approval process](ROADMAP.md#s2-6--process-gates) and [non-goals](ROADMAP.md#non-goals-updated-2026-11-12). |

The roadmap owns task status. The [atlas](ATLAS.md) is an earlier plan.
Use the [research index](ROADMAP.md#appendix--research-index) or
[consolidated findings](research/90-consolidated-findings.md) to find the
[original reports](research/). Each describes the revision it inspected.
