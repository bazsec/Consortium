# Plan: #32 Planning sees the code

## Goal
In an existing project, the plan is based on the actual code, not just file names.

## Approach
- Plan and Critique cues get the code snapshot too, when the project already has files (the same budget as building).
- The driver is told: if the snapshot leaves out files that matter, READ them before planning.
- Fresh projects (no files yet) are unchanged.

## Files
- `consortium-rs/src/app.rs` — snapshot for Plan/Critique turns.
- `consortium-rs/src/conductor.rs` — prompts.

## Tests
- Live: plan for the to-do project names the real function (`complete`) and the off-by-one.
