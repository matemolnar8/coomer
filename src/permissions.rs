use objc2_app_kit::{NSAlert, NSAlertStyle, NSApplication};
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};
use objc2_foundation::{MainThreadMarker, NSString};

/// Asks for Screen Recording Permission if coomer doesn't have it. Returns whether it does now.
pub fn ensure_screen_capture_access(mtm: MainThreadMarker, app: &NSApplication) -> bool {
    if CGPreflightScreenCaptureAccess() {
        return true;
    }

    #[allow(deprecated)]
    {
        app.activateIgnoringOtherApps(true);
    }

    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str("Screen Recording required"));
    alert.setInformativeText(&NSString::from_str(
        "Coomer will now request screen recording permission. If you chose Deny in the system prompt, enable Screen Recording for this app in \
         System Settings → Privacy & Security → Screen Recording.",
    ));
    alert.setAlertStyle(NSAlertStyle::Warning);
    alert.addButtonWithTitle(&NSString::from_str("OK"));

    let _ = alert.runModal();

    CGRequestScreenCaptureAccess()
}
