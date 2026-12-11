# Plan: #60 A reviewer's IDEA that names a flaw becomes a follow-up

## Goal
An approving reviewer's IDEA line is often a real improvement (seen: "mark a NEW BEST on the finish panel"). Today it's filed in notes/IDEAS.md and forgotten. After the approval, offer it as a one-click next request.

## Approach
- After an approval, take the IDEA lines from the approving reviews of this round.
- Show them on the follow-up card (with the commit/keep cards): "Grok suggests: …  [Do it] [Not now]".
- "Do it" sends it as the next request, credited to the reviewer.

## Tests
- Unit: collecting IDEAs from the approving round.
- Live: an approval with an IDEA produces the offer.
