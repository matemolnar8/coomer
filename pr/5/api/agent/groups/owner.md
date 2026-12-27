Answer questions about this review concern.

## Steps

When no question follows this paste, explain this review concern.

1. Resolve the pinned SHAs.
   Run `git rev-parse --verify e39067666d818ef0688817b286fc7292be7e0be4` and `git rev-parse --verify 03563dfee0c8c521e59692febe84f95c1bfb1491` in this repository.
   Done when both objects exist.

2. Load the hunks.
   A hunk ref is a pointer into the live git diff at the pinned SHAs.
   For each hunk ref, run `git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 03563dfee0c8c521e59692febe84f95c1bfb1491 -- <path>` and keep the hunk whose header matches the @@ range.
   Done when every hunk ref has a matching live hunk.

3. Answer from live git.
   Read those hunks. Use the why and the what as interpretation. Live git wins when they disagree.
   When you show code, quote the live git lines.
   Done when the answer quotes the live code.

## Pin

Repository: coomer
Origin: git@github.com:matemolnar8/coomer.git

base (merge-base)  e39067666d818ef0688817b286fc7292be7e0be4

head               03563dfee0c8c521e59692febe84f95c1bfb1491

Named refs at pin: origin/main ... HEAD

Read the diff:

git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 03563dfee0c8c521e59692febe84f95c1bfb1491

Review concern 07 of 08: One owner per session (`owner`)

Part: One Overlay

The what:

`CoomerView` holds an `Overlay` with the session, Screenshot, HUD, event monitor, display link and settle timer, and [dropping it is what Quit does](source:s1). `run` calls `overlay::build` instead of wiring the pieces together through globals.

Attention (tradeoff):
The view owns the `Overlay`, and the monitor, display link and timer in it keep the view alive, so only `quit` breaks the cycle by taking the `Overlay` out. A new exit path that skips `quit` leaves all three running until the process ends. Decide whether the rule in `AGENTS.md` and the Quit test are enough to guard that.

Depends on:
- 05 Plain session state (`session`)
- 06 HUD as a value (`hud`)

Hunk refs for this concern:
- src/overlay.rs
- src/app.rs@1+1
- src/app.rs@75+31
- Cargo.toml@6+6
- Cargo.toml@40+40
- AGENTS.md