use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSView};
use objc2_foundation::NSPoint;

mod key {
    pub const FLASHLIGHT_TOGGLE: u16 = 3;
    pub const QUIT: u16 = 12;
    pub const ZOOM_IN: u16 = 24;
    pub const ZOOM_OUT: u16 = 27;
    pub const RESET: u16 = 29;
    pub const ESCAPE: u16 = 53;
}

pub fn local_monitor_mask() -> NSEventMask {
    NSEventMask::ScrollWheel
        | NSEventMask::KeyDown
        | NSEventMask::KeyUp
        | NSEventMask::LeftMouseDown
        | NSEventMask::LeftMouseDragged
        | NSEventMask::LeftMouseUp
        | NSEventMask::MouseMoved
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OverlayIntent {
    Quit,
    ToggleFlashlight,
    Reset {
        pointer_view: NSPoint,
    },
    ZoomIn,
    ZoomOut,
    ScrollWheel {
        pointer_view: NSPoint,
        dy: f64,
        precise: bool,
        command: bool,
    },
    LeftMouseDown {
        pointer_view: NSPoint,
    },
    LeftMouseDragged {
        pointer_view: NSPoint,
    },
    LeftMouseUp {
        pointer_view: NSPoint,
    },
    PointerMoved {
        pointer_view: NSPoint,
    },
}

/// What to do with one event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EventRoute {
    Act(OverlayIntent),
    /// Nothing for the Overlay to do, and AppKit must not see it.
    Swallow,
    PassThrough,
}

/// Routes `event`, reading its Pointer in `view`'s coordinates.
pub fn route_event(event: &NSEvent, view: &NSView) -> EventRoute {
    let pointer_view = view.convertPoint_fromView(event.locationInWindow(), None);
    match event.r#type() {
        NSEventType::KeyDown => overlay_intent_for_key_down(event.keyCode(), pointer_view)
            .map_or(EventRoute::Swallow, EventRoute::Act),
        NSEventType::KeyUp => EventRoute::Swallow,
        NSEventType::ScrollWheel => {
            let dy = event.scrollingDeltaY();
            if dy == 0.0 {
                return EventRoute::PassThrough;
            }
            EventRoute::Act(OverlayIntent::ScrollWheel {
                pointer_view,
                dy,
                precise: event.hasPreciseScrollingDeltas(),
                command: event
                    .modifierFlags()
                    .contains(NSEventModifierFlags::Command),
            })
        }
        NSEventType::LeftMouseDown => {
            EventRoute::Act(OverlayIntent::LeftMouseDown { pointer_view })
        }
        NSEventType::LeftMouseDragged => {
            EventRoute::Act(OverlayIntent::LeftMouseDragged { pointer_view })
        }
        NSEventType::LeftMouseUp => EventRoute::Act(OverlayIntent::LeftMouseUp { pointer_view }),
        NSEventType::MouseMoved => EventRoute::Act(OverlayIntent::PointerMoved { pointer_view }),
        _ => EventRoute::PassThrough,
    }
}

fn overlay_intent_for_key_down(key_code: u16, pointer_view: NSPoint) -> Option<OverlayIntent> {
    match key_code {
        key::QUIT | key::ESCAPE => Some(OverlayIntent::Quit),
        key::FLASHLIGHT_TOGGLE => Some(OverlayIntent::ToggleFlashlight),
        key::RESET => Some(OverlayIntent::Reset { pointer_view }),
        key::ZOOM_IN => Some(OverlayIntent::ZoomIn),
        key::ZOOM_OUT => Some(OverlayIntent::ZoomOut),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_down_maps_quit_and_escape() {
        let p = NSPoint { x: 1.0, y: 2.0 };
        assert_eq!(
            overlay_intent_for_key_down(key::QUIT, p),
            Some(OverlayIntent::Quit)
        );
        assert_eq!(
            overlay_intent_for_key_down(key::ESCAPE, p),
            Some(OverlayIntent::Quit)
        );
    }

    #[test]
    fn key_down_reset_carries_pointer() {
        let p = NSPoint { x: 10.0, y: 20.0 };
        assert_eq!(
            overlay_intent_for_key_down(key::RESET, p),
            Some(OverlayIntent::Reset { pointer_view: p })
        );
    }

    #[test]
    fn key_down_maps_flashlight_and_zoom() {
        let p = NSPoint { x: 0.0, y: 0.0 };
        for (key_code, intent) in [
            (key::FLASHLIGHT_TOGGLE, OverlayIntent::ToggleFlashlight),
            (key::ZOOM_IN, OverlayIntent::ZoomIn),
            (key::ZOOM_OUT, OverlayIntent::ZoomOut),
        ] {
            assert_eq!(overlay_intent_for_key_down(key_code, p), Some(intent));
        }
    }

    #[test]
    fn key_down_unknown_yields_none() {
        assert_eq!(
            overlay_intent_for_key_down(0xFFFF, NSPoint { x: 0.0, y: 0.0 }),
            None
        );
    }
}
