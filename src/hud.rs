use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSAnimationContext, NSAutoresizingMaskOptions, NSColor, NSFont,
    NSGlassEffectView, NSGlassEffectViewStyle, NSImage, NSImageView, NSTextField, NSView,
    NSWorkspace,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use std::cell::Cell;
use std::ptr::NonNull;

use crate::capture::CapturedDisplay;
use crate::session::SessionSnapshot;

mod config {
    use super::Metrics;

    pub(super) const SETTLE_DURATION_SECS: f64 = 0.6;
    pub(super) const VISIBILITY_DURATION_SECS: f64 = 0.3;
    pub(super) const FLASHLIGHT_OVERLAP_PADDING: f64 = 6.0;
    pub(super) const TOP_CORRIDOR_PADDING_X: f64 = 18.0;
    pub(super) const OFFSCREEN_GAP: f64 = 2.0;
    pub(super) const NOTCH_CLEARANCE: f64 = 6.0;
    /// A narrower gap between the areas beside the notch means there is no notch.
    pub(super) const MIN_NOTCH_WIDTH: f64 = 1.0;
    pub(super) const TEXT_HEIGHT: f64 = 18.0;
    pub(super) const TITLE_HINT_GAP: f64 = 8.0;
    pub(super) const MIN_TITLE_WIDTH: f64 = 96.0;

    pub(super) const LAUNCH: Metrics = Metrics {
        width: 288.0,
        height: 58.0,
        top_margin: 20.0,
        padding_x: 20.0,
        icon_size: 22.0,
        gap: 10.0,
        hint_width: 86.0,
    };
    pub(super) const SETTLED: Metrics = Metrics {
        width: 144.0,
        height: 46.0,
        top_margin: 14.0,
        padding_x: 12.0,
        icon_size: 18.0,
        gap: 8.0,
        hint_width: 80.0,
    };
}

/// How long after launch the HUD settles.
pub const SETTLE_DELAY_SECS: f64 = 1.0;

/// The measurements that change when the HUD settles.
struct Metrics {
    width: f64,
    height: f64,
    top_margin: f64,
    padding_x: f64,
    icon_size: f64,
    gap: f64,
    hint_width: f64,
}

/// Frames of the pill in the Overlay, and of its contents in the pill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudLayout {
    pub glass_frame: NSRect,
    pub icon_frame: NSRect,
    pub title_frame: NSRect,
    pub hint_frame: NSRect,
}

/// How far to push the HUD down so it clears the notch. `left` and `right` are the usable areas
/// beside it, and `safe_area_top` is the fallback for a screen that reports no gap between them.
fn notch_offset(frame: NSRect, left: NSRect, right: NSRect, safe_area_top: f64) -> f64 {
    let offset_below =
        |depth: f64| (depth + config::NOTCH_CLEARANCE - config::LAUNCH.top_margin).max(0.0);

    let notch_width = right.origin.x - (left.origin.x + left.size.width);
    if notch_width > config::MIN_NOTCH_WIDTH {
        let screen_top = frame.origin.y + frame.size.height;
        let offset = offset_below(screen_top - left.origin.y.min(right.origin.y));
        if offset > 0.0 {
            return offset;
        }
    }
    offset_below(safe_area_top)
}

fn point_in_rect(point: NSPoint, rect: NSRect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.width
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.height
}

fn expand_rect(rect: NSRect, by: f64) -> NSRect {
    NSRect {
        origin: NSPoint {
            x: rect.origin.x - by,
            y: rect.origin.y - by,
        },
        size: NSSize {
            width: rect.size.width + by * 2.0,
            height: rect.size.height + by * 2.0,
        },
    }
}

fn circle_intersects_rect(center: NSPoint, radius: f64, rect: NSRect) -> bool {
    let closest_x = center
        .x
        .clamp(rect.origin.x, rect.origin.x + rect.size.width);
    let closest_y = center
        .y
        .clamp(rect.origin.y, rect.origin.y + rect.size.height);
    let dx = center.x - closest_x;
    let dy = center.y - closest_y;
    dx * dx + dy * dy <= radius * radius
}

/// Whether the HUD would be in the way: under the Pointer, between it and the top edge, or
/// touching the Flashlight.
fn is_obstructing(bounds: NSRect, home_frame: NSRect, session: &SessionSnapshot) -> bool {
    let home_top = home_frame.origin.y + home_frame.size.height;
    let corridor_height = bounds.origin.y + bounds.size.height - home_top;
    let corridor = NSRect {
        origin: NSPoint {
            x: home_frame.origin.x - config::TOP_CORRIDOR_PADDING_X,
            y: home_top,
        },
        size: NSSize {
            width: home_frame.size.width + config::TOP_CORRIDOR_PADDING_X * 2.0,
            height: corridor_height,
        },
    };

    point_in_rect(session.pointer_view, home_frame)
        || (corridor_height > 0.0 && point_in_rect(session.pointer_view, corridor))
        || (session.flashlight_progress > 0.0
            && circle_intersects_rect(
                session.pointer_view,
                session.drawn_flashlight_radius(),
                expand_rect(home_frame, config::FLASHLIGHT_OVERLAP_PADDING),
            ))
}

/// Where the pill goes. With Reduce Motion it stays put and only fades.
pub fn presentation_frame(
    bounds: NSRect,
    home_frame: NSRect,
    hidden: bool,
    reduce_motion: bool,
) -> NSRect {
    if !hidden || reduce_motion {
        return home_frame;
    }
    NSRect {
        origin: NSPoint {
            x: home_frame.origin.x,
            y: (bounds.origin.y + bounds.size.height + config::OFFSCREEN_GAP).round(),
        },
        size: home_frame.size,
    }
}

fn presentation_alpha(hidden: bool) -> f64 {
    if hidden { 0.0 } else { 1.0 }
}

fn reduce_motion_enabled() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub fn hud_layout(bounds: NSRect, settled: bool, notch_offset: f64) -> HudLayout {
    let m = if settled {
        config::SETTLED
    } else {
        config::LAUNCH
    };
    let rect = |x: f64, y: f64, width: f64, height: f64| NSRect {
        origin: NSPoint {
            x: x.round(),
            y: y.round(),
        },
        size: NSSize { width, height },
    };
    let text_y = (m.height - config::TEXT_HEIGHT) * 0.5;
    let title_x = m.padding_x + m.icon_size + m.gap;
    let title_width = (m.width - title_x - m.hint_width - m.padding_x - config::TITLE_HINT_GAP)
        .max(config::MIN_TITLE_WIDTH);

    HudLayout {
        glass_frame: rect(
            (bounds.size.width - m.width) * 0.5,
            bounds.size.height - (m.top_margin + notch_offset) - m.height,
            m.width,
            m.height,
        ),
        icon_frame: rect(
            m.padding_x,
            (m.height - m.icon_size) * 0.5,
            m.icon_size,
            m.icon_size,
        ),
        title_frame: rect(title_x, text_y, title_width, config::TEXT_HEIGHT),
        hint_frame: rect(
            m.width - m.padding_x - m.hint_width,
            text_y,
            m.hint_width,
            config::TEXT_HEIGHT,
        ),
    }
}

fn make_hud_label(
    mtm: MainThreadMarker,
    text: &str,
    font_size: f64,
    emphasized: bool,
) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    let font = if emphasized {
        NSFont::boldSystemFontOfSize(font_size)
    } else {
        NSFont::systemFontOfSize(font_size)
    };
    let text_color = if emphasized {
        NSColor::labelColor()
    } else {
        NSColor::secondaryLabelColor()
    };
    label.setFont(Some(&font));
    label.setUsesSingleLineMode(true);
    label.setTextColor(Some(&text_color));
    label
}

/// Runs `changes` as one animation. Changes made through `animator()` in it animate.
fn animate(
    duration_secs: f64,
    changes: impl Fn() + 'static,
    completion: Option<&block2::DynBlock<dyn Fn()>>,
) {
    let changes = block2::RcBlock::new(move |context: NonNull<NSAnimationContext>| {
        let context = unsafe { context.as_ref() };
        context.setDuration(duration_secs);
        context.setAllowsImplicitAnimation(true);
        changes();
    });
    NSAnimationContext::runAnimationGroup_completionHandler(&changes, completion);
}

pub struct Hud {
    pub glass: Retained<NSGlassEffectView>,
    icon: Option<Retained<NSImageView>>,
    pub title: Retained<NSTextField>,
    pub hint: Retained<NSTextField>,
    notch_offset: f64,
    presentation: Cell<Presentation>,
}

/// How the HUD is shown at the moment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Presentation {
    settled: bool,
    hidden: bool,
    reduce_motion: bool,
}

impl Hud {
    /// Adds the HUD to `host_view`. The caller settles it after `SETTLE_DELAY_SECS`.
    pub fn mount(mtm: MainThreadMarker, host_view: &NSView, display: &CapturedDisplay) -> Self {
        let notch_offset = notch_offset(
            display.frame,
            display.top_left_area,
            display.top_right_area,
            display.safe_area_top,
        );
        let layout = hud_layout(host_view.bounds(), false, notch_offset);

        let glass =
            NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), layout.glass_frame);
        glass.setStyle(NSGlassEffectViewStyle::Regular);
        glass.setCornerRadius(config::SETTLED.height / 2.0);
        glass.setTintColor(None);
        glass.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin
                | NSAutoresizingMaskOptions::ViewMaxXMargin
                | NSAutoresizingMaskOptions::ViewMinYMargin,
        );

        let content = NSView::initWithFrame(NSView::alloc(mtm), glass.bounds());
        content.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        glass.setContentView(Some(&content));

        let icon = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str("record.circle.fill"),
            Some(&NSString::from_str("Overlay active")),
        )
        .or_else(|| {
            NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str("circle.fill"),
                Some(&NSString::from_str("Overlay active")),
            )
        })
        .map(|image| {
            let view = NSImageView::imageViewWithImage(&image, mtm);
            view.setContentTintColor(Some(&NSColor::controlAccentColor()));
            view
        });
        if let Some(icon) = &icon {
            icon.setFrame(layout.icon_frame);
            content.addSubview(icon);
        }

        let title = make_hud_label(mtm, "Coomer", 13.0, true);
        title.setFrame(layout.title_frame);
        content.addSubview(&title);

        let hint = make_hud_label(mtm, "Esc to close", 12.0, false);
        hint.setFrame(layout.hint_frame);
        content.addSubview(&hint);

        host_view.addSubview(&glass);
        Self {
            glass,
            icon,
            title,
            hint,
            notch_offset,
            presentation: Cell::new(Presentation {
                settled: false,
                hidden: false,
                reduce_motion: reduce_motion_enabled(),
            }),
        }
    }

    /// Hides or shows the pill for the session's current Pointer and Flashlight.
    pub fn refresh(&self, bounds: NSRect, session: &SessionSnapshot) {
        let shown = self.presentation.get();
        let home_frame = hud_layout(bounds, shown.settled, self.notch_offset).glass_frame;
        let hidden = is_obstructing(bounds, home_frame, session);
        let reduce_motion = reduce_motion_enabled();
        let wanted = Presentation {
            hidden,
            reduce_motion,
            ..shown
        };
        if wanted == shown {
            return;
        }
        self.presentation.set(wanted);

        let glass = self.glass.clone();
        let frame = presentation_frame(bounds, home_frame, hidden, reduce_motion);
        if reduce_motion {
            glass.setFrame(frame);
        } else {
            glass.setAlphaValue(1.0);
        }
        let changes = move || {
            if !reduce_motion {
                glass.animator().setFrame(frame);
            }
            glass.animator().setAlphaValue(presentation_alpha(hidden));
        };
        animate(config::VISIBILITY_DURATION_SECS, changes, None);
    }

    /// Shrinks the pill to its settled size and fades the title out.
    pub fn settle(&self, bounds: NSRect) {
        let reduce_motion = reduce_motion_enabled();
        let hidden = self.presentation.get().hidden;
        self.presentation.set(Presentation {
            settled: true,
            hidden,
            reduce_motion,
        });

        let layout = hud_layout(bounds, true, self.notch_offset);
        let glass_frame = presentation_frame(bounds, layout.glass_frame, hidden, reduce_motion);
        let glass = self.glass.clone();
        let icon = self.icon.clone();
        let title = self.title.clone();
        let hint = self.hint.clone();
        let changes = move || {
            glass.animator().setFrame(glass_frame);
            glass.animator().setAlphaValue(presentation_alpha(hidden));
            if let Some(icon) = &icon {
                icon.animator().setFrame(layout.icon_frame);
            }
            hint.animator().setFrame(layout.hint_frame);
            title.animator().setFrame(layout.title_frame);
            title.animator().setAlphaValue(0.0);
        };
        let title = self.title.clone();
        let hide_title = block2::RcBlock::new(move || title.setHidden(true));
        animate(config::SETTLE_DURATION_SECS, changes, Some(&hide_title));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::OverlaySession;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    fn screen() -> NSRect {
        rect(0.0, 0.0, 1440.0, 900.0)
    }

    fn session(x: f64, y: f64, flashlight_progress: f64) -> SessionSnapshot {
        SessionSnapshot {
            flashlight_progress,
            ..OverlaySession::new(NSPoint::new(x, y)).snapshot()
        }
    }

    #[test]
    fn launch_layout_centers_the_pill_below_the_top_edge() {
        assert_eq!(
            hud_layout(screen(), false, 0.0),
            HudLayout {
                glass_frame: rect(576.0, 822.0, 288.0, 58.0),
                icon_frame: rect(20.0, 18.0, 22.0, 22.0),
                title_frame: rect(52.0, 20.0, 122.0, 18.0),
                hint_frame: rect(182.0, 20.0, 86.0, 18.0),
            }
        );
    }

    #[test]
    fn settled_layout_is_smaller_and_closer_to_the_top_edge() {
        assert_eq!(
            hud_layout(screen(), true, 0.0),
            HudLayout {
                glass_frame: rect(648.0, 840.0, 144.0, 46.0),
                icon_frame: rect(12.0, 14.0, 18.0, 18.0),
                title_frame: rect(38.0, 14.0, 96.0, 18.0),
                hint_frame: rect(52.0, 14.0, 80.0, 18.0),
            }
        );
    }

    #[test]
    fn notch_pushes_the_pill_down() {
        let left = rect(0.0, 868.0, 620.0, 32.0);
        let right = rect(820.0, 868.0, 620.0, 32.0);
        assert_eq!(notch_offset(screen(), left, right, 32.0), 18.0);
        assert_eq!(
            hud_layout(screen(), false, 18.0).glass_frame,
            rect(576.0, 804.0, 288.0, 58.0)
        );
    }

    #[test]
    fn notch_offset_falls_back_to_the_safe_area() {
        assert_eq!(
            notch_offset(screen(), NSRect::ZERO, NSRect::ZERO, 32.0),
            18.0
        );
        assert_eq!(notch_offset(screen(), NSRect::ZERO, NSRect::ZERO, 0.0), 0.0);
    }

    #[test]
    fn notch_offset_works_on_a_screen_away_from_the_origin() {
        let frame = rect(-1440.0, 200.0, 1440.0, 900.0);
        let left = rect(-1440.0, 1068.0, 620.0, 32.0);
        let right = rect(-620.0, 1068.0, 620.0, 32.0);
        assert_eq!(notch_offset(frame, left, right, 0.0), 18.0);
    }

    #[test]
    fn hud_hides_under_the_pointer_and_between_it_and_the_top_edge() {
        let home = hud_layout(screen(), false, 0.0).glass_frame;
        let corridor_left = home.origin.x - config::TOP_CORRIDOR_PADDING_X;
        let hides = |x, y| is_obstructing(screen(), home, &session(x, y, 0.0));

        assert!(hides(720.0, 850.0));
        assert!(hides(720.0, 895.0));
        assert!(hides(corridor_left, 895.0));
        assert!(!hides(corridor_left - 1.0, 895.0));
        assert!(!hides(720.0, 821.0));
    }

    #[test]
    fn hud_hides_when_a_lit_flashlight_reaches_it() {
        let home = hud_layout(screen(), false, 0.0).glass_frame;
        let lit = session(0.0, 0.0, 1.0);
        let reach = lit.drawn_flashlight_radius() + config::FLASHLIGHT_OVERLAP_PADDING;
        let hides = |distance, progress| {
            let session = session(720.0, home.origin.y - distance, progress);
            is_obstructing(screen(), home, &session)
        };

        assert!(hides(reach - 1.0, 1.0));
        assert!(!hides(reach + 1.0, 1.0));
        assert!(!hides(reach - 1.0, 0.0));
    }

    #[test]
    fn hidden_pill_slides_off_or_stays_put_with_reduce_motion() {
        let home = hud_layout(screen(), false, 0.0).glass_frame;
        assert_eq!(presentation_frame(screen(), home, false, false), home);
        assert_eq!(presentation_frame(screen(), home, true, true), home);
        assert_eq!(
            presentation_frame(screen(), home, true, false),
            rect(576.0, 902.0, 288.0, 58.0)
        );
    }
}
