# Plan: #58 Multi-line RUN

## Goal
Models can run a multi-line script, like PLAY does for pages.

## Approach
- Parse `RUN:` with nothing after it (or `RUN: sh`) followed by a fenced block: the block is the command.
- A one-line RUN containing `<<` (a heredoc whose body can't come along): don't run it; answer with how to send a script instead.
- Prompts: show the block form next to RUN.

## Tests
- Unit: parse RUN with a fenced script; heredoc on one line refused with the hint; strip_lookups removes the block.
- Live: run a multi-line Python check in the snake project.
