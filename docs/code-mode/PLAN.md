# Plan: #59 Commands can't write outside the project

## Goal
A model's RUN command can't change files outside the project folder (it may read anywhere it needs, e.g. toolchains).

## Approach
- macOS `sandbox-exec` with a profile: allow everything, deny file writes except under the project, the system temp folders the tools need, and caches the toolchains use (~/.cargo, ~/.rustup, ~/Library/Caches, npm/pip caches).
- Run every model command through it (not the Run button, which is Brett's own).
- When a write is denied, the error says so plainly, so the model learns to use $TMPDIR.
- If sandbox-exec is missing, run as now.

## Tests
- Unit: a command writing to a file outside the project fails and the file isn't created; writing inside works; cargo still builds.
