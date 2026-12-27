use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGContext, CGImage};

use crate::session::SessionSnapshot;

pub fn draw_session(
    cg_ctx: &CGContext,
    bounds: CGRect,
    screenshot: &CGImage,
    session: &SessionSnapshot,
) {
    let c = Some(cg_ctx);
    let scaled = CGRect::new(
        session.image_origin,
        CGSize::new(
            bounds.size.width * session.zoom,
            bounds.size.height * session.zoom,
        ),
    );
    CGContext::draw_image(c, scaled, Some(screenshot));

    let fade_progress = session.fade_in_progress.clamp(0.0, 1.0);
    if fade_progress < 1.0 {
        CGContext::set_rgb_fill_color(c, 1.0, 1.0, 1.0, 0.3 * (1.0 - fade_progress));
        CGContext::begin_path(c);
        CGContext::add_rect(c, bounds);
        CGContext::fill_path(c);
    }

    let progress = session.flashlight_progress.clamp(0.0, 1.0);
    if progress > 0.0 {
        let radius = session.drawn_flashlight_radius();
        let pointer = session.pointer_view;
        let hole = CGRect::new(
            CGPoint::new(pointer.x - radius, pointer.y - radius),
            CGSize::new(radius * 2.0, radius * 2.0),
        );
        CGContext::save_g_state(c);
        CGContext::set_rgb_fill_color(c, 0.0, 0.0, 0.0, 0.65 * progress);
        CGContext::begin_path(c);
        CGContext::add_rect(c, bounds);
        CGContext::add_ellipse_in_rect(c, hole);
        CGContext::eo_fill_path(c);
        CGContext::restore_g_state(c);
    }
}
