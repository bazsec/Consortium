# Audit: Code mode vs Codex and Claude Code

Last audit: 2026-12-11 (second), after roadmap #6, #20–#22, #7.

Method: a headless run of the whole pipeline against real models on a new sample project (`live_full_flow`): "a small snake game for the browser, logic in snake.js as pure functions, tests with node:test". ChatGPT drove, Grok reviewed. The in-app UI still couldn't be driven (no screen control over Remote Control), so layout is unverified.

## What happened
- Plan in 9 s. Grok raised 3 real problems (food spawning on the snake, ES module loading over file://, dropped key presses). ChatGPT adopted all 3.
- Build in ~80 s: 3 files, then it ran `node --test` itself (passed) before finishing.
- Grok's code review approved, but took ~2.5 minutes.
- Whole flow ~4 minutes, ~12 K characters of output.

## Worse
- **Waiting is opaque.** A 2.5-minute review shows only a typing indicator. Claude Code shows what it's doing and for how long (#27, #12).
- **Earlier rounds of a reply vanish** once it looks things up and carries on (#26).
- **Can't run what was built** from the app (#29). Codex and Claude Code can at least launch it in a terminal.
- **No git** (#10). **Blunt context** (#23, #11).
- **Long tasks still need a click per milestone** (#13).

## Equal
- Reads, searches, edits parts of files, runs commands with approval, streams output, shows diffs, undoes steps.
- Edits → runs tests → fixes in one reply.

## Better
- The review caught design problems before any code was written (module loading over file://, key-press queueing) that a single model shipped without in earlier tests.
- Reviewers see the code *and* the latest test output.
- Decisions are logged with who suggested them.

## Not a gap after all
- The audit script showed "0 decisions" for the response, but that was the test reading text after the decision block had been stripped. The app parses the raw reply, so decisions are logged.
