# Plan: #63 A blocking reviewer proves the bug

## Goal
When a reviewer blocks for a bug, it writes a small failing test for it (red). The fix turn must make that test pass (green), and the app runs it to confirm. Two models, one red-then-green loop.

## Approach
- Code review prompt: a [BLOCK] for a bug comes with `PROOF:` + a RUN block (a test or script that fails now and should pass when fixed). Put scratch tests in $TMPDIR, or a real test file if the project has a tests folder.
- The app keeps the PROOF command with the review.
- Fix prompt: shows the PROOF and says it must pass.
- After the fix, the app runs the PROOF again and notes red → green (or still red) in the chat.

## Tests
- Unit: parse PROOF from a review; the fix prompt includes it.
- Live: the snake or platformer with a planted bug; Grok blocks with a PROOF that fails; the fix makes it pass.
