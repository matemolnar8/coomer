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

Review concern 01 of 08: Lock the pidfile (`pidfile`)

Part: Replacement Launch

The what:

`replace_running_session` moves from `app.rs` to `pidfile.rs` and returns a locked file that `run` holds until the Overlay Session ends. It polls the lock every 10 ms and sends SIGTERM to the recorded PID while another process holds it.

Attention (contract):
A launch can now fail. The old code sent SIGTERM, slept 120 ms and opened whether or not the other session had ended. The new code opens only once it has the lock, so a session that ignores SIGTERM for 2 s ends the launch with "could not replace the running session: it did not end". Decide whether an error is better than two Overlays.

Questions:
- Why does `PATIENCE` give the running session 2 seconds?

Hunk refs for this concern:
- src/pidfile.rs
- src/app.rs@1+1
- src/app.rs@75+31
- src/permissions.rs