use objc2_app_kit::NSScreen;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGDirectDisplayID, CGImage};
use objc2_foundation::{MainThreadMarker, NSMouseInRect, NSNumber, NSPoint, NSRect, ns_string};

/// A Screenshot and the display it shows. Rectangles are in AppKit's screen coordinates.
pub struct CapturedDisplay {
    pub screenshot: CFRetained<CGImage>,
    pub frame: NSRect,
    /// The usable areas beside the notch.
    pub top_left_area: NSRect,
    pub top_right_area: NSRect,
    pub safe_area_top: f64,
}

/// Captures the display under `pointer`, given in AppKit's screen coordinates.
pub fn capture_display(mtm: MainThreadMarker, pointer: NSPoint) -> Result<CapturedDisplay, String> {
    let screens = NSScreen::screens(mtm);
    let screen = screens
        .iter()
        .find(|screen| is_under_pointer(screen.frame(), pointer))
        .or_else(|| screens.firstObject())
        .ok_or("no NSScreen")?;
    let display_id = display_id(&screen).ok_or("no display id in NSScreen deviceDescription")?;
    #[allow(deprecated)]
    let screenshot = objc2_core_graphics::CGDisplayCreateImage(display_id).ok_or(
        "CGDisplayCreateImage returned null (grant Screen Recording to coomer in System Settings)",
    )?;
    Ok(CapturedDisplay {
        screenshot,
        frame: screen.frame(),
        top_left_area: screen.auxiliaryTopLeftArea(),
        top_right_area: screen.auxiliaryTopRightArea(),
        safe_area_top: screen.safeAreaInsets().top,
    })
}

/// AppKit's pointer sits on the top edge of the pixel it is over, so the top edge of a screen
/// belongs to it and the bottom edge to the screen below.
fn is_under_pointer(screen_frame: NSRect, pointer: NSPoint) -> bool {
    NSMouseInRect(pointer, screen_frame, false)
}

fn display_id(screen: &NSScreen) -> Option<CGDirectDisplayID> {
    let number = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))?;
    Some(number.downcast_ref::<NSNumber>()?.as_u32())
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::NSSize;

    fn frame(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn stacked_screens_each_get_their_own_pointer() {
        // A laptop screen with two monitors stacked on its right.
        let screens = [
            frame(0.0, 0.0, 2048.0, 1280.0),
            frame(2048.0, 640.0, 1920.0, 1080.0),
            frame(2048.0, -440.0, 1920.0, 1080.0),
        ];
        let screen_under = |x, y| {
            screens
                .iter()
                .position(|screen| is_under_pointer(*screen, NSPoint::new(x, y)))
        };

        assert_eq!(screen_under(1000.0, 600.0), Some(0));
        assert_eq!(screen_under(3000.0, 1200.0), Some(1));
        assert_eq!(screen_under(3000.0, 0.0), Some(2));
        // The top pixel row of the lower monitor, where the two frames touch.
        assert_eq!(screen_under(3000.0, 640.0), Some(2));
    }
}
