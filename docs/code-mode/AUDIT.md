# Audit: Code mode vs Codex and Claude Code

Last audit: 2026-12-11 (seventh), after #46, #47, #19, #10, #48.

## Seventh audit (2026-12-11)
Live run: a Python command-line unit converter from scratch, in an empty git repo (not a web page, so no screenshot or PLAY). ChatGPT drove, Grok reviewed.
- Plan in 6 s, sized large; Grok approved and pitched an idea (print "5 km = 3.107 mi"). Build in one 100 s reply with tests run; code review: 8 ✓ promises, approved. 167 s total.
- By hand, 16 inputs: every ordinary conversion is right (5 km → 3.107 mi, 100 F → 37.78 C, −40 C → −40 F, 1 lb → 16 oz), errors are clear (km to kg names both kinds; an unknown unit lists the valid ones), exit codes are right.
- **Missed by everyone:** temperatures below absolute zero are accepted (−5 K → −278.1 C; −300 C → −26.85 K). The plan never mentioned physical limits and the reviewer only checked against the plan. Claude Code wouldn't reliably catch it either, but a team can do better: one reviewer whose job is to break things (#49).
- Committed with the app's helper as the Commit button would: only the team's files, `.consortium/` excluded, nothing left over. **Gap:** the message is just the request cut short ("…convert.py with…"); Codex and Claude Code write a real summary (#50).
- The driver's idea verdict for Grok's pitch didn't appear in the build, so the idea sits undecided (the build prompt asks for it; the driver skipped it).

## Earlier: sixth audit (2026-12-11)
Live run: a feature on an **existing** project, a best score for the memory game (fewest moves, then time; saved between visits; "New best!"). ChatGPT drove, Grok reviewed.
- Plan in 9 s, sized large, approved. Build in one 89 s reply: a pure `isNewBest` rule with 4 tests, localStorage handling (malformed or blocked storage ignored), and a "No wins yet" line.
- **New:** the driver used PLAY on its own. It won a game in the hidden browser, checked "New best!", checked that reset kept the record, and reloaded to check it was saved. Claude Code does this with a browser tool; Codex usually doesn't for a static page.
- Grok's review started with 5 ✓ promise lines, approved, and pitched an idea (explain the ranking) that the driver then added.
- By hand (three scripted games in headless Chrome): 15 moves → New best, 14 → New best, 16 → no; the best line shows 14 moves in 0:12 with the ranking note. 4/4 tests. 145 s total.
- **Found in the tooling:** PLAY stopped scripts at 15 s of page time without saying so (now 60 s, and a cut-off is reported). The test harness didn't split off IDEA lines before checking approval, so it ran an extra fix round (harness only; the app was right).
- **Gap:** every PLAY and screenshot shares one browser profile, so saved data (localStorage) leaks between runs. My first check started with the driver's saved best. Results should start clean (#46).
- **Gap:** reviewers don't see the driver's PLAY results the way they see its command results, so Grok couldn't build on that evidence (#47).
- **Still open:** git commits per milestone (#10), time and cost per step (#37), sending the whole project every turn (#23).

## Earlier: fifth audit (2026-12-11)
Live run: a memory card-matching game from scratch (game.js pure rules, ui.js, index.html, node:test). ChatGPT drove, Grok reviewed.
- Sized **large**, plan approved by Grok with one idea (best score in localStorage). Build in one 83 s reply: 4 code files plus notes (PLAN, PROGRESS, PROJECT), ran `node --check` and `node --test` itself. Grok approved the code. 169 s total.
- By hand, in headless Chrome with a script clicking cards: the page looks polished ("Tidepool", teal cards); mismatches flip back after ~1 s; the third-card lock holds; the win shows "You won in 15 moves!", the timer stops at 0:08, New game resets everything. 3/3 tests pass.
- **Equal:** a working, tested, nice-looking result with one prompt, as Codex or Claude Code would give.
- **Better:** the plan got an independent check and a feature idea; notes files record the project for later sessions.
- **Gap:** nobody explicitly held the build to the plan's promises (#41). (I first thought the 3 tests missed some promised cases; on a closer read they cover them all, which the #41 checklist then confirmed.)
- **Gap:** the screenshot is static. I had to write a script to actually play; a reviewer should be able to do that (#42).
- **Gap:** I could still only check the app window by reasoning about code, not on screen (#17).
- **Gap:** each review re-sends the whole project even for one-line fixes (#23, still open).

## Earlier: fourth audit (2026-12-11)
Live run: discount codes for a small multi-file JavaScript shop (cart.js logic, app.js UI, index.html, node:test tests). ChatGPT drove, Grok reviewed.
- Sized **large** (right: 4 files and design choices), so it got a plan review. Grok caught two real bugs before any code: the totals wouldn't add up with a hidden shipping charge, and putting the code box in a form would make the bare "Add" buttons submit it. Both were adopted.
- Build ~2 min in one reply, ran `node --test` itself; Grok approved. 168 s total. By hand: SAVE10 → 44.60, FREESHIP → 44, unknown code → error, 5/5 tests pass.
- **Gap:** nobody looked at the page. Claude Code and Codex can use a browser or screenshots; here the UI is only checked by reading code (#38).
- **Gap:** both reviewers would look for the same things if there were two (#39).
- **Gap:** no way to add a note mid-step (#40).

## Earlier: third audit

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

## Eighth audit (2026-12-11): a Node library

**Task:** "parseDuration('1h 30m') → ms and formatDuration(ms) → shortest string, clear errors, node:test tests, README", in an empty git folder. ChatGPT drives, Grok reviews alone (full plan).

**Result:** 250 s. Plan, critique approved, one build (96 s) with `npm test` run by the driver, review approved. Commit subject: "Add exact duration parsing and whole-unit formatting".

**By hand (31 inputs):** all sensible. Parses `1h 30m`, `2d4h`, `1.5h`, `500ms`, padded input; rejects empty, `h`, `-5m`, `1.5.5h`, `1e3s`, `1w`, `1h 30`, non-strings, each with the offset of the bad term. formatDuration rejects negatives, fractions, NaN, Infinity; `3599999` → `59m 59s 999ms`; round-trips. Debatable: `1H` rejected and `1h1h` accepted (summed). Only 5 tests, though they cover the cases.

**Good:** the driver noticed that "shortest" contradicts the example (`1.5h` is shorter than `1h 30m`), said how it read it in the plan, and the reviewer could see that. Claude Code would usually do the same in one go; Codex usually just picks one.

**Gap:** Grok's review was a bare `[APPROVE]`: no promise checklist, no RUN, no edge cases, though the plan was full size and it was asked to try to break it. The app accepts that as an approval. In Claude Code or Codex there's no second opinion at all, so a rubber stamp isn't worse than them, but it wastes the one thing Consortium has that they don't. → #51.

**Comparison today:** for a small, well-specified library, the result matches what Claude Code or Codex would make in about the same time (they'd take 1–3 minutes). The edge is only real when reviewers actually check; #49 and #51 push on that.

**Multi-model ideas:** (#52) when the driver states an interpretation of an ambiguous request in its plan, reviewers are asked whether they'd read it the same way; if they differ, Brett gets one question before building.

## Ninth audit (2026-12-11): a Rust game

**Task:** "Snake: arrow keys, food grows it and scores, walls or yourself end it, score shown, R restarts", empty git folder. ChatGPT drives, Grok reviews alone.

**Result:** the driver chose Rust + macroquad with a reason (grid, keys and a tick; no physics or scenes). Plan 7 s, build 61 s (`cargo build && cargo test` passed), review about 7 minutes, approved with 7 ✓. 489 s in all. By hand: 7 tests pass and the game window runs.

**Good:** the stack choice works as intended, and the rules are separated from drawing and unit-tested (turn reversal, growth, legal move into the departing tail, collisions, reset).

**Gaps:**
- Grok tried to test with multi-line `python3 - << 'PY'` scripts. A RUN line is one line, so the script body never ran; it failed twice, then poked through the cargo registry with one-liners. Most of the 7-minute review was that. → #58 multi-line RUN.
- Its commands copied the project to `/tmp/orchard-edge`: RUN can write anywhere the user can. Claude Code and Codex sandbox or ask per command; Consortium asks once per command but has no folder boundary. → #59.
- Its IDEA spotted a real flaw (the RNG is never seeded, so the first apple is always in the same place) but it approved anyway. Fine as an idea; the driver can pick it up.

**Comparison today:** Claude Code or Codex would make the same game in 1–2 minutes with tests. The result is as good; the review added little and cost 7 minutes, mostly due to #58.

**Multi-model idea:** (#60) a reviewer's IDEA that names a concrete flaw ("always the same place") is offered to the driver as a quick follow-up fix after approval, one click for Brett.

## Tenth audit (2026-12-11): changing an existing Godot game

**Task:** on the audit's Godot platformer: "add a double jump (reset on landing) and a level timer, with the best time per level kept between runs". ChatGPT drives, Grok reviews.

**Result:** 663 s. The plan stated an ASSUMING line (time runs from course start to flag, including respawns, excluding pauses). Grok's critique had points; the driver's response again had no DECISIONS block, and the side request filled in 3. Build 201 s; the driver ran the Godot check and extended its own flow test. Grok blocked the code review with two real bugs: pressing Start also made the player jump, and respawning lost the double jump. The fix covered both, with tests. Commit subjects: "Add double jumps and persistent course times", "Prevent Start from triggering a jump and preserve double jump on respawn".

**By hand:** Godot check clean; the flow test prints "PASS: menu, jump limit and reset, pause-safe timer, respawn, both flags and persistent records". Records use Godot's ConfigFile at `user://course_records.cfg`, which is correct.

**Good:** this is the multi-model edge working: two input bugs a single agent would likely ship were caught by the reviewer and fixed with tests.

**Gaps:**
- 11 minutes is slow next to Claude Code or Codex (roughly 2–4 minutes for this). Builds take 2–3 minutes and Grok turns take 1–2 minutes each. → #37 (time per step) moves up, plus #61 to cut the waiting.
- The game's tests write the save file to Godot's real user data folder (outside the project), so running tests can change the player's actual best times. → #62.

**Multi-model idea:** (#63) when a reviewer blocks with a bug, it also writes the failing test (it found the bug, so it knows the case); the driver's fix must turn that test green. Red-then-green across two models.

## Eleventh audit (2026-12-11): Rust todo CLI from scratch

**Task:** empty folder: "a command line todo app in Rust (add, list, done, remove), kept in todos.json, with tests". ChatGPT drives, Grok (now at Low effort) reviews.

**Result:** 66 s in all (plan 8 s, critique 6 s, build 30 s, review 22 s). Cargo project with 3 integration tests; `cargo test` passes. Grok approved the plan, then before approving the code ran three edge scripts of its own in $TMPDIR: quotes in the text, an empty todos.json, and "01" as a number. No bugs, so no PROOF.

**By hand:** add/list/done/remove and the error paths (unknown number, no arguments: message + exit 1) all behave.

**Against Claude Code / Codex:** about the same time now (the tenth audit's 11–16 minutes was the effort bug), and the reviewer's independent edge checks are something a single agent doesn't do by default. Still behind on: the reviewer's checks vanish after the review (a single agent would usually keep them as tests), and nothing has been verified in the real app's UI since v012 (computer use isn't set up).

**Gaps / ideas:**
- #65: a reviewer's edge scripts that pass are thrown away. Offer them to the driver as regression tests to keep.
- #66 (multi-model): for a from-scratch build, a reviewer writes acceptance tests from the agreed plan before the driver builds, without seeing the code; the build has to pass tests it didn't write.

## Twelfth audit (2026-12-11): debugging failing tests

**Task:** an existing Python project (paging helpers + 5 unittest tests, 3 failing from two planted bugs: a page offset one page too far, and a page-number window that doesn't shift back near the last page). Request: "The tests fail (python3 -m unittest). Find out why and fix it."

**Result:** 23 s. The plan named both causes correctly before touching anything ("the current offset skips the first page"; "shift the window left when its right edge reaches last"), sized it small, and changed only paging.py: two one-line fixes. All 5 tests pass; my own edge checks (first/last/middle pages, fewer pages than the window, zero pages, a page past the end) are all right. Grok approved after running the suite verbosely (9 s).

**Against Claude Code / Codex:** same speed and the same minimal fix; this is the bread-and-butter task and the team does it well. Where a single strong agent would still do better: it often adds a regression test for each bug it fixes; here nobody did. And the reviewer, on a change sized small, only re-ran the existing tests: no edge probing, no second view of the cause.

**Gaps / ideas:**
- #68 (multi-model): blind diagnosis. For a "this is broken, fix it" request, a reviewer states the cause independently, before seeing the driver's plan. Agreement raises confidence; a different cause is raised before any code changes.
- #69: a bug fix comes with a regression test for each bug, even when sized small; the reviewer checks it fails on the old code (reusing the PROOF run).

## Thirteenth audit (2026-12-11): a refactor across three files

**Task:** a small Node project (ES modules, `node --test`) with the same email regex copied into signup.js, invite.js and newsletter.js. Request: "Pull it into one shared module and use it in all three. Behaviour must not change." Planted trap: newsletter.js calls `email.trim()` directly while the other two use `String(email)`, so non-strings behave differently.

**Result:** 128 s. The plan caught the trap on its own: "Keep normalization in each caller … `subscribe` calls `email.trim()` directly. That distinction matters," and kept it. Grok's acceptance tests (the new step) pinned it with an object whose `toString` and `trim` disagree, plus direct tests of the new `isValidEmail`. The refactor is minimal (src/email.js plus three one-line swaps); 5 tests pass; `subscribe(42)` still throws as before. Grok's review ran the tests, two edge scripts and a search for any copy of the regex left behind, then approved with a ✓ per plan promise.

**Against Claude Code / Codex:** the result is as good as a careful single agent's and the trap was handled better than a quick one would. About 3× slower (128 s vs roughly 40 s): the acceptance-test step (16 s) and a long review (77 s).

**Odd:** the review's rounds produced 33,804 characters in all, though its final answer was short. A replay didn't reproduce it (that replay was treated as a small change). The harness can now print each round's size and ending (`ROUNDS=1`) to catch it next time. → #70.

**Multi-model idea:** #71 differential check for "behaviour must not change": a reviewer writes an input generator; the app runs the old code (from git, in a scratch copy inside .consortium) and the new code on the same inputs and compares outputs. Mechanical proof of no change, from a model that didn't do the refactor.

## Fourteenth audit (2026-12-11): a feature in an existing multi-module project

**Task:** a small Python expense tracker (argparse subcommands in spend/cli.py, a JSON store, a unittest test). Request: "Add 'spend export out.csv': a header row, amounts with two decimals, sorted by day; notes can contain commas and quotes."

**Result:** 23 s. Sized small, so no plan review and no acceptance tests. The driver added `cmd_export` with the csv module (quoting right), registered the subcommand in the project's style, and added a test. By hand: sorted, two decimals, a note with commas and quotes escaped properly, an empty store gives a header-only file. Grok approved in 3 s with a bare `[APPROVE]` and ran nothing.

**Flaw it shipped:** exporting to a folder that doesn't exist ends in a Python traceback, while the project's own `add` prints a message and exits 2. A careful reviewer comparing with the neighbouring command would have caught it.

**Against Claude Code / Codex:** same speed, same core result; a single agent might well miss the error path too. But the reviewer added nothing here, which is the multi-model edge wasted: small changes skip every check the app has, and a bare approval is allowed for them.

**Gaps:**
- #72: on a change sized small, a reviewer can approve without running anything. Even small changes should get the check plus one edge case run by the reviewer (one short push, like the planned builds).
- #73: new code isn't held to the project's own conventions (error handling, messages, exit codes). The review prompt should ask: does the new code handle errors and edge cases the way its neighbours do?

