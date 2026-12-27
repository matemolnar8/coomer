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

Review concern 03 of 08: Require macOS 26 (`macos26`)

Part: macOS 26

The what:

The bundle and every cargo build now target macOS 26, because [the HUD's glass views need it](source:s1).

Attention (contract):
`force = true` makes the config win over a `MACOSX_DEPLOYMENT_TARGET` set in the shell or in CI, so nobody can build for an older macOS without editing the file. On Intel, where builds targeted 10.12, the new target also moves "Esc to close" up by 1px.

Hunk refs for this concern:
- .cargo/config.toml
- packaging/Info.plist
- README.md