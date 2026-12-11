# Plan: #70 Runaway review rounds

## Goal
A review round that runs on (thirteenth audit: ~34k characters for a short final answer) is cut off and pressed for the verdict, instead of costing a minute and thousands of tokens.

## Approach
- Measure first: run a few planned (not quick) code reviews with ROUNDS=1 and see what the long rounds hold (pasted file contents? repeated text? hidden reasoning leaking?).
- Then a guard: if a review or critique round passes a size limit (e.g. 12k characters) with no lookup asked and no verdict, the app stops the stream and asks for the verdict now (VERDICT_NOW).

## Tests
- Unit: the runaway check.
- Live: the refactor project's full flow with ROUNDS=1.
