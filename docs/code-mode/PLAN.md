# Plan: #67 Reviews leave no files behind

## Goal
Commands a reviewer runs (edge checks, PROOFs) don't leave files in the project. Seen: a todos.json in the root from an edge check.

## Approach
- Before a code review turn's first command, list the project's files (the app already lists them, skipping .consortium, target, node_modules, .git).
- After the review turn finishes, any new file that no FILE/EDIT block wrote is a leftover: delete it (they're untracked and brand new, made in this turn) and note it in the chat: "Removed 1 file a check left behind: todos.json".
- Only for review turns (reviewers don't write files there), never for build/fix turns.

## Tests
- Unit: leftovers = after − before − written.
- Live: the todo CLI review again.
