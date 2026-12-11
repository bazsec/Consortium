# Plan: #48 Git for new projects

## Goal
New Code mode projects get version history without Brett doing anything, and the Files tab can show what changed since the last commit.

## Approach
- Setting "Start new projects as git repositories" (on by default). When the app creates a project folder in Consortium Workspace, it runs `git init` and commits nothing until the first approved build.
- Files tab: files changed since the last commit get a dot; clicking shows the diff against HEAD using the existing diff view.

## Tests
- Unit: init on new folder only; changed-files list from `git status --porcelain`.
