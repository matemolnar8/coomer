//! Drives the real Overlay window, view and HUD through AppKit, without ever showing them. Needs
//! neither a display nor the window server, so it also runs over SSH and in CI.

use coomer::capture::CapturedDisplay;
use coomer::hud::{SETTLE_DELAY_SECS, hud_layout, presentation_frame};
use coomer::overlay::{self, CoomerView, CoomerWindow, Overlay};
use coomer::session::SessionSnapshot;
use objc2::rc::{Retained, Weak, autoreleasepool};
use objc2::runtime::{Bool, Imp, NSObject, Sel};
use objc2::{ClassType, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSApplication, NSEvent, NSEventMask, NSGraphicsContext,
    NSScreenSaverWindowLevel, NSView, NSWindowSharingType, NSWorkspace,
};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGBitmapContextGetData, CGColorSpace,
    CGContext, CGEvent, CGEventFlags, CGEventType, CGImage, CGImageAlphaInfo, CGMouseButton,
    CGScrollEventUnit,
};
use objc2_foundation::{
    MainThreadMarker, NSDate, NSDefaultRunLoopMode, NSNumber, NSObjectNSKeyValueCoding, NSPoint,
    NSRect, NSRunLoop, ns_string,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

const KEY_A: u16 = 0;
const KEY_FLASHLIGHT: u16 = 3;
const KEY_QUIT: u16 = 12;
const KEY_ZOOM_IN: u16 = 24;
const KEY_RESET: u16 = 29;

/// The captured display, with a notch.
const DISPLAY: NSRect = rect(0.0, 0.0, 1440.0, 900.0);
const TOP_LEFT_AREA: NSRect = rect(0.0, 868.0, 620.0, 32.0);
const TOP_RIGHT_AREA: NSRect = rect(820.0, 868.0, 620.0, 32.0);
const NOTCH_OFFSET: f64 = 18.0;

type Rgb = [u8; 3];
const LEFT: Rgb = [200, 0, 0];
const RIGHT: Rgb = [0, 0, 200];

type Test = fn(MainThreadMarker);

fn main() {
    let mtm = MainThreadMarker::new().expect("the test binary runs its tests on the main thread");
    let tests: [(&str, Test); 9] = [
        ("covers_the_screen", covers_the_screen),
        ("events_drive_the_session", events_drive_the_session),
        ("keeps_keys_from_appkit", keeps_keys_from_appkit),
        ("fade_in_washes_and_clears", fade_in_washes_and_clears),
        ("draws_zoom", draws_zoom),
        ("draws_flashlight", draws_flashlight),
        ("hud_settles_and_hides", hud_settles_and_hides),
        (
            "hud_makes_way_without_pointer_events",
            hud_makes_way_without_pointer_events,
        ),
        ("quit_stops_everything", quit_stops_everything),
    ];
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(60));
        eprintln!("timed out; if Quit is the running test, it left the app running");
        std::process::exit(1);
    });
    for (name, test) in tests {
        autoreleasepool(|_| test(mtm));
        println!("test {name} ... ok");
    }
}

fn covers_the_screen(mtm: MainThreadMarker) {
    let session = open(mtm, NSPoint::new(300.0, 200.0));

    assert_eq!(session.window.frame(), DISPLAY);
    assert_eq!(session.window.level(), NSScreenSaverWindowLevel);
    assert_ne!(session.window.sharingType(), NSWindowSharingType::None);
    assert!(session.window.canBecomeKeyWindow());
    assert!(session.window.acceptsMouseMovedEvents());
    assert!(!session.window.ignoresMouseEvents());
    assert!(!session.window.isVisible());
    assert_eq!(session.view.frame().size, DISPLAY.size);
    assert_eq!(session.snapshot().pointer_view, NSPoint::new(300.0, 200.0));
}

fn events_drive_the_session(mtm: MainThreadMarker) {
    let session = open(mtm, NSPoint::new(300.0, 200.0));
    let at = NSPoint::new(400.0, 300.0);

    session.send(&key(KEY_ZOOM_IN, true));
    assert!(session.snapshot().zoom > 1.0);
    session.send(&key(KEY_RESET, true));
    assert_eq!(session.snapshot().zoom, 1.0);

    session.send(&mouse(CGEventType::MouseMoved, at));
    assert_eq!(session.snapshot().pointer_view, at);
    session.send(&scroll(at, 5, false));
    let zoomed = session.snapshot();
    assert!(zoomed.zoom > 1.0);

    let drag_to = |x| {
        let to = NSPoint::new(x, 300.0);
        session.send(&mouse(CGEventType::LeftMouseDragged, to));
        session.snapshot().image_origin.x
    };
    session.send(&mouse(CGEventType::LeftMouseDown, at));
    assert_eq!(drag_to(390.0), zoomed.image_origin.x - 10.0);
    session.send(&mouse(CGEventType::LeftMouseUp, at));
    assert_eq!(drag_to(300.0), zoomed.image_origin.x - 10.0);

    session.send(&key(KEY_FLASHLIGHT, true));
    session.send(&scroll(at, 2, true));
    let flashlight = session.snapshot();
    assert_eq!(
        flashlight.flashlight_radius,
        zoomed.flashlight_radius + 24.0
    );
    assert_eq!(flashlight.zoom, zoomed.zoom);
}

fn keeps_keys_from_appkit(mtm: MainThreadMarker) {
    let session = open(mtm, NSPoint::new(300.0, 200.0));
    let at = NSPoint::new(400.0, 300.0);

    for key in [
        key(KEY_ZOOM_IN, true),
        key(KEY_ZOOM_IN, false),
        key(KEY_A, true),
    ] {
        assert!(session.view.handle_event(&key));
    }
    for pointer in [
        mouse(CGEventType::MouseMoved, at),
        mouse(CGEventType::LeftMouseDown, at),
        scroll(at, 5, false),
    ] {
        assert!(!session.view.handle_event(&pointer));
    }
}

fn fade_in_washes_and_clears(mtm: MainThreadMarker) {
    let session = open(mtm, NSPoint::new(300.0, 200.0));
    let canvas = Canvas::new(session.view.bounds().size);
    let at = NSPoint::new(100.0, 100.0);

    // 30% white over the Screenshot, from the first frame on.
    canvas.draw(&session.view);
    assert_near(canvas.pixel(at), [217, 77, 77]);

    finish_animations(mtm, &session.view);
    canvas.draw(&session.view);
    assert_eq!(canvas.pixel(at), LEFT);
}

fn draws_zoom(mtm: MainThreadMarker) {
    let session = open(mtm, NSPoint::new(300.0, 200.0));
    finish_animations(mtm, &session.view);
    let bounds = session.view.bounds().size;
    let canvas = Canvas::new(bounds);
    let anchor = NSPoint::new((bounds.width / 4.0).round(), 100.0);

    session.send(&scroll(anchor, 10, false));
    canvas.draw(&session.view);

    // The halves of the Screenshot met in the middle; 1.7x around the anchor moves that seam.
    let seam = anchor.x + (bounds.width / 2.0 - anchor.x) * 1.7;
    assert_eq!(canvas.pixel(NSPoint::new(seam - 3.0, 100.0)), LEFT);
    assert_eq!(canvas.pixel(NSPoint::new(seam + 3.0, 100.0)), RIGHT);
}

fn draws_flashlight(mtm: MainThreadMarker) {
    let pointer = NSPoint::new(300.0, 300.0);
    let session = open(mtm, pointer);
    finish_animations(mtm, &session.view);
    let canvas = Canvas::new(session.view.bounds().size);
    let radius = session.snapshot().flashlight_radius;

    session.overlay().display_link.setPaused(true);
    session.send(&key(KEY_FLASHLIGHT, true));
    assert!(!session.overlay().display_link.isPaused());
    finish_animations(mtm, &session.view);
    canvas.draw(&session.view);

    assert_eq!(canvas.pixel(pointer), LEFT);
    let edge = pointer.x + radius;
    assert_eq!(canvas.pixel(NSPoint::new(edge - 2.0, pointer.y)), LEFT);
    // 65% black.
    assert_near(
        canvas.pixel(NSPoint::new(edge + 2.0, pointer.y)),
        [70, 0, 0],
    );
}

fn hud_settles_and_hides(mtm: MainThreadMarker) {
    let session = open(mtm, NSPoint::new(100.0, 100.0));
    let bounds = session.view.bounds();
    let overlay = session.overlay();
    let hud = &overlay.hud;
    let home = |settled| hud_layout(bounds, settled, NOTCH_OFFSET);
    assert_eq!(hud.glass.frame(), home(false).glass_frame);

    run_for(Duration::from_secs_f64(SETTLE_DELAY_SECS + 0.1));
    assert_eq!(final_frame(&hud.glass), home(true).glass_frame);
    assert_eq!(final_frame(&hud.hint), home(true).hint_frame);
    assert_eq!(final_alpha(&hud.title), 0.0);

    let settled = home(true).glass_frame;
    let away = NSPoint::new(100.0, 100.0);
    for reduce_motion in [false, true] {
        set_reduce_motion(reduce_motion);
        for (pointer, hidden, alpha) in [(settled.origin, true, 0.0), (away, false, 1.0)] {
            session.send(&mouse(CGEventType::MouseMoved, pointer));
            assert_eq!(final_alpha(&hud.glass), alpha);
            assert_eq!(
                final_frame(&hud.glass),
                presentation_frame(bounds, settled, hidden, reduce_motion)
            );
        }
    }
}

fn hud_makes_way_without_pointer_events(mtm: MainThreadMarker) {
    let pill = hud_layout(DISPLAY, false, NOTCH_OFFSET).glass_frame;
    let alpha = |session: &Session| final_alpha(&session.overlay().hud.glass);
    let on_pill = NSPoint::new(pill.origin.x + 10.0, pill.origin.y + 10.0);
    let near_pill = NSPoint::new(on_pill.x, pill.origin.y - 100.0);

    let session = open(mtm, on_pill);
    assert_eq!(alpha(&session), 0.0);
    drop(session);

    let session = open(mtm, near_pill);
    session.send(&key(KEY_FLASHLIGHT, true));
    assert_eq!(alpha(&session), 1.0);
    finish_animations(mtm, &session.view);
    assert_eq!(alpha(&session), 0.0);
}

fn quit_stops_everything(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    let view: Weak<CoomerView> = autoreleasepool(|_| {
        let session = open(mtm, NSPoint::new(100.0, 100.0));
        app.postEvent_atStart(&key(KEY_QUIT, true), false);
        app.run();

        assert!(session.view.overlay().is_none());
        assert!(session.view.subviews().is_empty());
        Weak::from_retained(&session.view)
    });

    // The event monitor, the display link and the settle timer each keep the view alive.
    assert!(view.load().is_none(), "something still runs after Quit");
}

/// An open Overlay, closed on drop: a leftover one would take the next test's events.
struct Session {
    window: Retained<CoomerWindow>,
    view: Retained<CoomerView>,
}

impl Session {
    fn overlay(&self) -> Rc<Overlay> {
        self.view.overlay().expect("the session ended")
    }

    fn snapshot(&self) -> SessionSnapshot {
        self.overlay().snapshot()
    }

    /// Sends `event` through the app's own queue, to reach the Overlay's event monitor.
    fn send(&self, event: &NSEvent) {
        let app = NSApplication::sharedApplication(self.view.mtm());
        app.postEvent_atStart(event, true);
        let next = app
            .nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&NSDate::dateWithTimeIntervalSinceNow(1.0)),
                unsafe { NSDefaultRunLoopMode },
                true,
            )
            .expect("the posted event");
        app.sendEvent(&next);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.view.ivars().take();
    }
}

/// Opens the Overlay on `DISPLAY`. The Screenshot is `LEFT` on its left half, `RIGHT` on the other.
fn open(mtm: MainThreadMarker, pointer: NSPoint) -> Session {
    set_reduce_motion(false);
    let canvas = Canvas::new(DISPLAY.size);
    canvas.fill(0.0, LEFT);
    canvas.fill(DISPLAY.size.width / 2.0, RIGHT);
    let display = CapturedDisplay {
        screenshot: canvas.image(),
        frame: DISPLAY,
        top_left_area: TOP_LEFT_AREA,
        top_right_area: TOP_RIGHT_AREA,
        // The areas above must be enough to clear the notch.
        safe_area_top: 0.0,
    };
    let (window, view) = overlay::build(mtm, display, pointer).unwrap();
    Session { window, view }
}

/// Replaces the machine's Reduce Motion setting.
fn set_reduce_motion(enabled: bool) {
    type Getter = extern "C-unwind" fn(&NSWorkspace, Sel) -> Bool;
    extern "C-unwind" fn on(_: &NSWorkspace, _: Sel) -> Bool {
        Bool::YES
    }
    extern "C-unwind" fn off(_: &NSWorkspace, _: Sel) -> Bool {
        Bool::NO
    }
    let getter: Getter = if enabled { on } else { off };
    let method = NSWorkspace::class()
        .instance_method(sel!(accessibilityDisplayShouldReduceMotion))
        .unwrap();
    unsafe { method.set_implementation(std::mem::transmute::<Getter, Imp>(getter)) };
}

const fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), CGSize::new(width, height))
}

fn key(key_code: u16, down: bool) -> Retained<NSEvent> {
    ns_event(CGEvent::new_keyboard_event(None, key_code, down))
}

fn mouse(kind: CGEventType, at: NSPoint) -> Retained<NSEvent> {
    mouse_from_core_graphics(kind, event_location(at))
}

fn mouse_from_core_graphics(kind: CGEventType, at: CGPoint) -> Retained<NSEvent> {
    ns_event(CGEvent::new_mouse_event(
        None,
        kind,
        at,
        CGMouseButton::Left,
    ))
}

fn scroll(at: NSPoint, lines: i32, command: bool) -> Retained<NSEvent> {
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 1, lines, 0, 0);
    CGEvent::set_location(event.as_deref(), event_location(at));
    let flags = if command {
        CGEventFlags::MaskCommand
    } else {
        CGEventFlags::empty()
    };
    CGEvent::set_flags(event.as_deref(), flags);
    ns_event(event)
}

/// Core Graphics counts down from the top of the main display, wherever AppKit has that. Without a
/// display it is at 0.
fn event_location(at: NSPoint) -> CGPoint {
    let top = mouse_from_core_graphics(CGEventType::MouseMoved, CGPoint::ZERO).locationInWindow();
    CGPoint::new(at.x, top.y - at.y)
}

fn ns_event(event: Option<CFRetained<CGEvent>>) -> Retained<NSEvent> {
    NSEvent::eventWithCGEvent(&event.unwrap()).unwrap()
}

/// Where `view` is once its animations end. Without a display they never advance.
fn final_frame(view: &NSView) -> NSRect {
    view.animator().frame()
}

/// How opaque `view` is once its animations end. Asks by name, because the animator forwards this
/// getter and objc2 only calls methods it can find.
fn final_alpha(view: &NSView) -> f64 {
    let alpha = view.animator().valueForKey(ns_string!("alphaValue"));
    alpha.unwrap().downcast::<NSNumber>().unwrap().as_f64()
}

fn run_for(duration: Duration) {
    let end = NSDate::dateWithTimeIntervalSinceNow(duration.as_secs_f64());
    NSRunLoop::currentRunLoop().runUntilDate(&end);
}

struct FrameClock {
    now: Cell<f64>,
    paused: Cell<bool>,
}

define_class!(
    /// Stands in for the display link, which never fires for a window that isn't on screen.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = FrameClock]
    struct FakeDisplayLink;

    impl FakeDisplayLink {
        #[unsafe(method(timestamp))]
        fn timestamp(&self) -> f64 {
            self.ivars().now.get()
        }

        #[unsafe(method(targetTimestamp))]
        fn target_timestamp(&self) -> f64 {
            self.ivars().now.get()
        }

        #[unsafe(method(setPaused:))]
        fn set_paused(&self, paused: bool) {
            self.ivars().paused.set(paused);
        }
    }
);

/// Steps the view's animations until it pauses the display link.
fn finish_animations(mtm: MainThreadMarker, view: &CoomerView) {
    let this = FakeDisplayLink::alloc(mtm).set_ivars(FrameClock {
        now: Cell::new(0.0),
        paused: Cell::new(false),
    });
    let link: Retained<FakeDisplayLink> = unsafe { msg_send![super(this), init] };
    for _ in 0..200 {
        let _: () = unsafe { msg_send![view, stepAnimation: &*link] };
        if link.ivars().paused.get() {
            return;
        }
        link.ivars().now.set(link.ivars().now.get() + 1.0 / 60.0);
    }
    panic!("the display link keeps running with nothing to animate");
}

/// An RGBA bitmap to draw into and read back, with the origin at the bottom left.
struct Canvas {
    context: CFRetained<CGContext>,
    width: usize,
    height: usize,
}

impl Canvas {
    fn new(size: CGSize) -> Self {
        let (width, height) = (size.width as usize, size.height as usize);
        let context = unsafe {
            CGBitmapContextCreate(
                std::ptr::null_mut(),
                width,
                height,
                8,
                width * 4,
                CGColorSpace::new_device_rgb().as_deref(),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        };
        Self {
            context: context.unwrap(),
            width,
            height,
        }
    }

    /// Fills everything right of `x`.
    fn fill(&self, x: f64, color: Rgb) {
        let [r, g, b] = color.map(|channel| f64::from(channel) / 255.0);
        CGContext::set_rgb_fill_color(Some(&self.context), r, g, b, 1.0);
        let size = CGSize::new(self.width as f64, self.height as f64);
        CGContext::fill_rect(Some(&self.context), CGRect::new(CGPoint::new(x, 0.0), size));
    }

    fn image(&self) -> CFRetained<CGImage> {
        CGBitmapContextCreateImage(Some(&self.context)).unwrap()
    }

    /// Makes AppKit draw the lower part of `view`, below the HUD.
    fn draw(&self, view: &CoomerView) {
        let context = NSGraphicsContext::graphicsContextWithCGContext_flipped(&self.context, false);
        let below_hud = NSRect::new(
            NSPoint::ZERO,
            CGSize::new(self.width as f64, self.height as f64 / 2.0),
        );
        view.displayRectIgnoringOpacity_inContext(below_hud, &context);
    }

    fn pixel(&self, at: NSPoint) -> Rgb {
        let (x, y) = (at.x as usize, at.y as usize);
        assert!(x < self.width && y < self.height);
        let data = CGBitmapContextGetData(Some(&self.context)).cast::<u8>();
        let start = ((self.height - 1 - y) * self.width + x) * 4;
        std::array::from_fn(|channel| unsafe { *data.add(start + channel) })
    }
}

fn assert_near(actual: Rgb, expected: Rgb) {
    let near = std::iter::zip(actual, expected).all(|(a, e)| a.abs_diff(e) <= 2);
    assert!(near, "{actual:?} is not close to {expected:?}");
}
