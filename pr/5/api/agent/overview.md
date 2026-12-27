Answer questions about this git change.

## Steps

When no question follows this paste, explain this change.

1. Resolve the pinned SHAs.
   Run `git rev-parse --verify e39067666d818ef0688817b286fc7292be7e0be4` and `git rev-parse --verify 6b67a5c94bbca83caefa2123a15dc1d1f6262667` in this repository.
   Done when both objects exist.

2. Choose the relevant review concerns.
   Read Review concerns. Fetch a concern file only when that concern is relevant to the question.
   Done when every concern the question touches has its markdown loaded.

3. Answer from live git.
   Follow those files. Use the why and the what as interpretation. Live git wins when they disagree.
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

Commits:
- 6b67a5c ci: put the test job back
- 4f535cb revert: ci: run the tests on every pull request
- 03563df ci: run the tests on every pull request
- 92e7b57 test(overlay): run without a display or window server
- 50d7f10 refactor(overlay): let one Overlay own what a session needs
- 5d1643e fix(render): wash the first frame of the Fade In too
- a6fafe5 fix(packaging): require macOS 26, which the HUD needs
- 885a083 fix(capture): capture the display under the pointer with stacked monitors
- 5b651a5 fix(launch): never kill an unrelated process over a leftover pidfile

Sources:
- pr PR #5 Four bug fixes, a simpler Overlay and tests.
  https://github.com/matemolnar8/coomer/pull/5

The title:

fix: stop killing unrelated processes at launch and freeze the right display

The why:

[A leftover pidfile](source:s1) could make the next launch kill an unrelated process, and with three or more displays some arrangements froze the wrong one.

The what (large):

Fixes four bugs in launch, Display Capture, the bundle and the Fade In, and moves everything an Overlay Session owns from thread-local globals into one `Overlay`.

Things to check:
- [Quit any open session before upgrading](source:s1). The first launch of the new version does not end a session of the old one, because `replace_running_session` signals a PID only while the pidfile is locked and the old version never locks it.

## Review concerns

### 01 Lock the pidfile (`pidfile`)

`replace_running_session` moves from `app.rs` to `pidfile.rs` and returns a locked file that `run` holds until the Overlay Session ends. It polls the lock every 10 ms and sends SIGTERM to the recorded PID while another process holds it.

Attention (contract):
A launch can now fail. The old code sent SIGTERM, slept 120 ms and opened whether or not the other session had ended. The new code opens only once it has the lock, so a session that ignores SIGTERM for 2 s ends the launch with "could not replace the running session: it did not end". Decide whether an error is better than two Overlays.

Questions:
- Why does `PATIENCE` give the running session 2 seconds?

[groups/pidfile.md](groups/pidfile.md)

### 02 Pick the display under the Pointer (`capture`)

`capture_display` finds the `NSScreen` that holds the Pointer with `NSMouseInRect`, captures that screen's display id and returns its geometry as plain data. The old code gave AppKit's bottom-up Pointer to a Core Graphics lookup that counts from the top: in the test's layout, a Pointer at (3000, 1200) on the upper right monitor matched the lower one.

[groups/capture.md](groups/capture.md)

### 03 Require macOS 26 (`macos26`)

The bundle and every cargo build now target macOS 26, because [the HUD's glass views need it](source:s1).

Attention (contract):
`force = true` makes the config win over a `MACOSX_DEPLOYMENT_TARGET` set in the shell or in CI, so nobody can build for an older macOS without editing the file. On Intel, where builds targeted 10.12, the new target also moves "Esc to close" up by 1px.

[groups/macos26.md](groups/macos26.md)

### 04 Wash the first frame (`fade`)

`draw_session` draws the white wash while `fade_progress < 1.0`. The old condition, `> 0.0`, skipped it on the first frame, where progress is 0 and the wash is strongest.

[groups/fade.md](groups/fade.md)

### 05 Plain session state (`session`)

`OverlaySession` becomes a `Copy` value without the Screenshot, `SessionOutcome` becomes an enum, and one `SessionSnapshot` serves both the renderer and the HUD.

[groups/session.md](groups/session.md)

### 06 HUD as a value (`hud`)

`Hud` replaces the thread-local HUD: `mount` builds it, `refresh` hides or shows it, and `settle` shrinks it. Two `Metrics` constants hold the launch and settled sizes, and the notch and hiding rules become pure functions with tests.

Depends on:
- 05 Plain session state (`session`)

[groups/hud.md](groups/hud.md)

### 07 One owner per session (`owner`)

`CoomerView` holds an `Overlay` with the session, Screenshot, HUD, event monitor, display link and settle timer, and [dropping it is what Quit does](source:s1). `run` calls `overlay::build` instead of wiring the pieces together through globals.

Attention (tradeoff):
The view owns the `Overlay`, and the monitor, display link and timer in it keep the view alive, so only `quit` breaks the cycle by taking the `Overlay` out. A new exit path that skips `quit` leaves all three running until the process ends. Decide whether the rule in `AGENTS.md` and the Quit test are enough to guard that.

Depends on:
- 05 Plain session state (`session`)
- 06 HUD as a value (`hud`)

[groups/owner.md](groups/owner.md)

### 08 Tests on the real window (`tests`)

Nine tests build the real window, view and HUD without showing them, send events through AppKit's queue and read drawn pixels back. They need no display or window server, and a new GitHub Actions job runs the whole suite on every pull request.

Attention (tradeoff):
Animations never advance without a display, so the HUD tests read where each one ends from AppKit's `animator()` instead of waiting for it. They would miss an animation that starts but never finishes on a real display. The tests also need `capture`, `hud`, `overlay` and `session` to be public modules. Decide whether both are fine for this repo.

Depends on:
- 07 One owner per session (`owner`)

[groups/tests.md](groups/tests.md)