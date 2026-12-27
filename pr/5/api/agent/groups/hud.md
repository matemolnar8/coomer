Answer questions about this review concern.

## Steps

When no question follows this paste, explain this review concern.

1. Resolve the pinned SHAs.
   Run `git rev-parse --verify e39067666d818ef0688817b286fc7292be7e0be4` and `git rev-parse --verify 6b67a5c94bbca83caefa2123a15dc1d1f6262667` in this repository.
   Done when both objects exist.

2. Load the hunks.
   A hunk ref is a pointer into the live git diff at the pinned SHAs.
   For each hunk ref, run `git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 6b67a5c94bbca83caefa2123a15dc1d1f6262667 -- <path>` and keep the hunk whose header matches the @@ range.
   Done when every hunk ref has a matching live hunk.

3. Answer from live git.
   Read those hunks. Use the why and the what as interpretation. Live git wins when they disagree.
   When you show code, quote the live git lines.
   Done when the answer quotes the live code.

## Pin

Repository: coomer
Origin: git@github.com:matemolnar8/coomer.git

base (merge-base)  e39067666d818ef0688817b286fc7292be7e0be4

head               6b67a5c94bbca83caefa2123a15dc1d1f6262667

Named refs at pin: origin/main ... HEAD

Read the diff:

git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 6b67a5c94bbca83caefa2123a15dc1d1f6262667

Review concern 06 of 08: HUD as a value (`hud`)

Part: One Overlay

The what:

`Hud` replaces the thread-local HUD: `mount` builds it, `refresh` hides or shows it, and `settle` shrinks it. Two `Metrics` constants hold the launch and settled sizes, and the notch and hiding rules become pure functions with tests.

Depends on:
- 05 Plain session state (`session`)

Hunk refs for this concern:
- src/hud.rs