# Plan: #46 Fresh browser per run

## Goal
Every PLAY and screenshot starts like a first visit: no localStorage, cookies or cache from earlier runs.

## Approach
- `project::play` and `project::screenshot` create a new profile folder (`.consortium/browser/<stamp>`) and remove it after the run.
- Remove the old shared `.consortium/browser` profile the first time.

## Tests
- Unit: profile path is per run.
- Live: a script that writes localStorage, run twice; the second run sees nothing.
