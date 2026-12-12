//! Mimicub 한국 전통탈 스타일 은빛 장산범(`assets/mimicub-logo.svg`) 벡터 로고 렌더러.
//!
//! 하회탈·민화 호랑이탈의 둥근 조각 윤곽, 먹선 붓터치 눈썹·이마 王 문양,
//! 반달 모양의 기묘한 웃는 눈구멍, 팔자 주름과 턱선까지 곡선으로 렌더링합니다.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Shape, Stroke, Vec2};

/// 2차 베지어 곡선(p0 -> ctrl -> p2)을 부드러운 점 배열로 샘플링합니다.
fn quad_curve(p0: Pos2, ctrl: Pos2, p2: Pos2, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let inv = 1.0 - t;
            Pos2::new(
                inv * inv * p0.x + 2.0 * inv * t * ctrl.x + t * t * p2.x,
                inv * inv * p0.y + 2.0 * inv * t * ctrl.y + t * t * p2.y,
            )
        })
        .collect()
}

/// `crates/app/assets/mimicub-logo.svg`와 동일한 은빛 전통탈 장산범 로고를 그립니다.
pub fn draw_tiger_logo(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    let scale = size / 128.0;
    let p = |x: f32, y: f32| Pos2::new(rect.min.x + x * scale, rect.min.y + y * scale);

    let bg = Color32::from_rgb(12, 17, 29);
    let silver_rim = Color32::from_rgb(203, 213, 225);
    let tal_base = Color32::from_rgb(226, 232, 240);
    let tal_highlight = Color32::from_rgb(245, 248, 252);
    let tal_shade = Color32::from_rgb(168, 181, 198);
    let ink = Color32::from_rgb(22, 30, 46);
    let fold = Color32::from_rgb(71, 85, 105);
    let cutout = Color32::from_rgb(9, 13, 22);
    let spirit_cyan = Color32::from_rgb(125, 211, 252);

    // 짙은 흑칠 배경 + 은빛 테두리
    painter.rect(
        rect.shrink(2.0 * scale),
        CornerRadius::same((26.0 * scale).round() as u8),
        bg,
        Stroke::new(2.2 * scale, silver_rim),
        egui::StrokeKind::Inside,
    );

    // 탈 양옆 은청색 음파/탈끈 장식
    let wave_stroke = Stroke::new(2.3 * scale, spirit_cyan);
    painter.add(Shape::line(
        quad_curve(p(21.0, 50.0), p(10.0, 64.0), p(21.0, 78.0), 8),
        wave_stroke,
    ));
    painter.add(Shape::line(
        quad_curve(p(107.0, 50.0), p(118.0, 64.0), p(107.0, 78.0), 8),
        wave_stroke,
    ));

    // 민화 호랑이 느낌의 도톰하고 둥근 귀
    painter.circle_filled(p(33.0, 32.0), 11.5 * scale, tal_base);
    painter.circle_stroke(p(33.0, 32.0), 11.5 * scale, Stroke::new(2.0 * scale, ink));
    painter.circle_filled(p(33.0, 32.0), 5.0 * scale, fold);

    painter.circle_filled(p(95.0, 32.0), 11.5 * scale, tal_base);
    painter.circle_stroke(p(95.0, 32.0), 11.5 * scale, Stroke::new(2.0 * scale, ink));
    painter.circle_filled(p(95.0, 32.0), 5.0 * scale, fold);

    // 전통탈 본체 (둥근 이마 + 도톰한 광대 + 부드럽게 떨어지는 턱)
    let mut outline = Vec::new();
    outline.extend(quad_curve(p(64.0, 20.0), p(100.0, 22.0), p(102.0, 58.0), 8));
    outline.extend(quad_curve(p(102.0, 58.0), p(98.0, 92.0), p(64.0, 110.0), 8));
    outline.extend(quad_curve(p(64.0, 110.0), p(30.0, 92.0), p(26.0, 58.0), 8));
    outline.extend(quad_curve(p(26.0, 58.0), p(28.0, 22.0), p(64.0, 20.0), 8));
    painter.add(Shape::convex_polygon(
        outline.clone(),
        tal_base,
        Stroke::new(2.2 * scale, ink),
    ));

    // 이마·광대 은빛 하이라이트 부조
    painter.circle_filled(p(64.0, 52.0), 22.0 * scale, tal_highlight);
    painter.circle_filled(p(44.0, 68.0), 10.0 * scale, tal_shade);
    painter.circle_filled(p(84.0, 68.0), 10.0 * scale, tal_shade);
    painter.circle_filled(p(45.0, 66.0), 8.5 * scale, tal_base);
    painter.circle_filled(p(83.0, 66.0), 8.5 * scale, tal_base);

    // 이마 전통 먹선 호랑이 王 문양
    let stripe = Stroke::new(2.8 * scale, ink);
    painter.add(Shape::line(
        quad_curve(p(52.0, 30.0), p(64.0, 33.0), p(76.0, 30.0), 6),
        stripe,
    ));
    painter.add(Shape::line(
        quad_curve(p(55.0, 37.0), p(64.0, 40.0), p(73.0, 37.0), 6),
        Stroke::new(2.4 * scale, ink),
    ));
    painter.line_segment([p(64.0, 26.0), p(64.0, 43.0)], stripe);

    // 굵은 전통 붓터치 눈썹
    let brow = Stroke::new(3.8 * scale, ink);
    painter.add(Shape::line(
        quad_curve(p(33.0, 49.0), p(45.0, 39.0), p(58.0, 49.0), 8),
        brow,
    ));
    painter.add(Shape::line(
        quad_curve(p(95.0, 49.0), p(83.0, 39.0), p(70.0, 49.0), 8),
        brow,
    ));

    // 하회탈식 반달 웃는 눈구멍 + 차가운 푸른 안광
    let mut left_eye = quad_curve(p(36.0, 58.0), p(47.0, 49.0), p(57.0, 58.0), 6);
    left_eye.extend(quad_curve(p(57.0, 58.0), p(47.0, 63.0), p(36.0, 58.0), 6));
    painter.add(Shape::convex_polygon(left_eye, cutout, Stroke::NONE));
    painter.circle_filled(p(47.0, 57.0), 2.3 * scale, spirit_cyan);

    let mut right_eye = quad_curve(p(92.0, 58.0), p(81.0, 49.0), p(71.0, 58.0), 6);
    right_eye.extend(quad_curve(p(71.0, 58.0), p(81.0, 63.0), p(92.0, 58.0), 6));
    painter.add(Shape::convex_polygon(right_eye, cutout, Stroke::NONE));
    painter.circle_filled(p(81.0, 57.0), 2.3 * scale, spirit_cyan);

    // 전통탈 특유의 팔자 주름선
    let fold_stroke = Stroke::new(2.3 * scale, fold);
    painter.add(Shape::line(
        quad_curve(p(31.0, 68.0), p(37.0, 79.0), p(44.0, 88.0), 6),
        fold_stroke,
    ));
    painter.add(Shape::line(
        quad_curve(p(97.0, 68.0), p(91.0, 79.0), p(84.0, 88.0), 6),
        fold_stroke,
    ));

    // 뭉툭하고 입체적인 전통탈 콧방울
    painter.add(Shape::convex_polygon(
        vec![
            p(64.0, 53.0),
            p(72.0, 70.0),
            p(71.0, 76.0),
            p(64.0, 77.0),
            p(57.0, 76.0),
            p(56.0, 70.0),
        ],
        tal_shade,
        Stroke::new(2.0 * scale, ink),
    ));

    // 하회탈 특유의 활짝 웃는 기묘한 입매 + 은빛 송곳니
    let mut mouth = quad_curve(p(43.0, 84.0), p(64.0, 99.0), p(85.0, 84.0), 8);
    mouth.extend(quad_curve(p(85.0, 84.0), p(64.0, 90.0), p(43.0, 84.0), 8));
    painter.add(Shape::convex_polygon(
        mouth,
        cutout,
        Stroke::new(1.5 * scale, ink),
    ));
    painter.add(Shape::convex_polygon(
        vec![p(50.0, 86.0), p(53.0, 92.0), p(56.0, 87.0)],
        tal_highlight,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![p(78.0, 86.0), p(75.0, 92.0), p(72.0, 87.0)],
        tal_highlight,
        Stroke::NONE,
    ));

    // 하회탈 턱 분할 주름선
    painter.add(Shape::line(
        quad_curve(p(52.0, 100.0), p(64.0, 104.0), p(76.0, 100.0), 6),
        Stroke::new(2.0 * scale, fold),
    ));

    response
}
