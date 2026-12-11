# Plan: #35 Scoreboard and suggested driver

## Goal
Each project shows how each model has done, and suggests who should drive.

## Approach
- Count per model, per project (from messages already saved): builds and fixes written; code reviews approved first time; blocks received; times a reviewer had to take over; checks passed/failed.
- A "Team" section in the Decisions tab: one row per model with those counts.
- A suggested driver: the model with the best record (approved first time, fewest rescues), with a "Make driver" button. Only after at least 2 build steps.

## Files
- `consortium-rs/src/conductor.rs` or a new `score.rs` — compute from the chat.
- `consortium-rs/src/views/project.rs` — the Team section.

## Tests
- Unit: scores from a synthetic chat.
