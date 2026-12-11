# Plan: #34 A reviewer takes the wheel

## Goal
When the driver can't get the check passing, a different model gets one try with fresh eyes, instead of the step just ending in failure.

## Approach
- After a Build or Fix reply, run the project's check (the app already knows it). If it fails and the reply's own tries are used up, hand a Fix turn to the reviewer best placed (the first reviewer), with the failing output and a note that the driver got stuck.
- That reviewer writes the fix (FILE/EDIT), runs the check, and reports. The code review then goes on as usual, with the driver reviewing.
- One handover per step; if it still fails, the step ends and says so plainly.

## Files
- `consortium-rs/src/app.rs` — run the check after building; the handover.
- `consortium-rs/src/conductor.rs` — `Cue::Rescue` prompt.

## Tests
- Live: a project with a bug the driver is told not to notice (or a deliberately hard failure); the reviewer fixes it.
