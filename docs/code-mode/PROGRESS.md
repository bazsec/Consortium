# Progress

## Waiting on Brett
- To let me check the new screens (scrolling, "Writing x…" builds, Run, screenshots) in the real app: open this Claude session in the desktop app on the Mac once and send a message from there; that sets up computer use. Until then, checks run through the test harness only.
- Does code still land in the chat box with v012? A screenshot, or which model was driving, would show the format the parser still misses (#53).

## Log (newest first)

### 2026-12-11 — core concept set: the best ideas win
- Brett set the core concept: different models' strengths, with the best idea winning. Added #74 competing plans, #75 learned strengths and #76 protect the outlier at the top of the roadmap.
- Next: #74.

### 2026-12-11 — #72 small changes get checked; #73 hold new code to its neighbours
- A bare approval of a change sized small now gets one push too (CHECK_FIRST_SMALL: run the check and at least one edge case such as a bad input, a missing file or an error path); the lone reviewer's "try to break it" applies to small changes as well. The code review asks that errors, messages and exit codes match the neighbouring code, and both edge-case prompts say a crash, traceback, panic or uncaught exception on bad input is a problem to raise unless the request wants it.
- Live, the fourteenth audit's CSV export again: with the push alone Grok ran its own edge cases and saw FileNotFoundError, but still approved. With the crash rule it blocked, compared with `cmd_add`, and wrote a PROOF; the fix catches OSError, prints "cannot write …" and returns 2. 48 s instead of 23 s, and the shipped code no longer crashes.
- Tested: 62 pass; three live runs.
- Next: #56 Bevy games (the macroquad half is done), then #13.

### 2026-12-11 — fourteenth audit (feature in an existing project)
- CSV export added to a Python CLI in 23 s, correct for sorting, decimals and quoting; but an unwritable path gives a traceback unlike the project's other command, and Grok approved a small change in 3 s without running anything. → #72 (small changes get the check-first push), #73 (hold new code to the neighbours' conventions).
- Next: #72.

### 2026-12-11 — #71 old-versus-new comparison for refactors
- For a request that must keep behaviour (refactor, "behaviour must not change", pull … into, deduplicate …) in a git project, the code reviewer is asked for a `COMPARE:` script that calls the changed code on many inputs, odd ones included. The app turns it into one command: unpack the last commit into the command's scratch folder (`git archive HEAD`), run the script there and in the project, diff the outputs, and print SAME or the differing lines. It runs with the review's PROOFs, under the same permission rules and sandbox, and the reviewer sees the result before its final verdict.
- Live, the thirteenth audit's refactor with a planted behaviour change (newsletter switched to String(email)): Grok caught it (reading the old files with git show and running its own check), blocked, and the fix restored it with a test. Second run (only two files refactored, behaviour kept): Grok wrote a COMPARE over 23 inputs including null, undefined, 1, {} and [] → SAME; plus a PROOF that newsletter.js wasn't refactored yet, red then green.
- Tested: request detection; COMPARE parsing; the command on a real repository (SAME, then DIFFERENT with -1/+2, scratch cleared); 62 pass; app launches. Limits: compares against the last commit (uncommitted work before the build counts as new), and untracked dependencies (node_modules) aren't copied.
- Next: fourteenth audit (#56, #70, #71 since the thirteenth).

### 2026-12-11 — #70 long review rounds: bounded, not runaway
- Reran the thirteenth audit's refactor from its first commit with per-round logging (ROUNDS=1): Grok's code review was 4 short rounds (95, 918, 55, 514 characters; 18 s). The 34k characters seen before match the review's 8,000-token cap (about 32k characters), so it was one round running to the cap (most likely a long edge-case script), which the cap already bounds. No guard added; the logging stays for the next time.
- Next: #71 differential check for refactors.

### 2026-12-11 — #56 Rust games are captured for reviewers that can see
- macOS can't capture another app's window without Screen Recording permission, so games save their own screen, as Godot does with --write-movie: the stack note asks a macroquad game to check CONSORTIUM_SHOT, and after its 60th frame call `get_screen_data().export_png(path)` and exit. When the code has the hook, the app runs `cargo run` (sandboxed, up to 3 minutes for a compile) with the variable set, and the picture goes to the vision reviewers with a note in the Godot style. The window shows briefly while it runs.
- Proved by hand on the ninth audit's snake first (clean 624×554 capture), then live: ChatGPT built a new macroquad paddle game, added the hook unprompted beyond the stack note, and the capture shows the title, score, ball and paddle as built. 106 s for the game.
- Tested: detecting the hook; can_screenshot; live capture through the app's code path; 61 pass; app launches. Bevy games aren't covered yet.
- Next: #70 runaway review rounds.

### 2026-12-11 — thirteenth audit (refactor across three files)
- The plan caught a planted behaviour difference and kept it; Grok's acceptance tests pinned it; minimal refactor, tests pass, behaviour unchanged. 128 s (about 3× a single agent). An unexplained 34k characters across review rounds → #70 (harness now logs per round). Idea: a differential old-vs-new check for refactors → #71.
- Next: #56 Rust game windows captured for vision reviewers.

### 2026-12-11 — #69 bug fixes come with regression tests
- For a bug report, the build prompt asks for a regression test per cause, in the project's style, that fails on the old code, and a line saying which test covers which cause; the code review is told a missing or toothless one is a problem.
- Live, paging project: 2 regression tests added next to the two one-line fixes (5 → 7 tests). Checked by hand: on the old paging.py the suite fails 5 (the 3 originals plus both new ones); with the fix, all pass. 29 s in all, diagnosis included.
- Tested: the prompts carry the request for bug reports only; 60 pass; app launches.
- Next: thirteenth audit (#60, #67, #68, #69 since the twelfth).

### 2026-12-11 — #68 blind diagnosis for bug reports
- A request that reports something broken (fail, broken, crash, error, doesn't work, wrong output, traceback, …) now starts with a "Finding the cause" step: the first reviewer READs and RUNs on its own, without any plan to see, and answers only `CAUSE:` lines. The driver's plan then has to open with `CAUSE AGREES` or `CAUSE DIFFERS: …`. A disputed cause sends the plan to the full plan review even when it's sized small.
- This runs before the plan, not inside the critique, because bug fixes are usually sized small and skip the critique (the twelfth audit did).
- Live, the twelfth audit's paging project: Grok ran the tests and named both causes exactly (4 s); ChatGPT's plan: "CAUSE AGREES"; fixed, tests pass, 24 s in all (23 s without the step). A live "differs" case hasn't happened yet.
- Tested: bug-report detection (and not on feature requests), CAUSE parsing with markdown; 60 pass; app launches.
- Next: #69 regression tests for bug fixes.

### 2026-12-11 — #67 reviews leave no files behind
- The app lists the project's files when a plan or code review starts; when it finishes, any new file (a review writes none) is moved to `.consortium/leftovers/<time>/` with its path kept, empty folders the check made are removed, and the review gets a line: "Moved 1 file the checks left in the project (todos.json) to .consortium/leftovers." Moved, not deleted, in case one was wanted. Skipped when the project is too big to list in full (500 files), so nothing past the cap is mistaken for new.
- The note is added after the verdict is read (text after "[APPROVE]" once broke approval parsing).
- Tested: leftovers found and set aside (nested folder too), originals kept under leftovers; 59 pass; app launches. The harness doesn't go through this path, so it hasn't run live.
- Next: #68 blind diagnosis for bug-fix requests.

### 2026-12-11 — #60 a reviewer's idea is one click from where it was said
- An open IDEA now has "Build next" and a dismiss button right on its chip under the reviewer's message (including "signs off" approvals), not only in the Decisions tab. "Build next" puts "Let's build Grok's idea next: …" in the message box (sending stays Brett's call) and marks it taken; dismissing marks it declined. Both update notes/IDEAS.md.
- Found the plumbing was already there (the panel had both actions); the gap was that the idea sat in a tab nobody opens after an approval.
- Tested: 58 pass; app launches. Not seen on screen.
- Next: #67 clean up files a review's commands leave in the project.

### 2026-12-11 — twelfth audit (debugging failing tests)
- Two planted bugs in a Python paging module found from the plan alone and fixed in two lines, 23 s; all my hand edge checks pass. On a par with Claude Code / Codex. Gaps: no regression tests for the fixed bugs (#69); a second model never checks the diagnosis (#68, a multi-model idea).
- Next: #60.

### 2026-12-11 — #66 a reviewer writes acceptance tests before the build
- New step between the agreed plan and the build ("Writing acceptance tests"): the first reviewer writes black-box tests from the plan, in the plan's stack and the project's usual test place, without writing program code. Skipped for changes sized small, with no reviewer, or when this request already has them. The build is told the tests exist and must pass unchanged (a wrong one is argued in one line, for the code review); the code review checks they pass and weren't weakened. Test files count in the commit offer.
- Live, same request as the eleventh audit (Rust todo CLI): Grok wrote tests/cli.rs (52 s); ChatGPT built against it and reported that Grok's tests didn't compile (a missing `PermissionsExt` import) and left them untouched; Grok's review raised it; the fix added the import, with the reason, and two more cases. 13 integration tests pass (the eleventh audit had 3). 147 s in all (66 s before): more time, much more coverage, and tests from a model that didn't write the code.
- Found: a reviewer edge check run in the project root left a todos.json behind → #67.
- Tested: tests reach the build prompt, files exclude notes, a new request starts without them; 58 pass; app launches.
- Next: twelfth audit (#37, #65, #66 since the eleventh), then #60.

### 2026-12-11 — #65 keep the reviewer's checks as tests
- After an approval, the scripts a reviewer ran that passed (real scripts: several steps, a pipe or a here-document; not the project's own check, not `ls`/`cat`/`git` and the like) are offered on a card: "Keep Grok's 3 checks as tests". One click sends the driver a request with the scripts, to write them as tests in the project's own style; it goes through the normal flow (sized small, so quick).
- Run labels now say when a command failed ("Ran `x` (exit 1)"), so only passing checks are offered.
- Live: the todo CLI from the eleventh audit, with Grok's three review scripts: the driver added two integration tests and skipped the one the existing tests already covered (3 → 5 tests, all pass); Grok approved after running them. 29 s.
- Tested: picking keepable checks; the request text; 57 pass; app launches. The card isn't seen on screen yet.
- Next: #66 a reviewer writes acceptance tests before the build.

### 2026-12-11 — #37 tokens and cost per step
- Every streamed reply now reports its tokens in and out (OpenAI-style providers are asked for `stream_options.include_usage`; Anthropic's come from message_start/message_delta, cached input included). A reply's rounds (lookups) add up. Each step's line reads e.g. "Review · 22s · 14k tokens · $0.008". Cost shows only where the model list has prices (Together today); the others show tokens.
- Live: OpenAI, xAI, Gemini and Together all returned usage and none rejected the new option. Anthropic has no key here, so only its unit test covers it.
- Tested: usage parsing (Anthropic with cache, OpenAI-style final chunk), token/cost formats; 56 pass; app launches. Not seen on screen.
- Next: #65 keep a reviewer's passing edge checks as tests.

### 2026-12-11 — #59 models' commands can't write outside the project
- Every command a model runs (RUN, the checks, PROOFs) now runs under macOS `sandbox-exec`: it can read anything but write only inside the project, the per-user system temp folders, and the toolchains' caches (~/.cargo, ~/.rustup, ~/.npm, ~/.cache, ~/Library/Caches). Paths go in as profile parameters, never spliced in. A refused write gets a hint in the result: only inside the project; use $TMPDIR.
- Found while testing: zsh puts here-document temp files in TMPPREFIX (/tmp/zsh), not TMPDIR, so the sandbox broke heredocs; TMPPREFIX now points at the scratch folder too.
- Correction to #62: the Run button went through the same function, so it was also getting the project home for Godot. Brett's Run now runs plainly: no sandbox, real home, normal TMPDIR.
- Checked: cargo build/test and the Godot flow test pass inside the sandbox; writes to /tmp and ~ are refused; a full review→fix flow ran normally.
- Tested: outside write refused + hint, inside write works, heredocs work; live multi-line script; 54 pass; app launches.
- Next: #37 cost per step (token counts from each provider).

### 2026-12-11 — eleventh audit (Rust todo CLI from scratch)
- 66 s from an empty folder to a working, tested CLI; Grok ran three edge scripts before approving. Close to Claude Code / Codex on time now. Gaps: the reviewer's checks are discarded (#65); tests come from the same model as the code (#66).
- Next: #59 commands writing outside the project.

### 2026-12-11 — #64 each PROOF is seen to fail first
- When a code review contains PROOF scripts, the app runs them right away on the code as reviewed (same permission rules as RUN) and gives the results back to the reviewer, who then gives its final review: a PROOF that passed proves nothing and is dropped or rewritten. Only the final review's PROOFs are rerun after the fix (earlier rounds are kept for display only).
- Live, median project: PROOF exit 1 at review (red), exit 0 after ChatGPT's fix (green); the CLI prints 3.0 / 3.0. Review 17 s, fix 14 s, 31 s in all.
- Tested: 54 pass; app launches.
- Next: eleventh audit (#61, #62, #63, #64 since the tenth).

### 2026-12-11 — #63 reviewers prove bugs (PROOF scripts)
- A code reviewer raising a bug it can show now adds `PROOF:` + a ```sh block that fails until the bug is fixed (one per bug, only that bug). When the fix turn finishes, the app runs every PROOF from that review round (same permission rules as RUN); results go back to the driver once, who fixes what still fails or says in one line why a PROOF is wrong.
- Live (planted median bug, harness started at the review with the new BUILT_AS mode):
  - First run: Grok's PROOF bundled the sort bug with a wrong "mode line" demand (from stale notes I'd left in the folder); after the fix the PROOF still failed, and the driver declined the wrong part with a reason. That led to "one PROOF per bug, only what was asked".
  - Also found: a loose header took `3.0` for a file name and saved a file called `3.0`. Fixed: a file extension must contain a letter.
  - Clean rerun: one focused PROOF; fix sorted the input; PROOF exit 0 after the fix; no stray files.
- Tested: PROOF parsing (bold, glued, ignores "DISPROOF:" and inline text); numbers aren't paths; 54 pass.
- Next: #64 run each PROOF right after the review to confirm it fails.

### 2026-12-11 — #62 Godot runs keep their saves inside the project
- Any command the models run that calls Godot (the check, their tests, their own scripts) now gets `HOME` set to `.consortium/home` in the project, so `user://` saves land there instead of the player's real save folder. HOME is set after the login profile loads, so PATH still comes from the real home; other commands are untouched. Screenshots do the same. The Run button keeps the real home, since that's real play.
- Checked: Godot reports its user folder under `.consortium/home` with HOME set; the platformer's flow test passes that way; the real save file wasn't touched.
- Tested: Godot commands get the project home, others keep the real one; 53 pass.
- Next: #63 a reviewer that blocks proves the bug with a failing test.

### 2026-12-11 — #61 speed: Grok was thinking at full effort every time
- Timed every turn of the tenth audit's task (double jump + best times in the Godot game): 960 s in all; Grok's code review alone was 782 s (all model time, 482 chars out), its critique 93 s; ChatGPT's turns 6–46 s.
- Cause: the effort setting was never sent to xAI, so Grok always ran at its own default. Probed `grok-4.7` on the same review: default 97 s, Low 23 s, Medium 65 s, High 124 s; xAI accepts low/medium/high. Now Grok gets its effort like the others (Max maps to "high" for xAI). The default effort is Medium.
- Rerun with Grok at Low: 203 s in all (critique 45 s, review 65 s). Grok still blocked with real edge cases and used the new script block and $TMPDIR on its own. Result passes the Godot check and its test.
- Found and fixed: Grok glued `RUN:` to the end of a sentence ("…a bad save file.RUN:"), so its script never ran and the request was read as its verdict. A trailing `RUN:`/`PLAY:` now opens the script; the sentence is kept.
- Tested: Grok takes an effort; glued keyword parses (and "RERUN:" doesn't); 53 pass.
- Next: #62 game tests writing outside the project.

### 2026-12-11 — #37 time per step
- Each model reply now records how long it took, from its start to its end, including its lookups and commands, and shows it after the step badge ("Review · 1m 42s"). Saved with the chat, so slow steps can be found later (#61). Cost per step isn't done: it needs token counts from each provider.
- Tested: duration format (8s, 2m 10s, 1h 4m); 52 pass; app launches. Not seen on screen yet.
- Next: #61 speed: measure the tenth audit's steps and cut the biggest wait.

### 2026-12-11 — tenth audit (changing the Godot game)
- Double jump and per-level best times added to the platformer in 663 s; Grok caught two real input bugs, fixed with tests; the DECISIONS fill worked in the flow (3 entries). Gaps: speed (#61, with #37 moved up) and tests writing to Godot's user data folder (#62). Idea: reviewers prove bugs with failing tests (#63). Couldn't use the real app: computer use needs a one-time setup on the Mac (under Waiting on Brett).
- Next: #37 time per step, the start of #61.

### 2026-12-11 — #57 missing DECISIONS block
- When the driver's response to a critique has no DECISIONS block and no QUESTION, the app asks the driver on the side, in the background, for just the block and records what comes back. The response in the chat is left as it is (a follow-up turn would have folded it away), and the flow doesn't wait.
- Live: the "clean up my downloads folder" request; the response again had no block; the side request returned two ADOPTED lines credited to Grok (numbered names on collisions; per-category counts). A second run died early in the harness and didn't recur on a rerun (Grok approved outright that time).
- Tested: detecting a missing block (on the raw reply, since the shown text hides the block); 51 pass; app launches.
- Next: tenth audit (three items since the ninth), then #60.

### 2026-12-11 — #58 multi-line RUN, #59 scratch folder, a better press
- **#58:** a bare `RUN:` (or `RUN: sh`) line followed by a code block runs the whole block as one script, like PLAY. A one-line command with a heredoc (`python3 - << 'PY'`) isn't run; the model is told to send a script block instead. The prompt shows the block form.
- **#59:** every command gets `TMPDIR` set to a fresh folder inside the project's `.consortium/tmp`, cleared when it ends, and models are told to stay inside the project and use $TMPDIR. `mktemp -d` now lands inside the project. Not enforced: a command can still name /tmp outright.
- **Press:** a review that announces twice without having looked at anything used to get "decide now with what you have", so Grok ticked "cargo test passes" without running it. Now, if the project has a check, the press hands it the exact line: "Reply now with exactly this line first: RUN: cargo test, then at most two more RUN lines."
- Live (Grok, snake review, 4 runs): run 1 (old press) approved having run nothing; run 2 nudged once, then ran tests (and `rm -rf /tmp/snake-review`: #59); run 3 (new press) ran `cargo test` plus two edge-case scripts, then approved; run 4 checked straight away (10 lookups) but my harness's 580 s limit cut it off before its verdict. Grok takes about 2 minutes a turn on this project.
- Tested: script blocks parse and strip, heredoc refusal, live multi-line Python script, scratch folder created and cleared, press text; 50 pass; app launches.
- Next: #57 missing DECISIONS block.

### 2026-12-11 — #52 ambiguous requests
- Plans now add `ASSUMING: <reading> (not <other reading>)` when a request could fairly be read two ways; reviewers check each against Brett's words and raise `Reads differently:`; the driver must turn an unresolved difference into the QUESTION for Brett (the existing question card).
- Live (plan and critique only, 3 requests): "add two numbers" → no ASSUMING, small. Durations → two ASSUMING lines (the example `1h 30m` over the literally shorter `1.5h`; whole non-negative ms); Grok agreed. "Clean up my downloads folder" → ASSUMING sort by type (not delete); Grok: "Reads differently… decluttering", stale files and duplicates. The driver merged the readings (sort, flag files 90+ days old, never delete, manifest and --undo), so no question was needed.
- Found: that response had no DECISIONS block, so nothing was recorded → #57.
- Tested: 47 pass. Live harness: NO_BUILD stops after the response and prints any question.
- Next: ninth audit (a Rust game, to test the new stack path), then #57.

### 2026-12-11 — #55 reviewers see Godot games
- Before a code review, a Godot project is run for 1.5 s of game time with `--write-movie` (silent, window placed off-screen, about 1.3 s of real time); the last frame becomes the screenshot that vision reviewers get, with a note that only the first moment is captured. Frames are deleted afterwards. Web pages work as before.
- Live: Grok, given the platformer's capture, said "The menu screenshot matches the boot screen" and planned edge cases. (Before this, with a wrong request text by mistake, Grok noticed the code didn't match the request.)
- Tested: last-frame pick and capture arguments; live capture leaves no frames; 47 pass; app launches.
- Next: #52 ambiguities (then #56 Rust game captures).

### 2026-12-11 — #54 Run native games
- ▶ Run already ran `cargo run` for Rust, but Godot used `godot --path .`, and there's no such command here, so Godot games never ran. It now uses the Godot app found in /Applications, and handles a project.godot one folder down (run and check both).
- Live: "2D platformer, two levels with goal flags, main menu, pause". The team chose Godot; the critique raised points; build 139 s; Grok blocked the first code review and the fix added tests; 220 s in all. The driver wrote its own headless flow test (tests/flow.gd). By hand: the error check is clean, its test prints "PASS: menu, pause/resume, respawn, both flags and completion", and running the game (frames captured with `--write-movie`) shows a tidy "Relay Ridge" main menu.
- Tested: new unit test for top-level and nested Godot projects; 46 pass; app launches.
- Next: #55 screenshots of native games for vision reviewers.

### 2026-12-11 — Brett's four points, and #51
**From Brett:** code ends up in the chat box; games keep coming out as web pages; DeepSeek says the folder is empty when it isn't; the chat jumps to the bottom while he reads.
- **Code in the chat:** the parser only took exact `FILE:`/`EDIT:` headers, so code under `**src/main.rs**`, `### game.gd`, `` `main.rs`: `` or ```` ```rust src/main.rs ```` stayed in the chat as text and wasn't saved. Builds and fixes now accept those too (reviews and plans stay strict, so a quoted snippet is never saved). Couldn't see Brett's chat (it isn't saved on disk), so this is the likeliest cause, not a confirmed one.
- **Stack:** the prompts never mentioned stacks. Now: pick what fits and say why; games in Rust (macroquad / Bevy) or Godot 4 + GDScript; HTML only when a browser is asked for. Godot is found in /Applications (4.7 here) and its check now really fails on script errors (Godot exits 0 even when a script doesn't parse; the check greps for errors). Live: "dodge asteroids" → Rust + macroquad; "platformer with three levels and menus" → Godot + GDScript.
- **DeepSeek "empty folder":** in a live test with lookups answered, DeepSeek V4.1 Flash listed the files correctly. Found a real bug that gives exactly that answer: `LIST: <project name>` or the full path looked for a subfolder of that name and returned "nothing there". Both now mean the project itself (for READ too), and a LIST of a missing folder shows the project's files instead of "nothing".
- **Scrolling:** the list was bottom-anchored and many steps snapped to the end. Now it only follows new replies while you're at the bottom; scrolling back down resumes; sending or opening a chat goes to the bottom.
- **#51 rubber stamps:** a planned build's bare approval (no checklist, nothing run or read) gets one push with RUN examples; a second one is labelled "Approved without running or reading anything". Live, Grok on the audit-8 library, 8 runs: 7 ran checks and ticked 4 promises unprompted; 1 stamped, then stalled announcing, which led to adding "nothing runs unless the line is in your reply" and a RUN example to both reminders (the 4 runs after that all checked).
- Tested: 45 pass (loose headers, at-bottom rule, lookup paths, bare approvals); app launches. The new scrolling hasn't been seen on screen.
- Next: #52 ambiguities, then #54 a Run button for native games.

### 2026-12-11 — #12 Stop halts everything, cleanly
- Found: Stop mid-build kept "whatever was written so far" by finishing the reply normally, so FILE blocks completed before Stop were saved (a half-done step on disk) and RUN/READ lines in it were still run.
- Now, while Stop finishes the replies it cut short, nothing is written and no lookups or commands run. The reply keeps its prose and says "Stopped before saving, so nothing from this reply was written (index.html, app.js)". Commands, plays, screenshots, queued turns and permission prompts were already cancelled; notes go back to the composer.
- The live status part of this item already existed (each reply's activity line: "Running…", "Reading…", "Writing x… N lines").
- Tested: a new test builds a real App (temporary data folder) and stops a Build reply holding a finished file, a cut-off file and a RUN line. Nothing is saved or run and the chat ends idle. With the fix switched off the test fails. 42 pass; app launches.
- Next: eighth audit (four items since the last), then #13 long tasks.

### 2026-12-11 — #11 large projects
- Projects whose code fits the 90 KB budget are sent whole, as before. Bigger ones now get, in full: files changed in this request first, then files named in the request, plan or reviews (path, file name or a distinctive stem), then the most recently changed. Every other file gets one outline line (size and top-level function/class names) instead of being silently dropped, with "READ any you need".
- Live: a 400 KB project (100 inventory modules plus a small pricing module with a SAVE15 bug, older than the rest). The request named no file. The plan, seeing pricing.py only as an outline line ("subtotal, apply_code, total"), named it; build and review then got it in full. Sized small, fixed with a regression test, approved; 39 s. By hand: SAVE15 on $100 → $85 + shipping; tests pass.
- Tested: unit test with 60 modules (changed and named files come first, outline names the functions, small projects unchanged); 41 pass; app launches.
- Next: #12, stop that halts everything cleanly.

### 2026-12-11 — v011 released
- Released **v011** (git commits and messages, Breaker, ASK, PLAY evidence, fresh browser, compact builds, the Grok fix). Universal binary, codesign OK, dmg VALID, version 11.
- Next: #11, context for large projects.

### 2026-12-11 — #50 real commit messages
- Build and Fix replies end with `COMMIT: <imperative subject, under 60 characters>` before NEXT. The app takes the line out of the reply and the commit offer uses it (the request, shortened, is the fallback).
- Live: asked to fix the audit's absolute-zero bug, the team sized it small, built and reviewed it in 76 s (Grok ran `-5 K C` itself); the driver wrote "COMMIT: Reject temperatures below absolute zero". By hand: −5 K, −300 C, −500 F rejected clearly; −273.15 C → 0 K still works. Committed with the helper; the log now reads "Reject temperatures below absolute zero".
- Tested: parse and strip the line; 40 pass.
- Next: release v011, then #11 context for large projects.

### 2026-12-11 — #49 a reviewer who tries to break it (and why Grok kept stalling)
- New review role **Breaker**, first in the rotation with two or more reviewers: boundary, empty, huge, wrong-type and impossible values, odd click orders; it must actually RUN or PLAY at least three and report the exact inputs that misbehave. A lone reviewer of a planned build is asked to try at least two such cases too.
- **Found the cause of Grok's "I'll check…" replies** (#18/#45): its hidden reasoning ends with "Running all edge-case checks in a single zsh command": it thinks it has a native tool and "calls" it, so its reply has only the announcement (stream ends with finish_reason "stop"). Fix: the lookup instructions now say these lines are the only tools, with no function calls or runner of its own, and nothing runs unless the line is in the reply. Before: about half of Grok's reviews stalled. After, 4 runs: 3 ran edge cases at once, 1 after one nudge.
- Live (Grok, lone reviewer, the audit-7 converter, 4 runs): 2 found real bugs nobody had raised: 0 K → C prints −273.1 instead of −273.2 (float rounding), and `nan` / `inf` are accepted. None tried a negative kelvin; edge-case hunting varies run to run.
- Added `CONSORTIUM_DEBUG_STREAM=1` (or `=reasoning`) to print how OpenAI-style streams end and their hidden reasoning, for diagnosing odd replies.
- Tested: role rotation, overrides, lone-reviewer note; 39 pass; app launches.
- Next: #50, real commit messages.

### 2026-12-11 — Seventh audit
- Python unit converter from scratch in a git project: 167 s, approved with 8 ✓ promises; 16 hand inputs all right except temperatures below absolute zero, which nobody caught. Committed with the app's helper cleanly. Details in AUDIT.md.
- New gaps: #49 (a reviewer who tries to break it), #50 (real commit messages).
- Next: #49.

### 2026-12-11 — #48 git for new projects
- Picking an **empty** folder for a Code mode project starts a git repository there (a new project has nothing to lose). An existing folder that isn't in any repository gets a "Track changes with git" button in the Files tab; a folder inside someone else's repository is left alone.
- In a git project the Files tab marks files changed since the last commit with a dot, and says "no commits yet" until the first one.
- Tested in real temporary repos: init refuses inside another repo; the changed list follows edits and new files, and skips `.consortium/`. 39 pass; app launches. Not seen on screen.
- Next: seventh audit (due: #46, #47, #19, #10, #48 since the last).

### 2026-12-11 — #10 commit approved builds
- When reviewers approve a build in a project that's a git repository, a card offers **Commit to git: "<the request>"** with the files the team wrote since your last message. One click commits exactly those files (your own changes and anything already staged stay out), never pushes. `.consortium/` is added to the repo's local exclude list so it never shows as a change. A new message or "Not now" drops the offer.
- The Files tab lists the five latest commits under the files.
- Tested: in real temporary repos, only the team's file is committed, the human's file stays uncommitted, unsafe paths are skipped, the log reads back; the offer collects the right files and shortens the message. 39 pass; app launches. Not seen on screen.
- Next: #48 (git for new projects).

### 2026-12-11 — #19 compact streaming builds
- While a Build or Fix reply streams, each finished file shows as "✓ Wrote `index.html` (40 lines)" or "✓ Edited `app.js`", and the one in progress as "Writing `style.css`… 12 lines so far". The prose around them streams as before; lookup lines are hidden. When the reply finishes, the usual written-files list takes over.
- Closed #9: the notes files from #31 (PLAN, PROGRESS, PROJECT) cover it.
- Tested: unit test for complete, edit, in-progress and header-only blocks; 37 pass; app launches. Not seen on screen.
- Next: #10, git commits per milestone.

### 2026-12-11 — #47 reviewers see the driver's browser checks
- Each reply's PLAY scripts and reports are kept; the code review of a build gets that build's latest two (script plus log) next to the command results, framed as the driver's own check: build on it, or challenge it.
- Live: given a misleading driver check (it set localStorage by hand under the wrong key and logged "Persistence works"), Grok spotted it at once: "used the wrong storage key and logged a hardcoded success line". It then only announced twice and, when pressed, approved; the code itself was right.
- Tested: unit test for the evidence text; 36 pass; app launches.
- Next: #19, show streamed file blocks compactly.

### 2026-12-11 — #46 fresh browser per run
- Each PLAY and screenshot gets its own empty browser profile under `.consortium/browsers/`, deleted after the run; the old shared profile is removed. Checked: a script that saves to localStorage, run twice, finds nothing saved both times, and no profiles are left behind.
- Next: #47, reviewers see the driver's PLAY results.

### 2026-12-11 — Sixth audit
- Best score added to the existing memory game in 145 s; the driver tested it itself with PLAY; Grok approved with 5 ✓ promises; three hand-played games behaved exactly right. Details in AUDIT.md.
- Fixed on the way: PLAY's page-time limit 15 s → 60 s, with a cut-off reported; the full-flow harness now handles PLAY, ASK and the nudges, and splits IDEA lines before checking approval.
- New gaps: #46 (fresh browser profile per run), #47 (reviewers see the driver's PLAY results).
- Next: #46.

### 2026-12-11 — #45 reviews with no verdict
- A review that only announces ("I'll check the plan…") gets the reminder; if it still only announces, one last push: "no more looking, decide now" with the four allowed answers. If even that gives no verdict, the reply is shown as "No verdict: … doesn't count" and is treated like a failed reply: not problems for the driver, not an approval, not in the scores.
- The announcement check also catches "I'm checking…", "…still need a look".
- Live (Grok, ask1 project, twice): after the reminder Grok did look things up both times; in run 2 the push got a real verdict ([APPROVE]; it missed the 900→2500 ms change, a model-quality miss, not a flow one). Run 1 ended "I'm checking…", which the widened check now catches.
- Tested: 35 pass; app launches.
- Next: sixth audit (due after #41–#43, #45).

### 2026-12-11 — #43 reviewers can ask the driver
- In plan and code reviews, a reviewer can answer with one line, `ASK: <question>`, instead of guessing or telling the driver to "verify" something. The app sends the driver a short side request (same context, no files or lookups, 1–3 sentences) and returns the answer to the reviewer, who then decides. One question per round; shown in the chat as "asked ChatGPT: … — answer".
- Placement mattered: as a separate note, neither model used it (ChatGPT wrote "verify the 2,500 ms delay"). Written into the review instruction as a fourth way to answer, ChatGPT asked "What was the mismatch timeout before the tidy-up?"; the driver admitted it couldn't vouch for "no behaviour change", and the review asked to restore the old value.
- Grok didn't ask: it announced "I'll read the plan…" and stopped, even after the nudge. Logged as #45.
- Tested: unit tests for parsing, the note and the answer request; 35 pass. App launches.
- Next: #45 (Grok's no-verdict reviews), then audit (due after #41–#43).

### 2026-12-11 — v010 released
- Released **v010** (roles, mid-step notes, plan promises, PLAY). Universal binary, codesign OK, dmg VALID, version 10.
- Next: #43.

### 2026-12-11 — #42 click through the page (and #18)
- On web projects any model can write `PLAY:` plus a ```js block. The app runs it in headless Chrome on a throwaway copy of the page (in `.consortium/play/`, deleted after; a `<base>` points at the project, so nothing is copied or written back), with helpers click / type / key / wait / text / $ / $$ / log and fast timers. It returns the log, page errors and the page's text afterwards. No OK needed: it only reads the project. Runs before any RUN commands of the same reply; Stop cancels it.
- `wait()` is awaited automatically: Grok's first script forgot, so its "after the timeout" check ran before the timeout fired.
- file:// URLs are now escaped (spaces in "Consortium Workspace" would have broken screenshots too).
- #18: a short reply that only says "I'll check…" and asks for nothing gets one reminder with an example of the exact form.
- Live, on the game with a planted bug (mismatched cards never flip back): asked to try it in the browser, ChatGPT and Grok each wrote a script, saw the cards stay up and the next click ignored, and blocked with that evidence. Without the request, ChatGPT found it by reading and Grok only announced it would check (now nudged).
- Tested: unit tests for the page harness, report parsing, PLAY parsing and stripping, auto-await, file URLs, the announce check; 34 pass. App launches.
- Not yet checked on screen.
- Next: #43, reviewers can ask the driver a question.

### 2026-12-11 — #41 hold the build to the plan
- After a planned (not quick) build, the code review starts with one line per plan promise: `✓ promise` or `✗ promise — what's missing`. Any ✗ counts as a problem: the reply is never taken as an approval, so the Fix step gets it.
- An approval with a checklist shows as "signs off — all N plan promises kept", with Show list.
- Fixed on the way: a `[BLOCK]` that comes after the checklist (rather than first) was missed and treated as an ordinary review. Now caught, keeping any ✗ lines with the reasons.
- Live (Grok on the audit-5 game with its real plan): 8 ✓ lines, specific and correct, then [APPROVE] plus an idea. On the first try it also blocked a stray `play.html` that my own test harness had left loading a script from outside the project, which was right.
- Tested: unit tests for the checklist, approval with ✗, late block, idea + approval; 31 pass. App launches without a panic.
- Not yet checked on screen.
- Next: #42, reviewers click through the page.

### 2026-12-11 — Fifth audit
- Memory-matching game from scratch, ChatGPT driving, Grok reviewing: 169 s, approved, played through by hand in headless Chrome (mismatch flip-back, win message, timer stop, New game all work; 3/3 tests). Details in AUDIT.md.
- New gaps: #41 (check the result against PLAN.md promises), #42 (reviewers click through the page), #43 (reviewers can ask the driver a question), #44 (Brett's taste file). Marked #15 done (covered by #39).
- Next: #41.

### 2026-12-11 — #40 steer while a step runs
- While the team works in Code mode, the message box stays open: Enter (or **Add note**) queues a note, shown above the box as "Queued" with × to take it back. The model working sees it at its next round ("The human sent this while you were working…"), or the next model to start a turn does. Delivered notes join the chat as your messages, in the right place.
- A note that arrives after the team finished goes back into the message box with a notice; Stop does the same for unseen notes. Mid-step notes never break the step's flow (they're inserted before the reply that saw them).
- Live: ChatGPT building "Hello + red button", with "make the button blue, heading Hello Brett" delivered after its first lookup round → it built "Hello Brett" with a blue (#1455c0) button.
- Tested: unit test for the note text; 30 pass.
- Not yet checked on screen.
- Next: audit (due: #38, #39, #40 since the last).

### 2026-12-11 — #39 reviewer roles
- With two or more reviewers, each gets a focus: Correctness, Experience, Tests, Security (handed out in that order; a lone reviewer stays All-round). Plan and code reviews tell each reviewer its focus and who covers the rest, so they go deep instead of repeating each other, while still raising anything serious.
- The Team section in the Decisions tab has a "Review focus" picker per reviewer; roles the human sets are skipped in the rotation for the others.
- Live: on the shop project, ChatGPT (Correctness) approved; Grok (Experience) found that a successful FREESHIP looks like a failed code (Discount $0.00, Shipping $0.00, no "free" label) and pitched a Clear button. Different angles, both useful.
- Tested: unit test for assignment, overrides and the prompt note; 29 pass.
- Not yet checked on screen.
- Next: #40, steer while a step runs.

### 2026-12-11 — v009 released
- Released **v009** (scoreboard, visual check). Universal binary, codesign OK, dmg VALID, version 9. Latest release.
- Next: #39, reviewer roles.

### 2026-12-11 — #38 visual check
- After a web project is built or fixed, the app takes a headless screenshot of the page (Chrome, Chromium, Brave or Edge, with a browser profile of its own inside `.consortium/`, 30 s limit) before the code review. Reviewers whose model can see images get it attached with a note to check it with their own eyes. The screenshot shows under the reply that built it ("What the page looks like"); click to enlarge.
- Skipped quietly when the project isn't a web page, no browser is installed, or no one on the team can see images. Stop cancels it.
- Live: on the shop page with the total made white-on-white, Grok reported "the page shows 'Total: $'", unreadable, and named the CSS rule. A real headless screenshot of the audit shop rendered correctly, with its script run.
- Tested: unit test for the browser command; 28 pass.
- Next: release v009, then #39, reviewer roles.

### 2026-12-11 — Audit (fourth)
- Live run on a multi-file JS shop (discount codes): correct by hand, tests pass, review caught two real bugs pre-code. See AUDIT.md.
- Added #38 (visual check by a vision reviewer), #39 (reviewer roles), #40 (steer mid-step).
- Next: #38, the visual check: it's the biggest gap for web projects and something only a multi-model team can do well.

### 2026-12-11 — #35 scoreboard and suggested driver
- The Decisions tab now opens with a **Team** section once anything has been built: per model, builds approved first time, blocks received, times it needed help, times it took over, catches made in review, and ideas taken, plus a 0–100 rating for builders. Worked out from the chat itself (undone and failed replies don't count), so it's always current.
- When another model has a clearly better record (at least 2 build steps each and a 25-point lead), it suggests "Let X drive" with a button.
- Tested: unit tests for the scores and the suggestion on synthetic chats; app launches cleanly. 27 pass.
- Not yet checked on screen.
- Next: audit (due: 4 items since the last).

### 2026-12-11 — v008 released
- Released **v008** (reviewer takes over; the Grok no-code fix). Universal binary, codesign OK, dmg VALID, version 8. Latest release.
- Next: #35, a scoreboard and suggested driver.

### 2026-12-11 — #34 a reviewer takes the wheel
- When the driver's Build or Fix reply ends with a failing command, the first reviewer gets one turn to fix it, with fresh eyes, the code and the failing output. The header says "Taking over". The driver then reviews that fix (the rescuer doesn't review its own work). One rescue per build step.
- Found while testing: Grok answered every writing turn with a one-sentence diagnosis and no code, even as the driver (it can write file blocks when asked plainly). The cause was the request ending on test output, so it answered that. **Writing turns now end with the instruction to send FILE/EDIT blocks.** After that Grok fixed the bug 3/3 times on the first try. This likely also helps whichever model drives.
- Also: a writing turn that describes a change but sends no files gets one automatic reminder (part of #18). Reviewers' role text says they write code when handed the wheel.
- Live: a pricing module whose cache ignores quantity (test fails); Grok took over, found it, fixed it, test passes (3/3). ChatGPT as rescuer also passed. The quick-fix flow still works (33 s).
- Next: #35, a scoreboard and suggested driver.

### 2026-12-11 — v007 released
- Released **v007** (Run button, code-aware planning, quick path). Universal binary, codesign OK, dmg VALID, version 7. Latest release.
- Next: #34, a reviewer takes the wheel when the driver is stuck.

### 2026-12-11 — #33 quick path for small changes
- The driver starts each plan with `SIZE: small` or `SIZE: large`. Small changes (a few lines, one or two files, no design choices) skip the plan review and go straight to building; the code review still runs, told to look closely but answer briefly. The header says "Quick fix". Small changes only add a PROGRESS note instead of rewriting all the notes.
- Live: the to-do off-by-one went plan (4 s, sized small) → build with its own 5-case check (19 s) → Grok's code review → done in **39 s**, down from ~145 s. The fix works by hand.
- Tested: unit test for SIZE parsing. 25 pass.
- Next: #34, a reviewer takes the wheel when the driver is stuck.

### 2026-12-11 — #32 planning sees the code
- Planning and plan review now get the project's code (same snapshot and budget as building, plus the notes), and the driver is told to name real functions and READ anything missing first. Empty projects say so.
- Live: on a to-do CLI whose bug is in a function I renamed to `mark()` (so it can't be guessed), the plan named `mark()`, explained the off-by-one against `render()`, and added a `done 0` edge case. In 3 s.
- Next: #33, a faster path for small changes.

### 2026-12-11 — Audit (third)
- Live run on an existing Python project (fix a bug, add due dates). Works end to end; checked by hand. See AUDIT.md.
- Added #32–#37. Biggest gaps: small changes are slow (#33), and planning doesn't read the code (#32).
- Next: #32, let planning see the code.

### 2026-12-11 — #29 Run button
- The project panel has a **▶ Run** button; its tooltip says what it will do. Web pages open in the default browser (index.html, public/, src/, web/, or any .html). Other projects start in the Terminal tab with live output: `npm run dev` / `npm start` (installing first if node_modules is missing), `cargo run`, `godot --path .`, `go run .`, `python3 main.py`/`app.py`/`game.py`.
- Human runs have no time limit (dev servers keep going), run in their own process group, and become **■ Stop** while running. Running again replaces the last run. They're separate from the chat's Stop, so stopping the models doesn't kill your server.
- Only pages inside the project folder are opened (no symlinks out).
- Tested: unit test for detection across project types; app launches cleanly. 24 tests pass.
- Not yet checked on screen.
- Next: audit (due: 6 items since the last one).

### 2026-12-11 — v006 released
- Released **v006** (ideas, shared notes, earlier rounds, the RUN: fix). Universal binary, codesign OK, dmg VALID, version 6. Latest release.
- Next: #29, a Run button.

### 2026-12-11 — #31 shared notes in the project (Brett's request)
- Each Code mode project now has a `notes/` folder the team works from:
  - `PLAN.md`: the agreed plan as a checklist; the driver ticks off milestones.
  - `PROGRESS.md`: a dated entry per build or fix step: what was done, whether the check passed, what's next.
  - `PROJECT.md`: how to run and test, layout, conventions.
  - `DECISIONS.md` and `IDEAS.md`: written by the app from the chat's decisions and ideas, so they're always accurate.
- Every model sees the notes at every Code mode step (up to ~16 KB; long notes keep their newest end), and is told they outrank older chat. Reviewers check the work against PLAN.md and flag stale notes. The code snapshot leaves notes out to avoid sending them twice.
- Live: ChatGPT built a snake game and wrote all three notes in the same reply (PLAN with every milestone ticked, a dated PROGRESS entry with the test result, a PROJECT.md with run/test steps and conventions). Grok approved. Tests passed.
- Bug found and fixed: the driver's "Run: open index.html in a browser" advice was taken as a command (it failed harmlessly). Only capitalised `RUN:`/`READ:`/`SEARCH:`/`LIST:` lines count now, and the driver is told to give run instructions in plain words.
- Tested: unit tests for reading/writing notes, ordering, snapshot exclusion, and advice not being a command. 23 pass.
- Next: release v006, then #29, a Run button.

### 2026-12-11 — #30 ideas: building together (Brett's request)
- Reviewers can now pitch **one idea per round** (a feature, a better approach, polish), as an `IDEA:` line, even alongside an approval. They see the ideas already on the list, so they don't repeat them. Ideas never count as problems, so they don't trigger fix rounds or blocks.
- The driver sees up to 3 waiting ideas when it plans, answers, builds or fixes, and decides each: `now` (logged as an Adopted decision, credited to the reviewer), `later` (comes back at the next plan) or `no` with a reason.
- In the chat, a pitched idea shows under the reviewer's message with its status. The Decisions tab lists all ideas, with **Build next** (puts it in the message box for you to send) and **×** (drop it).
- Tested: unit tests for parsing pitches and verdicts. Live: Grok approved a snake-game plan and pitched "wait for the first arrow key before the snake moves"; ChatGPT took it (`IDEA 1: now`) and folded it into the plan.
- Not yet checked on screen.
- Next: #29, a Run button for the project.

### 2026-12-11 — #26 earlier rounds stay visible
- When a reply looks something up and carries on, what it said before (minus file blocks and lookup lines) now stays above its latest text, in a muted column, folded to ~280 characters with "Show more". Models still only see the final text.
- Decision logged: Gemini stays off (Brett, 2026-12-11).
- Tested: unit test for removing lookup lines (code fences kept). Builds; 20 tests pass. Pushed as cddbfc8.
- Not yet checked on screen.
- Next: #29, a Run button for the project.

### 2026-12-11 — v005 released
- Brett OK'd committing, pushing and releasing on my own judgment.
- Released **v005** (commit 0685a8f): universal binary, codesign OK, dmg VALID, version 5. It's the latest release, so the in-app updater will offer it.
- Next: #26, keep every round of a reply visible.

### 2026-12-11 — #27 show what a pending reply is doing
- Pending replies now say what they're doing: Thinking, Writing, Running `cmd`, or Waiting for your OK. Elapsed time appears after 5 s ("Running node --test · 12s", "· 2m 15s").
- In Code mode the header's Live pill names the step: Planning, Reviewing the plan, Settling the plan, Building, Reviewing the code, Fixing.
- Tested: unit test for the labels and time format. Builds.
- Not yet checked on screen.
- Next: #26, keep every round of a reply's text visible.

### 2026-12-11 — #8 reviewers can block
- Code review now has three answers: approve, numbered points to fix, or `[BLOCK]` with reasons for code that doesn't run, breaks what worked, is unsafe or ignores the plan. Blocks show a red "Blocks" badge.
- Blocked code is fixed and then reviewed again, up to 2 fix rounds. If it's still blocked, the loop stops and a card shows who blocks and why, with **Fix again**, **Keep it anyway** (logged as a decision) and **Undo this step**. Typing a new message also clears it.
- Tested: unit test for parsing blocks. Live: Grok reviewed deliberately broken code (syntax error, wrong script path, no game loop, module not loaded as a module) and blocked it, naming all four problems. Earlier audit runs show good code still gets approved.
- Not yet checked on screen: badge and card.
- Next: #27, show elapsed time and what a pending reply is doing.

### 2026-12-11 — Audit (second)
- Ran the whole pipeline live on a new snake-game project (ChatGPT driving, Grok reviewing): see AUDIT.md. Works end to end: review improved the plan, the build passed its own tests, review approved.
- Fixed on the spot: projects using Node's built-in test runner (`*.test.js`) are now checked with `node --test` (#28).
- Added #26, #27, #29.
- Next: #8, reviewers can block a change.

### 2026-12-11 — #7 diffs
- Each saved file in the chat now shows `new`, `+N` and `−N`. Clicking it opens a diff in the side panel: green added lines, red removed lines, unchanged runs folded to 3 lines of context, with "Open file" to see the whole file.
- How: every write also keeps the version it wrote (`.consortium/history/<stamp>/after/…`), so a step's diff stays correct even after later steps change the file. When one reply writes a file several times (edit, test, fix), the chat shows original → final.
- Older replies, from before this change, open the file instead.
- Tested: unit tests for the diff (change, insert, delete, new file, identical, folding) and for recorded counts and diffs on real writes.
- Not yet checked on screen.
- Next: audit (due: 4 items since the last one), then #8 reviewers can block.

### 2026-12-11 — #22 streaming command output
- Command output now streams into the Terminal tab as it arrives (stdout and stderr together, in order). The model still gets the final output in one piece (last 12 KB).
- Fixed: Stop and the 3-minute timeout used to kill only the shell, so a test runner or background process it started could keep running. Each command now runs in its own process group, and the whole group is killed.
- Tested: unit tests that output arrives in pieces while the command runs, and that a background child process doesn't outlive Stop.
- Not yet checked on screen.
- Next: #7, a readable diff for every change.

### 2026-12-11 — #20 safe default commands, #21 visible rules
- Commands that only read or syntax-check run without asking: ls, cat, head, tail, wc, pwd, file, stat, grep, rg, find (without -exec/-delete/-ok), node --check, python3 -m py_compile, git status/diff/log/show. Never when compound (`;`, `&&`, `|`, redirects, `$(…)`), and never with an absolute path, `~`, `..` or `$` in the arguments, so an auto-allowed `cat` can't read files outside the project (like the app's own settings file with the API keys). Tests and builds still ask once, since they run project code.
- Also fixed: READ followed symlinks out of the project. It now refuses any path whose real location is outside the folder.
- The Terminal tab now shows the "Always allowed here" rules, each with an × to remove it.
- Tested: unit tests for safe vs unsafe commands (including `cat ~/…`, `cat /etc/hosts`, `ls ../..`, `grep … $HOME`, `find -delete`, redirects and `&&`).
- Not yet checked on screen: the rules row in the Terminal tab.
- Next: #22, stream command output into the Terminal tab line by line.

### 2026-12-11 — #6 checkpoints and undo
- Every file a reply writes is recorded on that reply: its path and where the earlier version was backed up (or that the reply created it). Backups now go to a unique `.consortium/history/<time>-<id>/` folder per write, so two writes in the same second can't clobber each other.
- **Undo** on a reply's "Saved N files" card rolls back that reply and every later one, newest first: earlier versions come back and files the steps created are removed. The current versions are backed up to a `…-before-undo` folder first, so an undo can be recovered by hand. Undone replies show "Undone", and a note in the chat tells the models the files went back.
- Tested: unit test writing over two steps (an overwrite and a new file), undoing both, checking the original content is back, the new file is gone and the pre-undo backup exists.
- Not yet checked on screen: the Undo button.
- Next: #20, a safe default allow-list so read-only checks don't need a click, with rules visible and removable (#21).

### 2026-12-11 — #5 run and verify, audit
- **#5 Run and verify:** the app detects each project's check (cargo test, npm test / npm run build, go test, python3 -m unittest, godot --headless, or `node --check` on every JS file). Build and Fix prompts tell the driver to RUN it after writing files, fix failures and re-run, at most 3 tries, and say whether it passed. Code reviewers now see the latest 3 command results and may READ or RUN themselves.
  - Fixed along the way: two replies asking to run commands at the same time used to overwrite each other (the first got stuck). Requests now queue per chat, and an "Always allow" also releases other waiting requests it covers.
  - Tested: unit test for check detection (empty, JS, Python, npm, Cargo). Live: asked ChatGPT only to "add a median function"; it also fixed the hidden average() bug, ran the tests itself and reported all 4 passing, in one reply.
- **Audit** (see AUDIT.md): added #20–#24.
- Not yet checked on screen: permission card, Terminal tab.
- Next: #6 checkpoints and undo.

### 2026-12-11 — #2 edits, #3 lookups, #4 commands
- **#2 Edits:** the driver can send `EDIT:` blocks with SEARCH/REPLACE pairs instead of whole files. Exact match first, then a whitespace-tolerant line match; a SEARCH that's missing or appears twice is refused and reported back. All or nothing per file; backups as before.
  - Tested: unit tests (exact, whitespace-tolerant, ambiguous, missing, several pairs, edit on a missing file). Live: ChatGPT added pause-on-P to the game with one EDIT block (2 KB reply vs a 4.5 KB file).
- **#3 Lookups:** any Code mode reply can ask `READ:`, `SEARCH:` or `LIST:`; the app answers and the same reply carries on (up to 8 rounds). The chat shows what it looked at ("Read index.html").
  - Tested: unit tests for parsing (ignores lines inside code blocks) and for each lookup. Live: Grok read index.html, then wrote a plan naming the real functions. On one run Grok said it would look but didn't ask (roadmap #18).
- **#4 Commands:** `RUN:` asks to run a shell command in the project folder. The human gets an Allow once / Always allow / Don't run card. "Always allow" saves a rule per chat ("cargo test"); compound commands and risky ones (rm, sudo, curl, git push, …) are always asked about. 3-minute timeout, last 12 KB of output kept. A new Terminal tab in the side panel shows every command and its output. Stop ends running commands.
  - Files written in the same reply are saved *before* lookups run, so a reply can edit and then re-run the tests.
  - Tested: unit tests for allow rules and the runner. Live: ChatGPT ran failing Python tests, read the code, fixed it with an edit, re-ran the tests (pass) and finished, all in one reply.
- Not yet checked on screen: the permission card and Terminal tab layout.
- Next: #5, wire the run-and-verify loop into Build: after the code review/fix, the driver runs the project's tests or build itself.

### 2026-12-11 — Loop started
- Set up `docs/code-mode/` (ROADMAP, PLAN, PROGRESS, DECISIONS, AUDIT).
- Roadmap #1 (driver writes files, code review, fixes) was finished before the loop started: live-tested with ChatGPT building a small game and Grok reviewing it.
- Next: #2 search/replace edits.
