# Decisions

## Text protocol for tools, not provider tool-calling
The driver asks for actions with plain-text blocks (`FILE:`, `EDIT:`, later `READ:`, `RUN:`) that the app parses.
- Why: Consortium mixes five providers (OpenAI, Anthropic, Gemini, xAI, Together) whose tool-calling formats and reliability differ, especially among open models on Together. One text protocol works the same for every model, and every model can be the driver.
- Rejected: native tool calling per provider. Better structure, but five formats to maintain and some Together models handle it poorly. Revisit if text parsing proves unreliable.

## Whole files are saved with a backup
Overwritten files are copied to `.consortium/history/<time>/` in the project first, and writes can't leave the project folder (no `..`, absolute paths, symlinks out, `.git`).
- Rejected: writing without backups (no undo), or asking before every write (too slow for building a game).

## One review round per build step
Build → code review → fix, then stop. "Keep building" starts the next milestone.
- Why: bounds cost and time per step; the human stays in control between milestones.

## Undo rewinds a step and everything after it
Undo on a reply restores files to how they were before that reply, undoing later replies too (newest first), like Claude Code's rewind.
- Why: undoing only a middle step while later steps changed the same files gives an inconsistent project.
- Safety: the files as they were just before the undo are backed up, so nothing is lost.
- Rejected: git-based undo for now. Many projects aren't git repos; git integration comes later (#10) and can sit on top.

## Command permissions are per chat, and some commands are never "always allowed"
"Always allow" saves a rule like `cargo test` (tool + subcommand) or `ls` (single tool) on the chat. Compound commands (`;`, `&&`, `|`, redirects, `$(…)`) and risky tools (rm, sudo, mv, curl, wget, ssh, kill, git push/reset/clean/checkout/rebase) are asked about every time.
- Rejected: a global allow-list (one project's trust shouldn't carry to another).

## A small built-in list of commands needs no permission
Read-only and syntax-check commands (ls, cat, grep, find without -exec/-delete, node --check, py_compile, git status/diff/log/show) run without asking, but only with arguments inside the project (no absolute paths, `~`, `..` or `$`) and never compound.
- Why: asking before every `ls` makes the models hesitant and the human click-tired; Claude Code allows read-only commands by default.
- Rejected: auto-allowing tests and builds. They run project code (build scripts, test bodies), so they still need one "Always allow".

## Gemini stays off (2026-12-11)
Brett's Gemini API key is on Google's free tier ("limit: 0" for the newest models), and AI Pro doesn't cover API use. Brett chose to leave Gemini switched off rather than add billing or a fallback. Code mode tests use ChatGPT, Grok and the others.

## Reviewers pitch ideas, the driver decides (2026-12-11)
Brett wants the non-driving models to help build, not just check. To keep it from swamping the driver: each reviewer gets at most one idea per round, sees the existing list, and ideas are separate from problems, so they never cause fix rounds. The driver decides each idea (now / later / no) in one line, and is asked about at most 3 at once. Ideas saved for later come back when the next round is planned. The human can promote any idea with Build next, or drop it.

## Shared notes live in notes/ (2026-12-11)
Brett wants the models to keep .md files they refer back to. They go in a visible `notes/` folder in the project (not the hidden `.consortium/`), so Brett can read and edit them too. The driver owns PLAN, PROGRESS and PROJECT, because it does the building. The app writes DECISIONS and IDEAS from its own records, so they can't drift from what was actually decided. Notes are re-read from disk every turn, so edits by Brett count right away.

## Small changes skip the plan review, never the code review (2026-12-11)
The audit showed a one-line fix taking ~2.5 minutes. The driver sizes each request itself (it has just read the code). Small ones skip only the plan review: a plan for a one-line fix rarely gains from review, but the code always gets a second model's look, so the safety net stays. If the driver sizes wrongly, the code review still catches it.

## A reviewer takes over once when the driver is stuck (2026-12-11)
A model that has failed 3 times tends to keep trying the same idea. A different model with the failing output often sees the cause at once. One handover per build step keeps it from ping-ponging; the driver reviews the rescuer's fix so the rescuer never approves its own code. "Stuck" is judged from the last command the driver's reply ran, which is usually its check.

## Writing turns end on the instruction (2026-12-11)
Long requests that end with code or test output invite a diagnosis instead of a change. Every writing turn now ends with a one-line reminder that the reply must contain FILE or EDIT blocks.

## The scoreboard is computed, not stored (2026-12-11)
Scores are worked out from the chat's messages every time they're shown, so undoing a step or deleting a reply corrects them automatically, and there's no extra state to drift. A switch is only suggested with enough evidence (2+ build steps each, a 25-point lead); it never switches drivers on its own.

## Screenshots go to reviewers that can see (2026-12-11)
A model reading HTML and CSS misses things a glance catches (invisible text, overlap, a blank page when a script fails). Codex and Claude Code can use a browser; a multi-model team can do one better by giving the picture to a *different* model than the one that wrote the code. Headless Chrome is used because it's usually installed and needs no extra setup; it gets its own throwaway profile so it never touches Brett's browser.

## Mid-step notes are delivered, not interrupts (2026-12-11)
Stopping a step to take a new message throws away work in progress. Instead, a note waits for the working model's next natural pause (a lookup round or the next turn), which is usually seconds away. It goes into the chat just before the reply that saw it, so the step's own checks (which look at the latest replies) aren't confused.

## PLAY runs a script, not a browser session (2026-12-11)
Codex and Claude Code drive a browser step by step, one tool call per click. A single script per lookup is cheaper and fits the text protocol every provider understands: the model writes what a tester would do, the app runs it in one go and reports back. A throwaway page with a `<base>` tag means the project is never touched, so it needs no permission prompt.

## Commits are offered, never automatic, and never pushed (2026-12-11)
Codex and Claude Code commit when asked. A commit is something Brett owns, so the app offers one after the reviewers approve, names exactly which files go in, and leaves anything else in the working tree alone. Pushing is left to Brett.

## git init only for empty folders (2026-12-11)
Turning someone's existing folder into a repository is a surprise, so it's a button there. An empty folder is a new project, where history only helps, so it starts as a repository automatically.

## Tell models the text lines are their only tools (2026-12-11)
Grok's reasoning showed it believed it could run commands itself, so it "ran" them in its head and replied with only an announcement. Nudges after the fact helped a little; saying up front that nothing runs unless the line is in the reply fixed most cases. Native function calling per provider would also work but would split the app into per-provider tool code; the text protocol stays.

## Games in Rust or Godot, not the web (2026-12-11)
Brett wants native games. The driver picks Rust (macroquad for small 2D, Bevy for bigger or 3D) or Godot 4 with GDScript, whichever fits, and says why; HTML only for something meant for a browser. The app finds Godot in /Applications rather than relying on a `godot` command. Godot's headless load exits 0 even when scripts don't parse, so its check greps the output for errors.

## Accept loosely labelled code only in writing turns (2026-12-11)
Models often head code with `**path**` or a fence like ```` ```rust src/main.rs ```` instead of `FILE:`. Builds and fixes accept these so the code is saved. Plans and reviews keep the strict format: a reviewer quoting a snippet under a file name must never overwrite that file.

## Send effort to every provider that takes it (2026-12-11)
xAI accepts `reasoning_effort` (low/medium/high) on grok-4.7, and leaving it out meant its slowest default: a 13-minute review. The app now sends each model's chosen effort to xAI too. Brett can set reviewers to Low for speed; Medium stays the default. Measured on one review: none 97 s, Low 23 s, Medium 65 s, High 124 s.

## Reviewers prove bugs with a script; the driver may refuse a wrong proof (2026-12-11)
A reviewer's claim becomes a runnable check (PROOF) that the app runs after the fix, so "fixed" is measured, not asserted. The driver can decline a PROOF with a one-line reason, because a reviewer can be wrong too (seen live: a PROOF demanding output nobody asked for). One extra round only, so a disagreement surfaces instead of looping.

## Models' commands run in a write sandbox; Brett's Run doesn't (2026-12-11)
Asking models to stay inside the project wasn't enough (ninth audit: a copy to /tmp). macOS sandbox-exec enforces it: read anywhere (toolchains, docs), write only in the project, system temp and toolchain caches. Brett's own Run button is real use, so it runs unsandboxed with the real home and saves.

## Acceptance tests come from a reviewer, before the code (2026-12-11)
A model grading its own code with its own tests shares its own blind spots. For builds sized larger than small, the first reviewer writes black-box tests from the agreed plan before any code exists; the driver must pass them and may only argue (not quietly change) a wrong one. Small changes skip it, since the time (about a minute) isn't worth it there.

## Bug reports get a second, blind diagnosis first (2026-12-11)
A wrong diagnosis is the most expensive mistake in a bug fix, and one model can't check its own. For a bug report, a reviewer names the cause before any plan exists; the driver must agree or say why not, and a disagreement goes to the plan review. Costs a few seconds (4 s live).

## Refactors are compared against the last commit, by one ordinary command (2026-12-11)
"Behaviour must not change" is a claim tests only sample. A reviewer (not the model that refactored) writes the inputs; the app runs old and new and diffs. Built as one shell command through the normal RUN path, so it gets the same permission prompt, sandbox and scratch folder as everything else, with no new machinery. The last commit stands in for "before"; good enough when the team commits each approved step.

## Crashes on bad input are always a reviewable problem (2026-12-11)
Grok tested a missing folder, saw the traceback and approved, because "no style nits" and "block only serious problems" let it file a crash under taste. Saying plainly that a crash on bad input counts closes that gap without loosening the rule against nitpicking. Small changes also get the check-first push now: the 3-second rubber stamp cost more than the ~25 s of checking.

## The core concept is "the best ideas win" (2026-12-11, Brett)
Consortium had drifted toward one driver with inspectors: the driver's idea sets the ceiling and reviewers only react. Brett's concept is that models with different strengths compete and the best idea wins. Future work favours competition and selection (blind competing plans, cross-scoring, learned strengths, protected outliers) over adding more review rules. Brett stays the final judge of taste; models judge whether things work.

