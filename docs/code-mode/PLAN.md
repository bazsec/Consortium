# Plan: #39 Reviewer roles

## Goal
With two or more reviewers, each covers a different angle instead of all looking for the same things.

## Approach
- Roles: Correctness (does it run, logic, edge cases), Experience (what the user sees and does; gets the screenshot first), Tests (are the important paths tested, do the tests test anything), Security & data (unsafe input, secrets, data loss).
- Assigned automatically in order to the reviewers (1 reviewer: all-round, as now). The human can change a reviewer's role in the panel.
- Each reviewer's plan and code review prompt names its role and says others cover the rest.

## Files
- `consortium-rs/src/data.rs` — `Project.roles: map of participant key → Role`.
- `consortium-rs/src/conductor.rs` — role text in review prompts.
- `consortium-rs/src/views/project.rs` — role picker in the Team section.

## Tests
- Unit: default assignment; prompt contains the role.
