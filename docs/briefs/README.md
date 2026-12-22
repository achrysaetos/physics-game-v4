# Working as a separate thread

Read in this order: `docs/BRIEF.md` (what Cal asked for, word for word), `docs/CONTRACTS.md`, `docs/SIM.md`, your own brief in this folder, then the README next to the code you will touch.

- You have your own machine (4 cores, no GPU). Start with `tools/setup.sh <caches>`; your brief names the caches. Where CONTRACTS.md says the machine is shared and to use `tools/heavy.sh`, that no longer applies to you.
- Base your branch on `claude/project-thread-nd38os`. Commit small, push your own branch often (at least every hour, since machines can vanish), and never push anyone else's. Do not open pull requests: the lead merges.
- Before each hand-back, `git fetch` and merge `origin/claude/project-thread-nd38os` into your branch, run the checks your files need, push, then message the lead's thread ("Build gun and ragdoll physics sandbox") with the branch, commit, what changed for others, and what still looks fake. Hand back whenever something usable is ready. Do not wait for everything.
- Stay in your paths. If you must touch a file another part owns, keep the edit small and say so in the hand-back.
- Judge pictures, films and measurements, never the code. Name the most fake thing you can see, fix its cause, look again.
- Work on your own by default. Start a helper agent only for a fresh pair of eyes on captures.
- Long jobs must checkpoint to disk and resume. Usage limits can pause you for an hour or more. Keep project memory current with anything a replacement would need.
- Tell Cal only about results, blockers and decisions that are Cal's to make. The lead reports overall progress.
- Finished means you cannot name a change that would make your part better and a fresh reviewer finds nothing a player would notice.
