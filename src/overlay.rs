//! The Overlay's window and view, and the Overlay Session they show.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSAutoresizingMaskOptions, NSBackingStoreType, NSColor, NSEvent,
    NSGraphicsContext, NSScreenSaverWindowLevel, NSView, NSWindow, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGImage;
use objc2_foundation::{
    MainThreadMarker, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSTimer,
};
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};
use std::cell::{Cell, RefCell};
use std::ptr::{self, NonNull};
use std::rc::Rc;

use crate::capture::CapturedDisplay;
use crate::hud::{self, Hud};
use crate::input::{self, EventRoute, OverlayIntent};
use crate::render;
use crate::session::{OverlaySession, SessionOutcome, SessionSnapshot};

/// One Overlay Session and everything that keeps it going. Dropping it stops all of that.
pub struct Overlay {
    session: Cell<OverlaySession>,
    screenshot: CFRetained<CGImage>,
    pub hud: Hud,
    pub display_link: Retained<CADisplayLink>,
    settle_timer: Retained<NSTimer>,
    event_monitor: Retained<AnyObject>,
}

impl Overlay {
    pub fn snapshot(&self) -> SessionSnapshot {
        self.session.get().snapshot()
    }

    fn update_session<R>(&self, f: impl FnOnce(&mut OverlaySession) -> R) -> R {
        let mut session = self.session.get();
        let result = f(&mut session);
        self.session.set(session);
        result
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe { NSEvent::removeMonitor(&self.event_monitor) };
        self.display_link.invalidate();
        self.settle_timer.invalidate();
        self.hud.glass.removeFromSuperview();
    }
}

define_class!(
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    pub struct CoomerWindow;

    impl CoomerWindow {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }

    unsafe impl NSObjectProtocol for CoomerWindow {}
);

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<Option<Rc<Overlay>>>]
    pub struct CoomerView;

    impl CoomerView {
        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            false
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _rect: NSRect) {
            let Some(overlay) = self.overlay() else {
                return;
            };
            let Some(ns_ctx) = NSGraphicsContext::currentContext() else {
                return;
            };
            let cg_ctx = ns_ctx.CGContext();
            render::draw_session(
                &cg_ctx,
                self.bounds(),
                &overlay.screenshot,
                &overlay.snapshot(),
            );
        }

        #[unsafe(method(stepAnimation:))]
        fn step_animation(&self, display_link: &CADisplayLink) {
            let Some(overlay) = self.overlay() else {
                return;
            };
            let frame_timestamp = display_link.targetTimestamp();
            let fallback_delta_secs = frame_timestamp - display_link.timestamp();
            let animating = overlay
                .update_session(|session| session.step_animation(frame_timestamp, fallback_delta_secs));
            overlay.hud.refresh(self.bounds(), &overlay.snapshot());
            self.setNeedsDisplay(true);
            if !animating {
                display_link.setPaused(true);
            }
        }
    }

    unsafe impl NSObjectProtocol for CoomerView {}
);

impl CoomerView {
    /// The Overlay it shows, until the user quits.
    ///
    /// Hands out a reference instead of a borrow, because AppKit may call back into the view while
    /// one of its methods is still running.
    pub fn overlay(&self) -> Option<Rc<Overlay>> {
        self.ivars().borrow().clone()
    }

    /// Applies one event from the local monitor. Returns whether to swallow it.
    pub fn handle_event(&self, event: &NSEvent) -> bool {
        match input::route_event(event, self) {
            EventRoute::Act(intent) => self.apply_intent(intent),
            EventRoute::Swallow => true,
            EventRoute::PassThrough => false,
        }
    }

    /// Applies `intent` to the Overlay Session. Returns whether to swallow the event behind it.
    fn apply_intent(&self, intent: OverlayIntent) -> bool {
        let Some(overlay) = self.overlay() else {
            return false;
        };
        let bounds = self.bounds();
        let outcome = overlay.update_session(|session| session.handle(intent, bounds));
        if outcome == SessionOutcome::Quit {
            self.quit();
            return true;
        }

        if outcome == SessionOutcome::Animate {
            overlay.display_link.setPaused(false);
        }
        overlay.hud.refresh(bounds, &overlay.snapshot());
        self.setNeedsDisplay(true);
        outcome != SessionOutcome::PassThrough
    }

    /// Ends the Overlay Session and makes `NSApplication::run` return.
    fn quit(&self) {
        self.ivars().take();
        if let Some(window) = self.window() {
            window.orderOut(None);
        }
        NSApplication::sharedApplication(self.mtm()).stop(None);
    }
}

/// Makes the Overlay over the captured display, without showing it. `pointer` is in AppKit's
/// screen coordinates.
pub fn build(
    mtm: MainThreadMarker,
    display: CapturedDisplay,
    pointer: NSPoint,
) -> Result<(Retained<CoomerWindow>, Retained<CoomerView>), String> {
    let window = make_window(mtm, display.screen.frame())?;
    let view = make_view(mtm, &window)?;
    window.setContentView(Some(&view));
    window.makeFirstResponder(Some(&view));

    let hud = Hud::mount(mtm, &view, &display.screen);
    let pointer_view = view.convertPoint_fromView(window.convertPointFromScreen(pointer), None);
    let session = OverlaySession::new(pointer_view);
    hud.refresh(view.bounds(), &session.snapshot());

    let event_monitor = add_event_monitor(&view)?;
    let overlay = Overlay {
        session: Cell::new(session),
        screenshot: display.screenshot,
        hud,
        display_link: start_display_link(&view),
        settle_timer: schedule_settle(&view),
        event_monitor,
    };
    view.ivars().replace(Some(Rc::new(overlay)));
    Ok((window, view))
}

fn make_window(mtm: MainThreadMarker, frame: NSRect) -> Result<Retained<CoomerWindow>, String> {
    let this = CoomerWindow::alloc(mtm).set_ivars(());
    let window: Option<Retained<CoomerWindow>> = unsafe {
        msg_send![
            super(this),
            initWithContentRect: frame,
            styleMask: NSWindowStyleMask::Borderless,
            backing: NSBackingStoreType::Buffered,
            defer: false,
        ]
    };
    let window = window.ok_or("initWithContentRect failed for CoomerWindow")?;

    window.setFrame_display(frame, false);
    window.setLevel(NSScreenSaverWindowLevel);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.setIgnoresMouseEvents(false);
    window.setAcceptsMouseMovedEvents(true);
    Ok(window)
}

fn make_view(mtm: MainThreadMarker, window: &CoomerWindow) -> Result<Retained<CoomerView>, String> {
    let frame = NSRect::new(NSPoint::ZERO, window.frame().size);
    let this = CoomerView::alloc(mtm).set_ivars(RefCell::new(None));
    let view: Option<Retained<CoomerView>> =
        unsafe { msg_send![super(this), initWithFrame: frame] };
    let view = view.ok_or("CoomerView init failed")?;
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    Ok(view)
}

fn start_display_link(view: &CoomerView) -> Retained<CADisplayLink> {
    let display_link = unsafe { view.displayLinkWithTarget_selector(view, sel!(stepAnimation:)) };
    display_link.setPreferredFrameRateRange(CAFrameRateRange::new(60.0, 120.0, 120.0));
    unsafe {
        display_link.addToRunLoop_forMode(&NSRunLoop::currentRunLoop(), NSRunLoopCommonModes);
    }
    display_link
}

fn schedule_settle(view: &Retained<CoomerView>) -> Retained<NSTimer> {
    let view = view.clone();
    let settle = block2::RcBlock::new(move |_timer: NonNull<NSTimer>| {
        if let Some(overlay) = view.overlay() {
            overlay.hud.settle(view.bounds());
        }
    });
    unsafe {
        NSTimer::scheduledTimerWithTimeInterval_repeats_block(
            hud::SETTLE_DELAY_SECS,
            false,
            &settle,
        )
    }
}

fn add_event_monitor(view: &Retained<CoomerView>) -> Result<Retained<AnyObject>, String> {
    let view = view.clone();
    let handler = block2::RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        if view.handle_event(unsafe { event.as_ref() }) {
            ptr::null_mut()
        } else {
            event.as_ptr()
        }
    });
    let monitor = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(input::local_monitor_mask(), &handler)
    };
    monitor.ok_or_else(|| "AppKit refused the event monitor".into())
}
