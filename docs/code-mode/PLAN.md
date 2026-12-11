# Plan: #12 Stop halts everything, cleanly

## Goal
Stop mid-build leaves no half-written files and no running command, and says what state it left.

## Approach
- Check what Stop does today in each step (streaming, lookups, commands, plays, screenshots, asks).
- Files are only written when a reply's blocks are complete, so a cut-off reply writes nothing: verify, including FILE blocks finished before Stop.
- After Stop, a short note in the chat: what was in progress, and which files (if any) were already written this step, with Undo.

## Tests
- Unit: stopping during each activity leaves the chat idle.
