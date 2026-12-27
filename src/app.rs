use crate::capture;
use crate::input;
use crate::overlay::{self, OverlayInputSink};
use crate::permissions;
use crate::pidfile;
use crate::session::OverlaySession;
use objc2_app_kit::NSApplication;
use objc2_foundation::MainThreadMarker;
use std::path::Path;

pub fn run() -> Result<(), String> {
    let home = std::env::var_os("HOME").ok_or("HOME not set")?;
    // Held until this Overlay Session ends.
    let _running = pidfile::replace_running_session(Path::new(&home))
        .map_err(|e| format!("could not replace the running session: {e}"))?;

    let mtm = MainThreadMarker::new().ok_or("coomer must run on the main thread")?;

    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(objc2_app_kit::NSApplicationActivationPolicy::Accessory);
    if !permissions::ensure_screen_capture_access(mtm, &app) {
        println!("Screen Recording permission not granted");
        return Ok(());
    }

    let mouse = objc2_app_kit::NSEvent::mouseLocation();
    let display = capture::capture_display(mtm, mouse)?;
    let (window, view) = overlay::spawn_window(mtm, &display.screen, display.screen.frame())?;

    {
        let wp = window.convertPointFromScreen(mouse);
        let vp = view.convertPoint_fromView(wp, None);
        overlay::start_session(OverlaySession::new(display.screenshot, vp));
        overlay::refresh_hud_visibility();
    }

    let view_ns = overlay::retained_content_ns_view(&view);
    let sink = OverlayInputSink::new(mtm, window.clone(), view.clone());
    let _monitor = input::install_overlay_monitor(mtm, view_ns, sink);

    #[allow(deprecated)]
    {
        app.activateIgnoringOtherApps(true);
    }
    window.makeKeyAndOrderFront(None);
    let _ = window.makeFirstResponder(Some(&*view));
    view.setNeedsDisplay(true);

    app.run();

    overlay::clear_session();
    Ok(())
}
