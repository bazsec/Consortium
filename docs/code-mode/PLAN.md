# Plan: #11 Context for large projects (with #23)

## Goal
Big projects don't overflow the models, and small changes don't resend everything: each turn gets the files that matter in full, and the rest as a short outline.

## Approach
- Today every planning, build and review turn sends a snapshot of up to ~90 KB of code.
- New snapshot: always the files changed in this request and the files named in the plan/review; then the most relevant others by name match with the request, up to a budget; everything else as one line each (path, size, first comment or top-level names).
- Models can still READ anything not shown in full.

## Tests
- Unit: budget respected; changed and named files always included; outline lines for the rest.
- Live: a 200-file synthetic project; a change in one module is built and reviewed correctly.
