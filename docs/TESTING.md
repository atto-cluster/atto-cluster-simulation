# Testing

This repo is qualified by a Rust contract model plus an Atto fixture, per
the mandatory language policy in README.md: Rust and Atto are the only
implementation and testing languages, negative cases are required, skipped
cases never count as passing, and runs record exact revisions and outcomes.

## How to run

```bash
cargo test --all-targets
```

The CI contract workflow (`.github/workflows/contract.yml`) runs the same
command on every push and pull request.

## Rust contract model — `tests/model.rs`

A std-only model of the simulation contract: seed replay, invariant
checking, failure minimization and token conservation under crashes.
Each rule carries a positive and a negative case:

- `seeded_runs_replay_identically` — the same seed replays the same run.
- `invariant_violation_is_caught_not_swallowed` — a violation fails the
  run instead of being recorded silently.
- `minimization_keeps_the_shortest_failing_prefix` — a shorter failing
  prefix replaces a longer one.
- `crashes_park_tokens_without_losing_them` — parked + in-use always
  equals the total.

Seeded tests use a deterministic LCG so a failure is replayable from the
same seed.

## Atto fixture — `atto/cluster_simulation.atto`

The same rules expressed in Atto. Marked NOT_EXECUTED: the Atto backend
for this repo is not yet verified, so the fixture is a written contract,
not a passing test, until a backend runs it. Outcomes will be recorded
here with the exact revision.

## Qualification areas

README.md names: seed replay, invariant checking, schedule exploration
and minimized failures. Covered today by the cases above; schedule
exploration beyond seeded replay is tracked as an issue in this repo.
