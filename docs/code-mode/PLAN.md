# Plan: #65 Keep the reviewer's edge checks

## Goal
The scripts a reviewer ran during an approved review, which passed, aren't thrown away: the driver is offered them and turns the useful ones into the project's tests.

## Approach
- Record each RUN a reviewer made in a code review, with its exit code (the message already lists what it ran).
- After an approval, if a reviewer ran passing scripts that aren't the project's own check, the app adds a follow-up chip: "Keep Grok's 3 checks as tests". One click sends the driver a short request with the scripts.
- The driver writes them as tests in the project's test style and runs the check.

## Tests
- Unit: picking the reviewer scripts worth offering (passing, not the plain check command).
- Live: the todo CLI's review scripts become tests.
