# Plan: #55 Reviewers see native games

## Goal
Vision reviewers get a picture of a Godot game, as they do of a web page.

## Approach
- Godot: run with --write-movie <shots>/f.png --fixed-fps 30 --quit-after 60, keep the last frame, delete the rest; attach it like the page screenshot before CodeReviewing.
- Rust: later (needs a window capture); note it as a limit.

## Tests
- Unit: the capture command; picking the last frame.
- Live: the platformer menu reaches Grok as an image, and Grok describes it.
