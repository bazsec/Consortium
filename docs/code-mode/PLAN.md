# Plan: #64 Confirm each PROOF fails before the fix

## Goal
A PROOF only proves something if it fails on the code as reviewed. The app checks that right after the review.

## Approach
- When a code review round ends with objections, run each PROOF (same permission rules) before the fix starts.
- A PROOF that already passes: noted in the chat as "doesn't fail now, so it proves nothing", and left out of the post-fix run.
- Failing ones (red) are noted and passed to the fix as before.

## Tests
- Unit: choosing which proofs go on (only the red ones).
- Live: the median project again.
