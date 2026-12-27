Answer questions about this review concern.

## Steps

When no question follows this paste, explain this review concern.

1. Resolve the pinned SHAs.
   Run `git rev-parse --verify e39067666d818ef0688817b286fc7292be7e0be4` and `git rev-parse --verify 50d7f10ef3982449eb9acaafba7ad14b9780e526` in this repository.
   Done when both objects exist.

2. Load the hunks.
   A hunk ref is a pointer into the live git diff at the pinned SHAs.
   For each hunk ref, run `git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 50d7f10ef3982449eb9acaafba7ad14b9780e526 -- <path>` and keep the hunk whose header matches the @@ range.
   Done when every hunk ref has a matching live hunk.

3. Answer from live git.
   Read those hunks. Use the why and the what as interpretation. Live git wins when they disagree.
   When you show code, quote the live git lines.
   Done when the answer quotes the live code.

## Pin

Repository: coomer
Origin: git@github.com:matemolnar8/coomer.git

base (merge-base)  e39067666d818ef0688817b286fc7292be7e0be4

head               50d7f10ef3982449eb9acaafba7ad14b9780e526

Named refs at pin: origin/main ... HEAD

Read the diff:

git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 50d7f10ef3982449eb9acaafba7ad14b9780e526

Review concern 08 of 08: Tests on the real window (`tests`)

Part: One Overlay

The what:

Nine tests build the real window, view and HUD without showing them, send events through AppKit's queue and read drawn pixels back. They run on the main thread, so the target has its own `main` instead of the default harness.

Attention (tradeoff):
`cargo test` now needs a display: `main_screen` panics on a machine without one, so a headless CI job would fail. The tests also need `capture`, `hud`, `overlay` and `session` to be public modules. Decide whether both are fine for this repo, which runs no Rust checks in CI today.

Depends on:
- 07 One owner per session (`owner`)

Hunk refs for this concern:
- tests/overlay.rs
- Cargo.toml@58+57
- src/lib.rs