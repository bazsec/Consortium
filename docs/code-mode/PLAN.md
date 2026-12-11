# Plan: #10 Git: a commit per milestone

## Goal
When a build is approved, the project gets a git commit Brett can see and undo, like Codex and Claude Code leave behind.

## Approach
- If the project folder is a git repo (or Brett turns it on for a new folder: `git init`), after a build is approved the app offers **Commit** with a message the driver wrote (its summary line). One click commits the files the team changed (only those), never pushes.
- The project panel shows the last few commits.
- Not a git repo and not turned on: nothing changes.

## Files
- `consortium-rs/src/project.rs` — git helpers (is_repo, commit_paths, log).
- `consortium-rs/src/app.rs` / views — Commit button after approval.

## Tests
- Unit: commit only the changed paths in a temp repo; log parsing.
