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

Review concern 08 of 08: Tests on the real window (`tests`)

Part: One Overlay

The what:

Nine tests build the real window, view and HUD without showing them, send events through AppKit's queue and read drawn pixels back. They need no display or window server, and a new GitHub Actions job runs the whole suite on every pull request.

Attention (tradeoff):
Animations never advance without a display, so the HUD tests read where each one ends from AppKit's `animator()` instead of waiting for it. They would miss an animation that starts but never finishes on a real display. The tests also need `capture`, `hud`, `overlay` and `session` to be public modules. Decide whether both are fine for this repo.

Depends on:
- 07 One owner per session (`owner`)

Hunk refs for this concern:
- tests/overlay.rs
- Cargo.toml@58+57
- src/lib.rs
- .github/workflows/test.yml