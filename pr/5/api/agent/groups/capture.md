Answer questions about this review concern.

## Steps

When no question follows this paste, explain this review concern.

1. Resolve the pinned SHAs.
   Run `git rev-parse --verify e39067666d818ef0688817b286fc7292be7e0be4` and `git rev-parse --verify 92e7b5787374cac88b09c372f93efdef710c54b7` in this repository.
   Done when both objects exist.

2. Load the hunks.
   A hunk ref is a pointer into the live git diff at the pinned SHAs.
   For each hunk ref, run `git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 92e7b5787374cac88b09c372f93efdef710c54b7 -- <path>` and keep the hunk whose header matches the @@ range.
   Done when every hunk ref has a matching live hunk.

3. Answer from live git.
   Read those hunks. Use the why and the what as interpretation. Live git wins when they disagree.
   When you show code, quote the live git lines.
   Done when the answer quotes the live code.

## Pin

Repository: coomer
Origin: git@github.com:matemolnar8/coomer.git

base (merge-base)  e39067666d818ef0688817b286fc7292be7e0be4

head               92e7b5787374cac88b09c372f93efdef710c54b7

Named refs at pin: origin/main ... HEAD

Read the diff:

git diff --find-renames e39067666d818ef0688817b286fc7292be7e0be4 92e7b5787374cac88b09c372f93efdef710c54b7

Review concern 02 of 08: Pick the display under the Pointer (`capture`)

Part: Display Capture

The what:

`capture_display` finds the `NSScreen` that holds the Pointer with `NSMouseInRect`, captures that screen's display id and returns its geometry as plain data. The old code gave AppKit's bottom-up Pointer to a Core Graphics lookup that counts from the top: in the test's layout, a Pointer at (3000, 1200) on the upper right monitor matched the lower one.

Hunk refs for this concern:
- src/capture.rs
- src/app.rs@1+1