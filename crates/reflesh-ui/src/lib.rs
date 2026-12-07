#![forbid(unsafe_code)]

mod output;

pub use output::{OutputDecision, OutputPlan, resolve_output};

use egui::{Rect, Vec2};

pub fn fit_rect(content: Vec2, target: Rect) -> Rect {
    if content.x <= 0.0 || content.y <= 0.0 {
        return target;
    }
    let scale = (target.width() / content.x).min(target.height() / content.y);
    Rect::from_center_size(target.center(), content * scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect, Vec2, pos2};

    fn target() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(1000.0, 1000.0))
    }

    #[test]
    fn wide_image_is_letterboxed() {
        let fitted = fit_rect(Vec2::new(1920.0, 1080.0), target());
        assert!((fitted.width() - 1000.0).abs() < 0.01);
        assert!((fitted.height() - 562.5).abs() < 0.01);
        assert!((fitted.center().x - 500.0).abs() < 0.01);
        assert!((fitted.center().y - 500.0).abs() < 0.01);
    }

    #[test]
    fn tall_image_is_pillarboxed() {
        let fitted = fit_rect(Vec2::new(1080.0, 1920.0), target());
        assert!((fitted.width() - 562.5).abs() < 0.01);
        assert!((fitted.height() - 1000.0).abs() < 0.01);
        assert!((fitted.center().x - 500.0).abs() < 0.01);
    }

    #[test]
    fn same_aspect_fills_the_target() {
        let target = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(1600.0, 900.0));
        let fitted = fit_rect(Vec2::new(1600.0, 900.0), target);
        assert!((fitted.width() - 1600.0).abs() < 0.01);
        assert!((fitted.height() - 900.0).abs() < 0.01);
    }

    #[test]
    fn empty_content_falls_back_to_target() {
        assert_eq!(fit_rect(Vec2::ZERO, target()), target());
    }
}
