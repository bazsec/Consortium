# Code mode roadmap

The living gap list against Codex and Claude Code. It is never finished: when
fewer than 5 items are open, run an audit and add more.

Status: todo / doing / done. Each item has a one-line test for "done".

## Core concept: the best ideas win (set by Brett, 2026-12-11)

Different models have different strengths; Consortium exists so the best idea wins, whichever model had it. Reviewing for bugs serves this, but isn't the point. These come first.

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 74 | Competing plans: for a new project or big feature, every model plans blind, then each scores the others' plans (never its own) | todo | Brett sees the plans side by side with scores and picks one or merges parts, and the build follows that choice |
| 75 | Learned strengths: record whose plans were chosen and whose objections proved right (PROOF red then green), per kind of task | todo | Roles (driver, reviewer kinds) are suggested from the record for games, UI, data, debugging and so on |
| 76 | Protect the outlier: a distinctive idea that was outvoted still reaches Brett | todo | Outvoted but distinctive proposals are shown with one line each and can be built next |

## P0

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 1 | Driver writes real files into the project folder (build → code review → fix) | done | A build reply's files land in the folder and reviewers see the code (v005 candidate) |
| 2 | Search/replace edits instead of rewriting whole files | done | The driver can change 3 lines of a 500-line file with an EDIT block, and a failed match is reported back instead of corrupting the file |
| 3 | Driver can read and search files on demand (READ / SEARCH / LIST) | done | The driver asks for a file it hasn't seen, the app answers, and the driver continues in the same step |
| 4 | Run commands with permission (RUN) and a live output panel | done | The driver asks to run `cargo test`; the human sees an Allow once / Always allow / Deny card; output streams into a panel and goes back to the driver |
| 5 | Run-and-verify loop: build/test, read errors, fix automatically up to a limit | done | A deliberately broken project gets fixed without the human typing anything, within 3 attempts |
| 6 | Checkpoints and undo for every step | done | Each build/fix step can be rolled back from the chat with one click |

## P1

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 18 | A model that says it will look something up but doesn't (seen with Grok) gets nudged to actually ask | done | A reply that ends with "I'll look at…" and no lookup gets one automatic retry |
| 19 | Show streamed file blocks as a compact "Writing index.html…" instead of raw code | done | While a build streams, the chat shows file names and line counts, not pages of code |
| 7 | Readable diff view for every change | done | Each saved file shows +/− lines in the chat |
| 8 | Reviewers check the diff and test results, and can block | done | A reviewer's "block" stops the step and the reason is shown |
| 9 | The models keep PLAN.md and TODO.md in the user's project | done (#31 notes) | After a build, the project's TODO.md reflects what's done and what's next |
| 10 | Git integration: commit per milestone, diff since last commit | done (commit; diff since commit is #48) | A milestone ends with a commit the human approved |
| 11 | Context management for large projects (relevant files, summaries) | done | A 200-file project builds without hitting token limits |
| 51 | Rubber-stamp approvals: a full review can approve with no checklist and nothing run or read (eighth audit) | done | A bare approval of a planned build gets one push to check; a second bare one is marked unchecked |
| 53 | A driver's code in a format the parser misses stays in the chat and isn't saved (Brett: "writing all of the code in the chat box") | partly (loose headers accepted in builds; need Brett's chat to confirm the cause) |
| 54 | Run a native game from the app: a "Run" button that opens the Godot or Rust game window | done | One click runs `cargo run` or Godot on the project and shows its output |
| 55 | Reviewers with vision see web pages but not native games | done (Godot; Rust games not yet) | Godot games are captured with `--write-movie` and shown to vision reviewers like page screenshots |
| 57 | The driver's response sometimes leaves out the DECISIONS block, so adopted/kept points aren't recorded | done | A response with no block gets one reminder; the decisions list fills in |
| 58 | RUN is one line, so multi-line scripts (heredocs) silently lose their body (ninth audit: most of a 7-minute review) | done | `RUN:` followed by a ```sh block runs the whole script; a heredoc on one RUN line gets a clear error |
| 59 | Commands can write outside the project (ninth audit: copied to /tmp) | done (write sandbox) | Commands get a project scratch folder ($TMPDIR inside .consortium) and are told to stay in the project |
| 37 | No sense of time or cost per step | done (time, tokens; cost where prices are known) | Each step shows how long it took and roughly what it cost |
| 61 | Code mode is 3–5× slower than Claude Code or Codex (tenth audit: 11 minutes) | done (960 s → 203 s on the audit task) | Measure where time goes per step; cut the biggest (e.g. reviewer effort level, skipping the plan critique for medium changes, parallel reviewers) |
| 62 | Game tests write save files outside the project (Godot user://) | done | Tests are told to use a test-only save path; the Godot check runs with a project-local user data dir |
| 63 | A reviewer that finds a bug doesn't prove it | done | A blocking reviewer adds a failing test (red); the fix must make it pass (green) |
| 64 | A PROOF isn't confirmed to fail before the fix (reviewers skip running it) | done | The app runs each PROOF right after the review; one that already passes is flagged as not proving anything and isn't sent to the fix |
| 65 | A reviewer's passing edge checks are thrown away | done | After an approval, the scripts the reviewer ran that passed are offered to the driver, who turns the useful ones into tests |
| 66 | Tests are written by the same model that writes the code | done | For a new build, a reviewer writes acceptance tests from the plan first; the driver's build must pass them |
| 67 | A reviewer's checks can leave files in the project (seen: a todos.json in the root from an edge check) | done | Files a review's commands create that the build didn't write are noted and cleaned up after the review |
| 68 | One model's diagnosis of a bug goes unchecked | done | For a "broken, fix it" request, a reviewer names the cause on its own before seeing the plan; a different cause is raised before code changes |
| 69 | Bug fixes come without regression tests | done | Each fixed bug gets a test that fails on the old code (checked like a PROOF), even for small changes |
| 70 | A review round can run to ~30k characters (thirteenth audit) for a short final answer | done (bounded by the 8k-token review cap; not reproduced) | Find what it was (ROUNDS=1 logging); cut off a runaway round and press for the verdict |
| 71 | "Behaviour must not change" is checked only by tests | done | Differential check: old and new code run on a reviewer's generated inputs; any difference is shown |
| 72 | A small change can be approved without the reviewer running anything (fourteenth audit: 3 s bare approval) | done | Small changes get the same "check first" push: the check plus one edge case |
| 73 | New code isn't held to the project's own conventions (a traceback where the neighbour prints a message and exits 2) | done | The code review compares new code's errors and edges with the neighbouring code |
| 60 | A reviewer's IDEA that names a flaw is lost after approval | done | Offer it as a one-click follow-up fix |
| 56 | Rust games aren't captured for vision reviewers | done (macroquad; Bevy not yet) | A macroquad/Bevy window is captured (e.g. screencapture of its window) and shown like Godot's |
| 52 | Ambiguities the driver resolves alone (eighth audit: "shortest" vs the example) | done | When the plan states an interpretation, reviewers say if they'd read it differently; a split asks Brett one question |
| 12 | Live "what the agent is doing now" status and a Stop that halts everything | done | Stop mid-build leaves no half-written files and no running commands |
| 13 | Long tasks: milestone after milestone with pause/steer/approve | todo | "Keep building" runs until NEXT: nothing, pausing for approval between milestones |
| 14 | Robustness: provider failure, cut-off replies, rate limits, driver switch | todo | Killing the network mid-build recovers with a clear retry |

## Found in audit (2026-12-11)

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 20 | The first command of every new project always needs a click, even safe read-only checks | done | A sensible default allow-list (ls, cat, node --check, python3 -m py_compile, cargo check) is on, and shown/editable in the Terminal tab |
| 21 | Allow-rules can't be seen or removed | done | The Terminal tab lists "Always allowed" rules with a remove button |
| 22 | Long-running commands give no feedback until they finish | done | Command output streams into the Terminal tab line by line |
| 23 | Snapshot sends up to 90 KB of code on every build/review turn, even for tiny changes | partly (#11 picks what matters; small projects still sent whole) | Build/review turns send the changed files plus a file list; the rest is READ on demand |
| 24 | Reviewers in parallel each re-read the same files (cost) | todo | Lookups are cached per step and shared across reviewers |

## Asked for by Brett

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 30 | Reviewers suggest features and improvements, not just problems, without swamping the driver | done | Reviewers pitch at most one idea per round; the driver takes it now, saves it for later or declines; ideas are listed with their status |
| 31 | The team keeps shared .md notes in the project and reads them back every turn | done | notes/PLAN, PROGRESS, PROJECT kept by the driver; DECISIONS and IDEAS kept by the app; all models see them each turn |

## Found in audit (2026-12-11, second)

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 26 | A reply that looks things up across several rounds only shows its last round's text; earlier explanation disappears | done | All rounds' prose stays visible (earlier rounds collapsed) |
| 27 | Code review can take 2+ minutes with only a typing indicator | done | Each pending reply shows elapsed time and what it's doing (thinking / reading X / running Y) |
| 28 | `node:test` projects weren't detected, so the check fell back to a syntax check | done | Projects with *.test.js run `node --test` |
| 29 | The built game can't be opened from the app | done | A "Run" / "Open in browser" button for the project (index.html, npm start, cargo run) |

## P2

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 15 | Reviewers specialized by role (bugs, performance, game feel) | done (#39) | Each reviewer can be given a role in the header |
| 16 | Votes on risky changes; second opinion before destructive actions | todo | Deleting files needs a reviewer's agreement |
| 17 | Polish pass on every Code mode screen | todo | Screens checked visually in light and dark mode |
| 25 | Bake-off: two drivers build the same milestone; reviewers pick the better one | todo | One click runs two drivers side by side and the reviewers' pick is kept |

## Found in audit (2026-12-11, third)

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 32 | The plan is written without reading the code (planning gets only the file list) | done | For existing projects, planning and plan review see the notes plus the code (or the most relevant files when it's large), and the driver is told to READ before planning |
| 33 | A small fix gets the full plan → review → build → review ceremony (~2.5 min vs seconds in Claude Code) | done | The driver sizes the request; small ones skip plan review and go straight to build, with code review after |
| 34 | When the driver can't get the check passing in 3 tries, it just reports failure | done | A reviewer takes the wheel for one fix attempt (a different model sees it fresh) |
| 35 | The driver is picked by hand, with no record of who does well | done | A per-project scoreboard (builds approved first time, blocks, check passes) and a suggested driver |
| 36 | Hard parts get one model's attempt | todo | "Two drafts": two models write the same piece; tests and reviewers pick one |

## Found in audit (2026-12-11, fourth)

| # | Item | Status | Done when |
|---|------|--------|-----------|
| 38 | Nobody looks at the running page: web UIs are only checked by reading code | done | After a web build, the app takes a headless-browser screenshot and a vision-capable reviewer checks it against the request |
| 39 | Reviewers overlap: each looks for the same things | done | Optional reviewer roles (correctness, UX, tests, security), so each reviewer covers a different angle |
| 40 | You can't steer while a step runs (Claude Code takes a message mid-task) | done | A message sent while the driver works is queued and shown to it at its next round |
| 41 | Nobody checks the result against the plan's promises | done | The code review lists each PLAN.md checklist item as done / missing, and missing ones go to the fix |
| 42 | The visual check is a still picture; nobody clicks through the page | done | A reviewer can write a short click-through script (`PLAY:`) that runs in headless Chrome, and sees its log and an after-screenshot |
| 43 | A reviewer's question to the driver has nowhere to go mid-review | done | Reviewers can ask the driver one question (`ASK:`), answered before they decide |
| 44 | Every new project starts from nothing about Brett's taste | todo | A per-user STYLE.md (in Consortium settings) that every driver reads: preferred stacks, look, test habits |
| 45 | Grok as reviewer sometimes only announces ("I'll read the plan…") and never asks or decides, even after the nudge | done | Such a reply is retried once with a fresh, shorter request; if it still has no verdict, it's marked "no review" and doesn't count as points or approval |
| 46 | PLAY and screenshots share one browser profile, so saved data leaks between runs | done | Each run gets a fresh profile (deleted after), so every check starts like a first visit |
| 47 | Reviewers don't see the driver's PLAY results | done | The latest PLAY logs go to reviewers with the command results, so they can build on the driver's evidence or challenge it |
| 48 | New projects aren't git repos, so they never get the commit offer; no "changes since last commit" view | done | New projects can start with `git init` (a setting, on by default); the Files tab can show what changed since the last commit |
| 49 | Reviewers check against the plan, so nobody tries to break it (seventh audit: below-absolute-zero temperatures accepted) | done | A "Breaker" review role (and, for a lone reviewer, a short "try 3 hostile inputs" step): it RUNs or PLAYs edge cases and reports what broke |
| 50 | Commit messages are the request cut short | done | The driver ends a build with `COMMIT: <one-line summary>`; the offer uses it |

