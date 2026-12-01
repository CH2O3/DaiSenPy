use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggled(self) -> Self {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        }
    }
}

/// Atelier Studio デザインシステムのカラートークン
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg_canvas: Color32,
    pub bg_bar: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_control: Color32,
    pub bg_control_hover: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_text: Color32,
    pub pin_active_bg: Color32,
    pub pin_active_fg: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                bg_canvas: Color32::from_rgb(17, 19, 23),
                bg_bar: Color32::from_rgb(23, 25, 31),
                bg_sidebar: Color32::from_rgb(26, 29, 36),
                bg_card: Color32::from_rgb(33, 37, 46),
                bg_control: Color32::from_rgb(42, 47, 58),
                bg_control_hover: Color32::from_rgb(52, 58, 72),
                border_subtle: Color32::from_rgb(48, 53, 66),
                border_strong: Color32::from_rgb(66, 73, 90),
                text_primary: Color32::from_rgb(236, 239, 244),
                text_secondary: Color32::from_rgb(162, 170, 186),
                text_muted: Color32::from_rgb(112, 120, 138),
                accent: Color32::from_rgb(64, 120, 235),
                accent_hover: Color32::from_rgb(84, 136, 245),
                accent_text: Color32::WHITE,
                pin_active_bg: Color32::from_rgb(214, 102, 64),
                pin_active_fg: Color32::WHITE,
            },
            ThemeMode::Light => Self {
                bg_canvas: Color32::from_rgb(229, 227, 222),
                bg_bar: Color32::from_rgb(248, 247, 244),
                bg_sidebar: Color32::from_rgb(242, 240, 235),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_control: Color32::from_rgb(240, 239, 235),
                bg_control_hover: Color32::from_rgb(229, 227, 221),
                border_subtle: Color32::from_rgb(222, 219, 212),
                border_strong: Color32::from_rgb(196, 192, 184),
                text_primary: Color32::from_rgb(24, 27, 34),
                text_secondary: Color32::from_rgb(88, 94, 108),
                text_muted: Color32::from_rgb(134, 140, 154),
                accent: Color32::from_rgb(42, 96, 208),
                accent_hover: Color32::from_rgb(33, 80, 182),
                accent_text: Color32::WHITE,
                pin_active_bg: Color32::from_rgb(204, 86, 48),
                pin_active_fg: Color32::WHITE,
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };

    visuals.panel_fill = p.bg_sidebar;
    visuals.window_fill = p.bg_card;
    visuals.extreme_bg_color = p.bg_canvas;
    visuals.faint_bg_color = p.bg_control;
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_text);

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    visuals.widgets.inactive.bg_fill = p.bg_control;
    visuals.widgets.inactive.weak_bg_fill = p.bg_control;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = p.bg_control_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_control_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.weak_bg_fill = p.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.accent_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.window_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.window_corner_radius = CornerRadius::same(10);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(7.0, 5.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.slider_width = 148.0;
    style.spacing.interact_size.y = 22.0;
    ctx.set_style(style);

    p
}

pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 9))
}

pub fn bar_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.bg_bar)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .inner_margin(Margin::symmetric(14, 8))
}

pub fn section_header(ui: &mut egui::Ui, p: &Palette, step: &str, title: &str) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(step)
                .size(10.5)
                .strong()
                .color(p.accent),
        );
        ui.label(
            egui::RichText::new(title)
                .size(13.5)
                .strong()
                .color(p.text_primary),
        );
    });
    ui.add_space(2.0);
}

/// カスタムベクターアイコンの種類（絵文字依存・文字化けを完全排除）
#[derive(Clone, Copy)]
pub enum IconKind {
    Sliders,
    Frame,
    Pin,
    Popout,
    Sun,
    Moon,
    Folder,
    Layers,
    Image,
    Package,
}

/// ベクターアイコン付きのクリーンなツールバー／アクションボタン
pub fn icon_button(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: IconKind,
    label: &str,
    active: bool,
    primary: bool,
    full_width: bool,
) -> egui::Response {
    let height = if primary { 32.0 } else { 26.0 };
    let font_size = if primary { 13.0 } else { 12.2 };
    let font_id = egui::FontId::proportional(font_size);

    let galley = ui.painter().layout_no_wrap(label.to_owned(), font_id, Color32::PLACEHOLDER);
    let icon_size = 14.0;
    let gap = 7.0;
    let pad_x = if primary { 14.0 } else { 10.0 };
    let desired_w = if full_width {
        ui.available_width()
    } else {
        pad_x * 2.0 + icon_size + gap + galley.size().x
    };

    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(desired_w, height), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let enabled = ui.is_enabled();

        let (bg, border, fg) = if !enabled {
            (p.bg_control, p.border_subtle, p.text_muted)
        } else if primary {
            let bg = if hovered { p.accent_hover } else { p.accent };
            (bg, bg, p.accent_text)
        } else if active {
            (p.accent, p.accent, p.accent_text)
        } else if hovered {
            (p.bg_control_hover, p.border_strong, p.text_primary)
        } else {
            (p.bg_control, p.border_subtle, p.text_primary)
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(7),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let content_w = icon_size + gap + galley.size().x;
        let start_x = if full_width && primary {
            rect.center().x - content_w * 0.5
        } else {
            rect.left() + pad_x
        };

        let icon_rect = Rect::from_center_size(
            Pos2::new(start_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        draw_icon(painter, icon_rect, icon, fg);

        let text_pos = Pos2::new(
            start_x + icon_size + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(text_pos, galley, fg);
    }

    response
}

/// 最前面固定専用トグルボタン（ON時にウォームアクセントで強調）
pub fn pin_toggle_button(ui: &mut egui::Ui, p: &Palette, pinned: bool) -> egui::Response {
    let label = if pinned { "最前面固定: ON" } else { "最前面固定: OFF" };
    let font_id = egui::FontId::proportional(12.2);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font_id, Color32::PLACEHOLDER);
    let icon_size = 14.0;
    let gap = 6.0;
    let pad_x = 10.0;
    let desired_w = pad_x * 2.0 + icon_size + gap + galley.size().x;

    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(desired_w, 26.0), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (bg, border, fg) = if pinned {
            (p.pin_active_bg, p.pin_active_bg, p.pin_active_fg)
        } else if hovered {
            (p.bg_control_hover, p.border_strong, p.text_primary)
        } else {
            (p.bg_control, p.border_subtle, p.text_secondary)
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(7),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + pad_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        draw_icon(painter, icon_rect, IconKind::Pin, fg);

        let text_pos = Pos2::new(
            rect.left() + pad_x + icon_size + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(text_pos, galley, fg);
    }

    response
}

pub fn draw_icon(painter: &egui::Painter, rect: Rect, kind: IconKind, color: Color32) {
    let s = Stroke::new(1.4_f32, color);
    let r = rect.shrink(1.0);
    let c = r.center();
    let w = r.width();
    let h = r.height();

    match kind {
        IconKind::Sliders => {
            for (i, knob_t) in [(0.22, 0.35), (0.50, 0.72), (0.78, 0.45)] {
                let y = r.top() + h * i;
                painter.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], s);
                painter.circle_filled(Pos2::new(r.left() + w * knob_t, y), 2.1, color);
            }
        }
        IconKind::Frame => {
            painter.rect_stroke(r, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x, r.top()), Pos2::new(c.x, r.bottom())], s);
            painter.line_segment([Pos2::new(r.left(), c.y), Pos2::new(r.right(), c.y)], s);
        }
        IconKind::Pin => {
            let head_y = r.top() + h * 0.25;
            let neck_y = r.top() + h * 0.58;
            painter.line_segment(
                [Pos2::new(c.x - w * 0.28, head_y), Pos2::new(c.x + w * 0.28, head_y)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.2, head_y), Pos2::new(c.x - w * 0.34, neck_y)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x + w * 0.2, head_y), Pos2::new(c.x + w * 0.34, neck_y)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.36, neck_y), Pos2::new(c.x + w * 0.36, neck_y)],
                s,
            );
            painter.line_segment([Pos2::new(c.x, neck_y), Pos2::new(c.x, r.bottom())], s);
        }
        IconKind::Popout => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + h * 0.22),
                Pos2::new(r.right() - w * 0.22, r.bottom()),
            );
            painter.rect_stroke(box_r, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(c.x, c.y), Pos2::new(r.right(), r.top())],
                s,
            );
            painter.line_segment(
                [Pos2::new(r.right() - w * 0.35, r.top()), Pos2::new(r.right(), r.top())],
                s,
            );
            painter.line_segment(
                [Pos2::new(r.right(), r.top()), Pos2::new(r.right(), r.top() + h * 0.35)],
                s,
            );
        }
        IconKind::Sun => {
            painter.circle_stroke(c, w * 0.22, s);
            for k in 0..8 {
                let ang = (k as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(ang.cos(), ang.sin());
                painter.line_segment([c + dir * (w * 0.34), c + dir * (w * 0.48)], s);
            }
        }
        IconKind::Moon => {
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let t = -0.7 + (i as f32 / 14.0) * 4.5;
                    c + Vec2::new(t.cos(), t.sin()) * (w * 0.4)
                })
                .collect();
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment(
                [
                    c + Vec2::new((-0.7f32).cos(), (-0.7f32).sin()) * (w * 0.4),
                    c + Vec2::new(0.05 * w, 0.05 * h),
                ],
                s,
            );
            painter.line_segment(
                [
                    c + Vec2::new(0.05 * w, 0.05 * h),
                    c + Vec2::new(3.8f32.cos(), 3.8f32.sin()) * (w * 0.4),
                ],
                s,
            );
        }
        IconKind::Folder => {
            let tab_r = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + h * 0.12),
                Pos2::new(r.left() + w * 0.48, r.top() + h * 0.36),
            );
            let body_r = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + h * 0.30),
                Pos2::new(r.right(), r.bottom() - h * 0.08),
            );
            painter.rect_stroke(tab_r, CornerRadius::same(1), s, StrokeKind::Inside);
            painter.rect_stroke(body_r, CornerRadius::same(2), s, StrokeKind::Inside);
        }
        IconKind::Layers => {
            let top_pts = vec![
                Pos2::new(c.x, r.top() + h * 0.08),
                Pos2::new(r.right(), r.top() + h * 0.33),
                Pos2::new(c.x, r.top() + h * 0.56),
                Pos2::new(r.left(), r.top() + h * 0.33),
                Pos2::new(c.x, r.top() + h * 0.08),
            ];
            painter.add(egui::Shape::line(top_pts, s));
            for dy in [h * 0.22, h * 0.40] {
                painter.add(egui::Shape::line(
                    vec![
                        Pos2::new(r.left(), r.top() + h * 0.33 + dy),
                        Pos2::new(c.x, r.top() + h * 0.56 + dy),
                        Pos2::new(r.right(), r.top() + h * 0.33 + dy),
                    ],
                    s,
                ));
            }
        }
        IconKind::Image => {
            painter.rect_stroke(r, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.circle_filled(Pos2::new(r.left() + w * 0.32, r.top() + h * 0.32), 1.4, color);
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(r.left() + 1.5, r.bottom() - 2.0),
                    Pos2::new(r.left() + w * 0.42, r.top() + h * 0.54),
                    Pos2::new(r.left() + w * 0.64, r.top() + h * 0.72),
                    Pos2::new(r.left() + w * 0.78, r.top() + h * 0.52),
                    Pos2::new(r.right() - 1.5, r.bottom() - 2.0),
                ],
                s,
            ));
        }
        IconKind::Package => {
            painter.rect_stroke(r, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(r.left(), r.top() + h * 0.36), Pos2::new(r.right(), r.top() + h * 0.36)],
                s,
            );
            painter.line_segment([Pos2::new(c.x, r.top()), Pos2::new(c.x, r.top() + h * 0.36)], s);
        }
    }
}
