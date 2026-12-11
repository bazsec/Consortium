# Plan: #69 Bug fixes come with regression tests

## Goal
Each bug fixed gets a test that fails on the old code and passes on the new, even for small changes.

## Approach
- For a bug report (reports_bug), the build prompt asks for one regression test per cause, in the project's test style, next to the fix.
- The code review is told to check each fixed bug has a test; the reviewer can prove a missing one with a PROOF as usual.
- Check "fails on the old code": the app runs the project's check against the files as they were before the build (from the history backup) with only the new test files added. Too heavy for a first cut; instead the reviewer is asked to confirm by reading that the test would have failed.

## Tests
- Unit: the build and review prompts for a bug report mention regression tests.
- Live: the paging project: tests added for both bugs.
