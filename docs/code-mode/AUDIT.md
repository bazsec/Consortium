# Audit: Code mode vs Codex and Claude Code

Last audit: 2026-12-11 (third), after #8, #26, #27, #29, #30, #31.

Method: the whole pipeline run live (`live_full_flow`) on an **existing** Python project: a to-do CLI with an off-by-one bug, plus a feature request (due dates with overdue marks). ChatGPT drove, Grok reviewed. I then used the result by hand. The app window still can't be checked over Remote Control.

## What happened
- Plan in 7 s, Grok approved it, build ~85 s, code review approved after running the tests itself. ~2.5 minutes total.
- The bug fix and due dates both work by hand; the overdue mark is computed at list time, invalid dates are rejected, and tests cover the edge cases.
- The driver wrote notes/PLAN, PROGRESS and PROJECT alongside the code.
- **But the plan was written without reading the code**: planning only gets the file list. It worked because the request was precise.

## Worse
- **Small changes are slow** (#33). Claude Code or Codex would fix this bug in well under a minute. Here every request gets a plan review and a code review.
- **Planning is blind to the code** (#32).
- **Long tasks still need a click per milestone** (#13).
- **No git** (#10), **blunt context** (#23, #11).
- **Unverified UI**: none of the cards, panels or buttons added today has been seen on screen.

## Equal
- Reads, searches, edits parts of files, runs tests and fixes failures, asks before running commands, streams output, shows diffs, undoes steps, runs the project.
- Keeps project notes (like CLAUDE.md / AGENTS.md, but kept up to date by the team every step, plus a plan checklist and progress log).

## Better
- A second model checks the plan and the code, can run the tests itself, and can block.
- Reviewers pitch ideas; the driver decides; everything is logged with who suggested it.
- Decisions and ideas are written into the project as files, so they survive across sessions and tools.

## Multi-model ideas added
- **A reviewer takes the wheel** when the driver is stuck (#34).
- **Scoreboard and suggested driver** from each model's track record (#35).
- **Two drafts** for hard parts, picked by tests and reviewers (#36).
