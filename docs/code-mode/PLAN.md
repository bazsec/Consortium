# Plan: #43 Reviewers can ask the driver

## Goal
A reviewer who isn't sure why something was done can ask the driver instead of guessing or raising a false problem.

## Approach
- In code and plan reviews, a reviewer may write `ASK <driver>: <one question>` as its whole reply (at most once per review).
- The app gives the driver a short answer turn (no files), then the reviewer continues with the answer in hand.
- Shown in the chat as a small question/answer exchange.

## Files
- `consortium-rs/src/conductor.rs` — parse ASK; Answer cue.
- `consortium-rs/src/app.rs` — route the question and resume the review.

## Tests
- Unit: parse.
- Live: a reviewer asks about a deliberate odd choice and then approves.
