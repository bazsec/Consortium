# Plan: #41 Check the result against the plan

## Goal
The code review catches promises the build didn't keep: each plan item is either done or listed as missing, and missing ones get fixed.

## Approach
- In the ReviewCode prompt, include the plan (the latest Plan / Respond / Settle reply, or notes/PLAN.md) under "What was promised", and ask the reviewer to start with a short checklist: each promise ✓ or ✗ with a word on what's missing.
- A ✗ counts as a numbered point (so the Fix step gets it); all ✓ plus no other points is an approval.
- In the chat, the checklist shows as a compact list under the review.

## Files
- `consortium-rs/src/conductor.rs` — plan text in the ReviewCode cue; parse the checklist.
- `consortium-rs/src/views/chat.rs` — show it.

## Tests
- Unit: parse ✓/✗ lines; the prompt includes the plan.
- Live: the audit-5 game with the plan; the reviewer lists the missing tests.
