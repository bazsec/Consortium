# Plan: #66 A reviewer writes the acceptance tests first

## Goal
For a new build, the tests that judge it come from a different model than the code. A reviewer writes acceptance tests from the agreed plan before the driver writes code; the build must pass them.

## Approach
- After the plan is agreed (and only for builds not sized small), one reviewer gets a "write acceptance tests" turn: only tests, from the plan, black-box (run the program or call its public interface), in the stack the plan names. Saved under the project's tests folder.
- The driver's build is told the tests exist and must pass; it may not weaken them (it can say in one line why one is wrong, which the reviewer sees in the code review).
- The code review checks the tests weren't changed except as argued.

## Tests
- Unit: the new cue's prompt; only for non-quick builds; the build prompt mentions the tests.
- Live: a new small project: the reviewer's tests come first, the build passes them.
