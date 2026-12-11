# Plan: #33 Right-size the process

## Goal
Small changes (a bug fix, a tweak) finish in well under a minute; big ones still get the full review.

## Approach
- The driver's plan starts with one line: `SIZE: small` or `SIZE: large`. Small means a change to a few lines in one or two files with no design choices.
- Small: skip the plan review; go straight to Build. The code review still runs after (the safety net stays), but reviewers are told to keep it brief.
- The human can always ask for a review; Build it / Keep building is unchanged.
- The header pill says "Quick fix" for small.

## Files
- `consortium-rs/src/conductor.rs` — `SIZE:` in the Plan prompt; `plan_size()` parser.
- `consortium-rs/src/app.rs` — Planning → Building when small.

## Tests
- Unit: parsing SIZE lines.
- Live: the to-do bug is sized small and goes plan → build → code review, faster than before.
