use objc2_foundation::{NSPoint, NSRect, NSSize};

use crate::input::OverlayIntent;

mod config {
    pub(super) mod zoom {
        pub const DEFAULT: f64 = 1.0;
        pub const MIN: f64 = 1.0;
        pub const MAX: f64 = 4.0;
        pub const SCROLL_FACTOR_PRECISE: f64 = 0.004;
        pub const SCROLL_FACTOR_LINE: f64 = 0.07;
        pub const KEYBOARD_MULTIPLIER: f64 = 1.08;
        pub const EPSILON: f64 = 1e-9;
    }

    pub(super) mod flashlight {
        pub const DEFAULT_RADIUS: f64 = 144.0;
        pub const MIN_RADIUS: f64 = 24.0;
        pub const MAX_RADIUS: f64 = 320.0;
        pub const SCROLL_FACTOR_PRECISE: f64 = 2.5;
        pub const SCROLL_FACTOR_LINE: f64 = 12.0;
        pub const TOGGLE_DURATION_SECS: f64 = 0.18;
    }

    pub(super) mod fade_in {
        pub const DURATION_SECS: f64 = 0.8;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OverlaySession {
    zoom: f64,
    pointer_view: NSPoint,
    image_origin: NSPoint,
    drag_anchor_view: Option<NSPoint>,
    last_frame_timestamp: Option<f64>,

    fade_in_progress: f64,
    fade_in_elapsed_secs: f64,
    fade_in_animating: bool,

    flashlight_enabled: bool,
    flashlight_progress: f64,
    flashlight_radius: f64,
    flashlight_animation_from: f64,
    flashlight_animation_elapsed_secs: f64,
    flashlight_animating: bool,
}

/// What the Overlay does after an intent, and whether AppKit still sees the event behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOutcome {
    /// Redraw and swallow the event.
    Consume,
    /// Redraw, swallow the event, and run the display link.
    Animate,
    /// Redraw and let AppKit handle the event too.
    PassThrough,
    /// Swallow the event and end the Overlay Session.
    Quit,
}

/// What the renderer and the HUD need to know about the session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionSnapshot {
    pub zoom: f64,
    pub pointer_view: NSPoint,
    pub image_origin: NSPoint,
    pub flashlight_progress: f64,
    pub flashlight_radius: f64,
    pub fade_in_progress: f64,
}

impl SessionSnapshot {
    /// The Flashlight Radius as drawn: it grows slightly while the Flashlight fades in.
    pub fn drawn_flashlight_radius(&self) -> f64 {
        self.flashlight_radius * (0.9 + 0.1 * self.flashlight_progress.clamp(0.0, 1.0))
    }
}

impl OverlaySession {
    pub fn new(pointer_view: NSPoint) -> Self {
        Self {
            zoom: config::zoom::DEFAULT,
            pointer_view,
            image_origin: NSPoint::ZERO,
            drag_anchor_view: None,
            last_frame_timestamp: None,
            fade_in_progress: 0.0,
            fade_in_elapsed_secs: 0.0,
            fade_in_animating: true,
            flashlight_enabled: false,
            flashlight_progress: 0.0,
            flashlight_radius: config::flashlight::DEFAULT_RADIUS,
            flashlight_animation_from: 0.0,
            flashlight_animation_elapsed_secs: 0.0,
            flashlight_animating: false,
        }
    }

    pub fn handle(&mut self, intent: OverlayIntent, bounds: NSRect) -> SessionOutcome {
        match intent {
            OverlayIntent::Quit => SessionOutcome::Quit,
            OverlayIntent::ToggleFlashlight => {
                self.start_flashlight_animation(!self.flashlight_enabled);
                SessionOutcome::Animate
            }
            OverlayIntent::Reset { pointer_view } => {
                self.reset(pointer_view);
                SessionOutcome::Consume
            }
            OverlayIntent::ZoomIn => {
                let zoom = self.zoom * config::zoom::KEYBOARD_MULTIPLIER;
                self.zoom_to(bounds, self.pointer_view, zoom);
                SessionOutcome::Consume
            }
            OverlayIntent::ZoomOut => {
                let zoom = self.zoom * (1.0 / config::zoom::KEYBOARD_MULTIPLIER);
                self.zoom_to(bounds, self.pointer_view, zoom);
                SessionOutcome::Consume
            }
            OverlayIntent::ScrollWheel {
                pointer_view,
                dy,
                precise,
                command,
            } => {
                self.pointer_view = pointer_view;
                if command && (self.flashlight_enabled || self.flashlight_progress > 0.0) {
                    self.adjust_flashlight_radius(dy, precise);
                } else {
                    let factor = if precise {
                        config::zoom::SCROLL_FACTOR_PRECISE
                    } else {
                        config::zoom::SCROLL_FACTOR_LINE
                    };
                    self.zoom_to(bounds, pointer_view, self.zoom * (1.0 + dy * factor));
                }
                SessionOutcome::PassThrough
            }
            OverlayIntent::LeftMouseDown { pointer_view } => {
                self.pointer_view = pointer_view;
                self.drag_anchor_view = Some(pointer_view);
                SessionOutcome::PassThrough
            }
            OverlayIntent::LeftMouseDragged { pointer_view } => {
                self.pan_to(bounds, pointer_view);
                SessionOutcome::PassThrough
            }
            OverlayIntent::LeftMouseUp { pointer_view } => {
                self.pointer_view = pointer_view;
                self.drag_anchor_view = None;
                SessionOutcome::PassThrough
            }
            OverlayIntent::PointerMoved { pointer_view } => {
                self.pointer_view = pointer_view;
                SessionOutcome::PassThrough
            }
        }
    }

    /// Advances the Fade In and Flashlight animations to `frame_timestamp`. Returns whether either
    /// is still running, so the caller can pause the display link.
    pub fn step_animation(&mut self, frame_timestamp: f64, fallback_delta_secs: f64) -> bool {
        let frame_delta_secs = self
            .last_frame_timestamp
            .map(|prev| frame_timestamp - prev)
            .unwrap_or(fallback_delta_secs)
            .clamp(0.0, 0.25);
        self.last_frame_timestamp = Some(frame_timestamp);

        let animating_flashlight = self.update_flashlight_animation(frame_delta_secs);
        let animating_fade_in = self.update_fade_in_animation(frame_delta_secs);
        animating_flashlight || animating_fade_in
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            zoom: self.zoom,
            pointer_view: self.pointer_view,
            image_origin: self.image_origin,
            flashlight_progress: self.flashlight_progress,
            flashlight_radius: self.flashlight_radius,
            fade_in_progress: self.fade_in_progress,
        }
    }

    /// Restores everything but the Fade In, which only plays at launch.
    fn reset(&mut self, pointer_view: NSPoint) {
        *self = Self {
            last_frame_timestamp: self.last_frame_timestamp,
            fade_in_progress: self.fade_in_progress,
            fade_in_elapsed_secs: self.fade_in_elapsed_secs,
            fade_in_animating: self.fade_in_animating,
            ..Self::new(pointer_view)
        };
    }

    fn start_flashlight_animation(&mut self, enabled: bool) {
        self.flashlight_enabled = enabled;
        self.flashlight_animation_from = self.flashlight_progress;
        self.flashlight_animation_elapsed_secs = 0.0;
        self.flashlight_animating = true;
        self.last_frame_timestamp = None;
    }

    fn update_flashlight_animation(&mut self, frame_delta_secs: f64) -> bool {
        if !self.flashlight_animating {
            return false;
        }

        let target = self.flashlight_target_progress();
        let t = advance_animation(
            &mut self.flashlight_animation_elapsed_secs,
            config::flashlight::TOGGLE_DURATION_SECS,
            frame_delta_secs,
        );
        self.flashlight_progress = self.flashlight_animation_from
            + (target - self.flashlight_animation_from) * ease_in_out(t);

        if t >= 1.0 {
            self.flashlight_progress = target;
            self.flashlight_animation_elapsed_secs = 0.0;
            self.flashlight_animating = false;
            return false;
        }

        true
    }

    fn update_fade_in_animation(&mut self, frame_delta_secs: f64) -> bool {
        if !self.fade_in_animating {
            return false;
        }

        let t = advance_animation(
            &mut self.fade_in_elapsed_secs,
            config::fade_in::DURATION_SECS,
            frame_delta_secs,
        );
        self.fade_in_progress = ease_in_out(t);

        if t >= 1.0 {
            self.fade_in_progress = 1.0;
            self.fade_in_elapsed_secs = 0.0;
            self.fade_in_animating = false;
            return false;
        }

        true
    }

    fn flashlight_target_progress(&self) -> f64 {
        if self.flashlight_enabled { 1.0 } else { 0.0 }
    }

    fn adjust_flashlight_radius(&mut self, dy: f64, precise: bool) {
        let k = if precise {
            config::flashlight::SCROLL_FACTOR_PRECISE
        } else {
            config::flashlight::SCROLL_FACTOR_LINE
        };
        self.flashlight_radius = (self.flashlight_radius + dy * k).clamp(
            config::flashlight::MIN_RADIUS,
            config::flashlight::MAX_RADIUS,
        );
    }

    /// Changes the Zoom Factor while `anchor`, the Pointer Anchor, stays visually still.
    fn zoom_to(&mut self, bounds: NSRect, anchor: NSPoint, zoom: f64) {
        let zoom = zoom.clamp(config::zoom::MIN, config::zoom::MAX);
        if !is_zoomed(zoom) {
            self.zoom = config::zoom::MIN;
            self.image_origin = NSPoint::ZERO;
            return;
        }

        let origin = if is_zoomed(self.zoom) {
            let ratio = zoom / self.zoom;
            NSPoint {
                x: anchor.x - (anchor.x - self.image_origin.x) * ratio,
                y: anchor.y - (anchor.y - self.image_origin.y) * ratio,
            }
        } else {
            NSPoint {
                x: anchor.x * (1.0 - zoom),
                y: anchor.y * (1.0 - zoom),
            }
        };
        self.zoom = zoom;
        self.image_origin = clamp_image_origin(origin, bounds, zoom);
    }

    fn pan_to(&mut self, bounds: NSRect, pointer_view: NSPoint) {
        if let Some(anchor) = self.drag_anchor_view {
            if is_zoomed(self.zoom) {
                let origin = NSPoint {
                    x: self.image_origin.x + (pointer_view.x - anchor.x),
                    y: self.image_origin.y + (pointer_view.y - anchor.y),
                };
                self.image_origin = clamp_image_origin(origin, bounds, self.zoom);
            }
            self.drag_anchor_view = Some(pointer_view);
        }
        self.pointer_view = pointer_view;
    }
}

fn is_zoomed(zoom: f64) -> bool {
    zoom > 1.0 + config::zoom::EPSILON
}

fn ease_in_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn advance_animation(elapsed_secs: &mut f64, duration_secs: f64, frame_delta_secs: f64) -> f64 {
    *elapsed_secs = (*elapsed_secs + frame_delta_secs).min(duration_secs);
    (*elapsed_secs / duration_secs).clamp(0.0, 1.0)
}

/// Keeps the zoomed Screenshot covering `bounds`, so Panning never shows its edge.
fn clamp_image_origin(origin: NSPoint, bounds: NSRect, zoom: f64) -> NSPoint {
    let NSSize { width, height } = bounds.size;
    NSPoint {
        x: origin.x.clamp(width - width * zoom, 0.0),
        y: origin.y.clamp(height - height * zoom, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn point(x: f64, y: f64) -> NSPoint {
        NSPoint { x, y }
    }

    fn bounds(width: f64, height: f64) -> NSRect {
        NSRect {
            origin: point(0.0, 0.0),
            size: NSSize { width, height },
        }
    }

    /// A scroll at the middle of `bounds(100.0, 100.0)`.
    fn scroll(dy: f64, precise: bool, command: bool) -> OverlayIntent {
        OverlayIntent::ScrollWheel {
            pointer_view: point(50.0, 50.0),
            dy,
            precise,
            command,
        }
    }

    fn session_at(pointer_view: NSPoint) -> OverlaySession {
        OverlaySession::new(pointer_view)
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "actual {actual} did not match expected {expected}"
        );
    }

    fn assert_point_close(actual: NSPoint, expected: NSPoint) {
        assert_close(actual.x, expected.x);
        assert_close(actual.y, expected.y);
    }

    #[test]
    fn new_session_uses_initial_pointer_without_half_initialized_state() {
        let session = session_at(point(10.0, 20.0));
        let snapshot = session.snapshot();

        assert_eq!(snapshot.pointer_view, point(10.0, 20.0));
        assert_close(snapshot.zoom, config::zoom::DEFAULT);
        assert_close(
            snapshot.flashlight_radius,
            config::flashlight::DEFAULT_RADIUS,
        );
        assert_close(snapshot.fade_in_progress, 0.0);
    }

    #[test]
    fn scroll_zoom_keeps_pointer_anchor_stable() {
        let mut session = session_at(point(50.0, 40.0));
        session.handle(
            OverlayIntent::ScrollWheel {
                pointer_view: point(50.0, 40.0),
                dy: 10.0,
                precise: false,
                command: false,
            },
            bounds(100.0, 100.0),
        );

        let snapshot = session.snapshot();
        assert_close(snapshot.zoom, 1.7);
        assert_point_close(snapshot.image_origin, point(-35.0, -28.0));
    }

    #[test]
    fn panning_clamps_image_origin_to_zoomed_bounds() {
        let mut session = session_at(point(50.0, 50.0));
        session.handle(OverlayIntent::ZoomIn, bounds(100.0, 100.0));
        session.handle(
            OverlayIntent::LeftMouseDown {
                pointer_view: point(50.0, 50.0),
            },
            bounds(100.0, 100.0),
        );
        session.handle(
            OverlayIntent::LeftMouseDragged {
                pointer_view: point(500.0, 500.0),
            },
            bounds(100.0, 100.0),
        );

        assert_eq!(session.snapshot().image_origin, point(0.0, 0.0));

        session.handle(
            OverlayIntent::LeftMouseDragged {
                pointer_view: point(-500.0, -500.0),
            },
            bounds(100.0, 100.0),
        );

        let snapshot = session.snapshot();
        assert_eq!(snapshot.image_origin, point(-8.0, -8.0));
    }

    #[test]
    fn reset_restores_zoom_panning_and_flashlight_state() {
        let mut session = session_at(point(20.0, 20.0));
        session.handle(OverlayIntent::ToggleFlashlight, bounds(100.0, 100.0));
        session.step_animation(1.0, 0.18);
        session.handle(
            OverlayIntent::ScrollWheel {
                pointer_view: point(20.0, 20.0),
                dy: 10.0,
                precise: false,
                command: true,
            },
            bounds(100.0, 100.0),
        );
        session.handle(OverlayIntent::ZoomIn, bounds(100.0, 100.0));

        session.handle(
            OverlayIntent::Reset {
                pointer_view: point(3.0, 4.0),
            },
            bounds(100.0, 100.0),
        );

        let snapshot = session.snapshot();
        assert_close(snapshot.zoom, config::zoom::DEFAULT);
        assert_eq!(snapshot.pointer_view, point(3.0, 4.0));
        assert_eq!(snapshot.image_origin, point(0.0, 0.0));
        assert_close(snapshot.flashlight_progress, 0.0);
        assert_close(
            snapshot.flashlight_radius,
            config::flashlight::DEFAULT_RADIUS,
        );
    }

    #[test]
    fn command_scroll_adjusts_flashlight_radius_when_flashlight_is_visible() {
        let mut session = session_at(point(10.0, 10.0));
        let outcome = session.handle(OverlayIntent::ToggleFlashlight, bounds(100.0, 100.0));
        assert_eq!(outcome, SessionOutcome::Animate);
        session.step_animation(1.0, 0.18);

        session.handle(
            OverlayIntent::ScrollWheel {
                pointer_view: point(10.0, 10.0),
                dy: 2.0,
                precise: false,
                command: true,
            },
            bounds(100.0, 100.0),
        );

        assert_close(
            session.snapshot().flashlight_radius,
            config::flashlight::DEFAULT_RADIUS + 24.0,
        );
    }

    #[test]
    fn animation_step_reports_when_animation_finishes() {
        let mut session = session_at(point(10.0, 10.0));
        session.handle(OverlayIntent::ToggleFlashlight, bounds(100.0, 100.0));

        assert!(session.step_animation(1.0, 0.09));
        assert!(session.step_animation(1.25, 0.09));
        assert!(session.step_animation(1.5, 0.09));
        assert!(!session.step_animation(1.75, 0.09));

        let snapshot = session.snapshot();
        assert_close(snapshot.flashlight_progress, 1.0);
        assert_close(snapshot.fade_in_progress, 1.0);
    }

    #[test]
    fn quit_ends_the_session() {
        let mut session = session_at(point(0.0, 0.0));

        let outcome = session.handle(OverlayIntent::Quit, bounds(100.0, 100.0));

        assert_eq!(outcome, SessionOutcome::Quit);
    }

    #[test]
    fn precise_scrolling_zooms_in_smaller_steps_than_a_wheel() {
        let mut session = session_at(point(50.0, 50.0));
        session.handle(scroll(10.0, true, false), bounds(100.0, 100.0));
        assert_close(session.snapshot().zoom, 1.04);
    }

    #[test]
    fn zoom_stays_within_its_limits_and_zooming_out_recenters_the_screenshot() {
        let mut session = session_at(point(50.0, 50.0));

        session.handle(scroll(1000.0, false, false), bounds(100.0, 100.0));
        assert_eq!(session.snapshot().zoom, config::zoom::MAX);

        session.handle(scroll(-1000.0, false, false), bounds(100.0, 100.0));
        assert_eq!(session.snapshot().zoom, config::zoom::MIN);
        assert_eq!(session.snapshot().image_origin, point(0.0, 0.0));
    }

    #[test]
    fn command_scroll_zooms_without_a_flashlight_and_stops_at_its_radius_limits() {
        let mut session = session_at(point(50.0, 50.0));
        session.handle(scroll(2.0, false, true), bounds(100.0, 100.0));
        let snapshot = session.snapshot();
        assert_close(snapshot.zoom, 1.14);
        assert_close(
            snapshot.flashlight_radius,
            config::flashlight::DEFAULT_RADIUS,
        );

        session.handle(OverlayIntent::ToggleFlashlight, bounds(100.0, 100.0));
        for (dy, radius) in [
            (1000.0, config::flashlight::MAX_RADIUS),
            (-1000.0, config::flashlight::MIN_RADIUS),
        ] {
            session.handle(scroll(dy, false, true), bounds(100.0, 100.0));
            assert_close(session.snapshot().flashlight_radius, radius);
        }
        assert_close(session.snapshot().zoom, 1.14);
    }

    #[test]
    fn flashlight_toggled_halfway_turns_around_instead_of_jumping() {
        let half = config::flashlight::TOGGLE_DURATION_SECS / 2.0;
        let mut session = session_at(point(10.0, 10.0));

        session.handle(OverlayIntent::ToggleFlashlight, bounds(100.0, 100.0));
        session.step_animation(1.0, half);
        assert_close(session.snapshot().flashlight_progress, 0.5);

        session.handle(OverlayIntent::ToggleFlashlight, bounds(100.0, 100.0));
        session.step_animation(2.0, half);
        assert_close(session.snapshot().flashlight_progress, 0.25);
    }

    #[test]
    fn reset_does_not_replay_the_fade_in() {
        let mut session = session_at(point(0.0, 0.0));
        session.step_animation(1.0, 0.2);
        let before = session.snapshot().fade_in_progress;

        session.handle(
            OverlayIntent::Reset {
                pointer_view: point(0.0, 0.0),
            },
            bounds(100.0, 100.0),
        );

        assert!(before > 0.0);
        assert_eq!(session.snapshot().fade_in_progress, before);
        assert!(session.step_animation(1.2, 0.2));
        assert!(session.snapshot().fade_in_progress > before);
    }

    #[test]
    fn late_or_backwards_frames_never_skip_or_rewind_an_animation() {
        let mut session = session_at(point(10.0, 10.0));
        session.step_animation(1.0, 0.1);
        let before = session.snapshot().fade_in_progress;

        session.step_animation(0.5, 0.1);
        assert_eq!(session.snapshot().fade_in_progress, before);

        assert!(session.step_animation(60.0, 0.1), "one late frame ended it");
    }
}
