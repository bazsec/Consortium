# Plan: #68 Blind diagnosis

## Goal
For a "this is broken, fix it" request, a second model names the cause independently before seeing the driver's plan. Agreement raises confidence; a different cause is raised before any code changes.

## Approach
- Detect a bug-fix request (fails, broken, error, bug, crash, doesn't work, wrong output, fix …).
- In the plan critique, the reviewer first gets the request and the code but not the plan, and answers `CAUSE: <one line>` (it may READ/RUN). Then it sees the plan and critiques as usual, with its own cause beside the driver's.
- Simpler first cut: one critique turn whose prompt asks the reviewer to write its own CAUSE line before reading the plan section (the plan is placed after the instruction). Then the critique says whether the causes match; a mismatch is a point the driver must answer.
- Show "Causes agree" / "Causes differ" on the critique.

## Tests
- Unit: bug-request detection; CAUSE parsing; the critique prompt for a bug request.
- Live: the paging project again; Grok's cause matches the driver's.
