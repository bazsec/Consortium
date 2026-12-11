# Plan: #71 Differential check for "behaviour must not change"

## Goal
For a refactor that must keep behaviour, the app runs the old and the new code on the same inputs and shows any difference: mechanical proof from outside the model that did the refactor.

## Approach
- Detect the request ("behaviour must not change", "without changing behaviour", "refactor", "pull … into", "clean up").
- In the code review, the reviewer writes a `COMPARE:` script: a short program that calls the changed code on many inputs (including odd ones) and prints one line per input.
- The app makes a copy of the project as it was before the build (from git HEAD, `git worktree`-free: `git archive HEAD | tar -x` into .consortium/tmp/before), runs the script in both folders, and diffs the outputs.
- The reviewer sees the diff before its verdict: identical output, or the lines that differ.

## Tests
- Unit: request detection; COMPARE parsing; diffing two outputs.
- Live: the refactor project with a planted behaviour change in the build.
