use crate::{capture, overlay, permissions, pidfile};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEvent};
use objc2_foundation::MainThreadMarker;
use std::path::Path;

pub fn run() -> Result<(), String> {
    let home = std::env::var_os("HOME").ok_or("HOME not set")?;
    // Held until this Overlay Session ends.
    let _running = pidfile::replace_running_session(Path::new(&home))
        .map_err(|e| format!("could not replace the running session: {e}"))?;

    let mtm = MainThreadMarker::new().ok_or("coomer must run on the main thread")?;

    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    if !permissions::ensure_screen_capture_access(mtm, &app) {
        println!("Screen Recording permission not granted");
        return Ok(());
    }

    let display = capture::capture_display(mtm, NSEvent::mouseLocation())?;
    // The Pointer may have moved during the capture.
    let (window, view) = overlay::build(mtm, display, NSEvent::mouseLocation())?;

    #[allow(deprecated)]
    {
        app.activateIgnoringOtherApps(true);
    }
    window.makeKeyAndOrderFront(None);
    let _ = window.makeFirstResponder(Some(&*view));
    view.setNeedsDisplay(true);

    app.run();
    Ok(())
}
