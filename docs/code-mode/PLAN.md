# Plan: #37 Time (and rough cost) per step

## Goal
Each step shows how long it took, so slow steps are visible to Brett and to me (#61).

## Approach
- Record when each reply starts and ends (it already has a timestamp; add a duration).
- Show "· 2m 10s" next to the step label of each reply in Code mode.
- Rough cost later (needs token counts per provider).

## Tests
- Unit: duration formatting; duration stored when a reply finishes.
