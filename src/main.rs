mod fonts;
mod grid;
mod psd;

use eframe::egui;
use grid::{compute_grid_lines, GridConfig, GridMode};
use image::RgbaImage;
use psd::PsdLayer;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DaiSenPy — 模写アタリ格子 & クリスタ用PSDジェネレータ")
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([720.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DaiSenPy",
        options,
        Box::new(|cc| {
            fonts::setup_japanese_fonts(&cc.egui_ctx);
            Ok(Box::new(MoshaApp::default()))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Setup,
    Reference,
}

struct ViewerState {
    zoom: f32,
    pan: egui::Vec2,
    show_grid: bool,
}

impl Default for ViewerState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            show_grid: true,
        }
    }
}

struct LoadedImage {
    path: PathBuf,
    rgba: RgbaImage,
    texture: egui::TextureHandle,
}

struct MoshaApp {
    active_tab: ActiveTab,
    loaded: Option<LoadedImage>,
    grid: GridConfig,
    export_scale: f32,

    /// メインウィンドウの最前面固定状態
    main_always_on_top: bool,
    /// 別ウィンドウ（お手本専用ビューポート）の開閉状態
    detached_open: bool,
    /// 別ウィンドウの最前面固定状態
    detached_always_on_top: bool,
    detached_always_on_top_applied: bool,

    ref_tab_viewer: ViewerState,
    detached_viewer: ViewerState,

    status_message: String,
}

impl Default for MoshaApp {
    fn default() -> Self {
        Self {
            active_tab: ActiveTab::Setup,
            loaded: None,
            grid: GridConfig::default(),
            export_scale: 1.0,
            main_always_on_top: false,
            detached_open: false,
            detached_always_on_top: true,
            detached_always_on_top_applied: false,
            ref_tab_viewer: ViewerState::default(),
            detached_viewer: ViewerState::default(),
            status_message: "お手本画像を開くか、ウィンドウにドラッグ＆ドロップしてください。".to_owned(),
        }
    }
}

impl MoshaApp {
    fn load_image_from_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        match image::open(&path) {
            Ok(dyn_img) => {
                let rgba = dyn_img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let texture = ctx.load_texture(
                    "reference_image",
                    color_image,
                    egui::TextureOptions::LINEAR,
                );
                self.status_message = format!(
                    "読み込み完了: {} ({} × {} px)",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("image"),
                    rgba.width(),
                    rgba.height()
                );
                self.loaded = Some(LoadedImage {
                    path,
                    rgba,
                    texture,
                });
                self.ref_tab_viewer.zoom = 1.0;
                self.ref_tab_viewer.pan = egui::Vec2::ZERO;
                self.detached_viewer.zoom = 1.0;
                self.detached_viewer.pan = egui::Vec2::ZERO;
            }
            Err(err) => {
                self.status_message = format!("画像の読み込みに失敗しました: {err}");
            }
        }
    }

    fn export_dimensions(&self) -> Option<(u32, u32)> {
        let img = self.loaded.as_ref()?;
        let w = ((img.rgba.width() as f32 * self.export_scale).round() as u32).clamp(1, 30_000);
        let h = ((img.rgba.height() as f32 * self.export_scale).round() as u32).clamp(1, 30_000);
        Some((w, h))
    }

    fn default_stem(&self) -> String {
        self.loaded
            .as_ref()
            .and_then(|l| l.path.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("daisenpy")
            .to_owned()
    }

    fn save_blank_psd(&self, path: &Path) -> Result<(), String> {
        let (w, h) = self.export_dimensions().ok_or("お手本画像が読み込まれていません。")?;
        let pixel_count = (w as usize) * (h as usize);

        // 1. 用紙（白）
        let paper_rgba = vec![255u8; pixel_count * 4];
        // 2. 描画用（完全透過）
        let drawing_rgba = vec![0u8; pixel_count * 4];
        // 3. アタリ格子（透過）
        let grid_img = grid::render_grid_layer(w, h, &self.grid, self.export_scale);
        let merged_rgb = grid::flatten_to_rgb([255, 255, 255], &grid_img);

        let layers = [
            PsdLayer {
                ascii_name: "Paper",
                unicode_name: "用紙",
                rgba: &paper_rgba,
                opacity: 255,
                visible: true,
            },
            PsdLayer {
                ascii_name: "Drawing",
                unicode_name: "描画",
                rgba: &drawing_rgba,
                opacity: 255,
                visible: true,
            },
            PsdLayer {
                ascii_name: "Grid",
                unicode_name: "アタリ格子",
                rgba: grid_img.as_raw(),
                opacity: 255,
                visible: true,
            },
        ];

        let file = File::create(path).map_err(|e| format!("ファイル作成エラー: {e}"))?;
        let mut writer = BufWriter::new(file);
        psd::write_psd(&mut writer, w, h, &layers, &merged_rgb)
            .map_err(|e| format!("PSD書き出しエラー: {e}"))?;
        Ok(())
    }

    fn save_reference_png(&self, path: &Path) -> Result<(), String> {
        let loaded = self.loaded.as_ref().ok_or("お手本画像が読み込まれていません。")?;
        let (w, h) = loaded.rgba.dimensions();
        let grid_img = grid::render_grid_layer(w, h, &self.grid, 1.0);
        let combined = grid::composite_over(&loaded.rgba, &grid_img);
        combined
            .save(path)
            .map_err(|e| format!("PNG書き出しエラー: {e}"))?;
        Ok(())
    }

    fn save_reference_psd(&self, path: &Path) -> Result<(), String> {
        let loaded = self.loaded.as_ref().ok_or("お手本画像が読み込まれていません。")?;
        let (w, h) = loaded.rgba.dimensions();
        let grid_img = grid::render_grid_layer(w, h, &self.grid, 1.0);
        let combined = grid::composite_over(&loaded.rgba, &grid_img);
        let merged_rgb = grid::flatten_to_rgb([255, 255, 255], &combined);

        let layers = [
            PsdLayer {
                ascii_name: "Reference",
                unicode_name: "お手本",
                rgba: loaded.rgba.as_raw(),
                opacity: 255,
                visible: true,
            },
            PsdLayer {
                ascii_name: "Grid",
                unicode_name: "アタリ格子",
                rgba: grid_img.as_raw(),
                opacity: 255,
                visible: true,
            },
        ];

        let file = File::create(path).map_err(|e| format!("ファイル作成エラー: {e}"))?;
        let mut writer = BufWriter::new(file);
        psd::write_psd(&mut writer, w, h, &layers, &merged_rgb)
            .map_err(|e| format!("お手本PSD書き出しエラー: {e}"))?;
        Ok(())
    }

    fn set_main_always_on_top(&mut self, ctx: &egui::Context, on: bool) {
        self.main_always_on_top = on;
        let level = if on {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }

    fn draw_settings_panel(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("1. お手本画像");
            if ui.button("📂 お手本画像を開く...").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("画像ファイル", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file()
                {
                    self.load_image_from_path(ctx, path);
                }
            }
            if let Some(loaded) = &self.loaded {
                ui.small(format!(
                    "元サイズ: {} × {} px",
                    loaded.rgba.width(),
                    loaded.rgba.height()
                ));
            } else {
                ui.small("ウィンドウへのドラッグ＆ドロップにも対応");
            }

            ui.separator();
            ui.heading("2. 格子の設定");

            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.grid.mode, GridMode::Divisions, "縦横N分割");
                ui.selectable_value(&mut self.grid.mode, GridMode::SquareCells, "正方形マス");
            });

            match self.grid.mode {
                GridMode::Divisions => {
                    ui.add(egui::Slider::new(&mut self.grid.cols, 1..=24).text("横の分割数"));
                    ui.add(egui::Slider::new(&mut self.grid.rows, 1..=24).text("縦の分割数"));
                }
                GridMode::SquareCells => {
                    ui.add(
                        egui::Slider::new(&mut self.grid.short_side_divs, 1..=24)
                            .text("短辺の分割数"),
                    );
                    ui.small("中央基準で同じ間隔の正方形マスを敷き詰めます");
                }
            }

            ui.add_space(4.0);
            color_rgba_picker(ui, "格子の色・不透明度", &mut self.grid.line_color);
            ui.add(egui::Slider::new(&mut self.grid.line_thickness, 1.0..=8.0).text("線の太さ (px)"));
            ui.checkbox(&mut self.grid.show_border, "外枠を表示");

            ui.add_space(6.0);
            ui.checkbox(&mut self.grid.show_center_lines, "中央線を強調する");
            if self.grid.show_center_lines {
                ui.indent("center_opts", |ui| {
                    color_rgba_picker(ui, "中央線の色", &mut self.grid.center_color);
                    ui.add(
                        egui::Slider::new(&mut self.grid.center_thickness, 1.0..=10.0)
                            .text("中央線の太さ"),
                    );
                });
            }

            ui.add_space(4.0);
            ui.checkbox(&mut self.grid.show_diagonals, "対角線を表示する");
            if self.grid.show_diagonals {
                ui.indent("diag_opts", |ui| {
                    color_rgba_picker(ui, "対角線の色", &mut self.grid.diagonal_color);
                    ui.add(
                        egui::Slider::new(&mut self.grid.diagonal_thickness, 1.0..=8.0)
                            .text("対角線の太さ"),
                    );
                });
            }

            ui.separator();
            ui.heading("3. クリスタ用 白紙PSD設定");
            ui.horizontal(|ui| {
                ui.label("解像度倍率:");
                for &preset in &[1.0f32, 1.5, 2.0, 3.0] {
                    let selected = (self.export_scale - preset).abs() < 0.01;
                    if ui.selectable_label(selected, format!("{preset:.1}x")).clicked() {
                        self.export_scale = preset;
                    }
                }
            });
            ui.add(egui::Slider::new(&mut self.export_scale, 0.5..=4.0).text("倍率"));

            if let Some((ew, eh)) = self.export_dimensions() {
                ui.small(format!("白紙PSD出力サイズ: {ew} × {eh} px（比率維持）"));
            }
            ui.small("レイヤー構成: 用紙（白） / 描画（透明） / アタリ格子");

            ui.add_space(8.0);
            let has_img = self.loaded.is_some();

            ui.add_enabled_ui(has_img, |ui| {
                if ui
                    .add_sized([ui.available_width(), 32.0], egui::Button::new("🎨 白紙PSDを書き出す（クリスタ用）"))
                    .clicked()
                {
                    let default_name = format!("{}_canvas.psd", self.default_stem());
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("Photoshop PSD", &["psd"])
                        .save_file()
                    {
                        match self.save_blank_psd(&path) {
                            Ok(()) => {
                                self.status_message = format!("白紙PSDを保存しました: {}", path.display());
                            }
                            Err(e) => self.status_message = e,
                        }
                    }
                }

                ui.add_space(4.0);
                if ui
                    .add_sized([ui.available_width(), 28.0], egui::Button::new("🖼 格子付きお手本PNGを書き出す"))
                    .clicked()
                {
                    let default_name = format!("{}_ref_grid.png", self.default_stem());
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("PNG画像", &["png"])
                        .save_file()
                    {
                        match self.save_reference_png(&path) {
                            Ok(()) => {
                                self.status_message = format!("お手本PNGを保存しました: {}", path.display());
                            }
                            Err(e) => self.status_message = e,
                        }
                    }
                }

                ui.add_space(4.0);
                if ui
                    .add_sized([ui.available_width(), 28.0], egui::Button::new("🗂 格子付きお手本PSDを書き出す"))
                    .clicked()
                {
                    let default_name = format!("{}_ref_grid.psd", self.default_stem());
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("Photoshop PSD", &["psd"])
                        .save_file()
                    {
                        match self.save_reference_psd(&path) {
                            Ok(()) => {
                                self.status_message = format!("お手本PSDを保存しました: {}", path.display());
                            }
                            Err(e) => self.status_message = e,
                        }
                    }
                }

                ui.add_space(4.0);
                if ui
                    .add_sized([ui.available_width(), 30.0], egui::Button::new("📦 白紙PSD＋お手本PNGを一括保存"))
                    .clicked()
                {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        let stem = self.default_stem();
                        let psd_path = dir.join(format!("{stem}_canvas.psd"));
                        let png_path = dir.join(format!("{stem}_ref_grid.png"));
                        match (self.save_blank_psd(&psd_path), self.save_reference_png(&png_path)) {
                            (Ok(()), Ok(())) => {
                                self.status_message = format!(
                                    "一括保存完了: {} / {}",
                                    psd_path.file_name().unwrap().to_string_lossy(),
                                    png_path.file_name().unwrap().to_string_lossy()
                                );
                            }
                            (Err(e), _) | (_, Err(e)) => self.status_message = e,
                        }
                    }
                }
            });
        });
    }

    fn show_detached_reference_window(&mut self, ctx: &egui::Context) {
        if !self.detached_open {
            self.detached_always_on_top_applied = false;
            return;
        }

        let viewport_id = egui::ViewportId::from_hash_of("daisenpy_detached_reference");
        let level = if self.detached_always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        let builder = egui::ViewportBuilder::default()
            .with_title("お手本表示 — DaiSenPy")
            .with_inner_size([560.0, 620.0])
            .with_window_level(level);

        ctx.show_viewport_immediate(viewport_id, builder, |child_ctx, class| {
            assert!(
                class == egui::ViewportClass::Immediate,
                "This eframe backend does not support multiple viewports"
            );

            if !self.detached_always_on_top_applied {
                child_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                self.detached_always_on_top_applied = true;
            }

            if child_ctx.input(|i| i.viewport().close_requested()) {
                self.detached_open = false;
            }

            egui::TopBottomPanel::top("detached_toolbar").show(child_ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let pin_label = if self.detached_always_on_top {
                        "📌 最前面固定: ON"
                    } else {
                        "📌 最前面固定: OFF"
                    };
                    if ui
                        .selectable_label(self.detached_always_on_top, pin_label)
                        .clicked()
                    {
                        self.detached_always_on_top = !self.detached_always_on_top;
                        let new_level = if self.detached_always_on_top {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        };
                        child_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(new_level));
                    }

                    ui.separator();
                    ui.checkbox(&mut self.detached_viewer.show_grid, "格子");
                    if ui.button("－").clicked() {
                        self.detached_viewer.zoom = (self.detached_viewer.zoom / 1.2).clamp(0.2, 10.0);
                    }
                    ui.label(format!("{:.0}%", self.detached_viewer.zoom * 100.0));
                    if ui.button("＋").clicked() {
                        self.detached_viewer.zoom = (self.detached_viewer.zoom * 1.2).clamp(0.2, 10.0);
                    }
                    if ui.button("フィット").clicked() {
                        self.detached_viewer.zoom = 1.0;
                        self.detached_viewer.pan = egui::Vec2::ZERO;
                    }
                });
            });

            egui::CentralPanel::default().show(child_ctx, |ui| {
                draw_interactive_canvas(
                    ui,
                    self.loaded.as_ref(),
                    &self.grid,
                    &mut self.detached_viewer,
                );
            });
        });
    }
}

impl eframe::App for MoshaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // ドラッグ＆ドロップ読み込み
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(first) = dropped.into_iter().next() {
            self.load_image_from_path(ctx, first);
        }

        // 上部バー（タブ切り替え + 最前面固定 + 別ウィンドウ切り離し）
        egui::TopBottomPanel::top("top_tabs").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.active_tab, ActiveTab::Setup, "⚙ 設定・書き出し");
                ui.selectable_value(&mut self.active_tab, ActiveTab::Reference, "🖼 お手本表示");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let pin_text = if self.main_always_on_top {
                        "📌 最前面固定: ON"
                    } else {
                        "📌 最前面固定: OFF"
                    };
                    if ui
                        .selectable_label(self.main_always_on_top, pin_text)
                        .on_hover_text("このウィンドウを常に他のアプリ（クリスタ等）の手前に固定します")
                        .clicked()
                    {
                        self.set_main_always_on_top(ctx, !self.main_always_on_top);
                    }

                    ui.separator();

                    let detach_text = if self.detached_open {
                        "🗗 お手本ウィンドウを閉じる"
                    } else {
                        "🗗 お手本を別ウィンドウで開く"
                    };
                    if ui
                        .selectable_label(self.detached_open, detach_text)
                        .on_hover_text("格子付きのお手本だけを独立ウィンドウで常時表示します")
                        .clicked()
                    {
                        self.detached_open = !self.detached_open;
                    }
                });
            });
        });

        // 下部ステータスバー（設定タブ時）
        if self.active_tab == ActiveTab::Setup {
            egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.small(&self.status_message);
                });
            });
        }

        match self.active_tab {
            ActiveTab::Setup => {
                egui::SidePanel::left("settings_panel")
                    .default_width(320.0)
                    .resizable(true)
                    .show(ctx, |ui| {
                        self.draw_settings_panel(ctx, ui);
                    });

                egui::CentralPanel::default().show(ctx, |ui| {
                    draw_interactive_canvas(
                        ui,
                        self.loaded.as_ref(),
                        &self.grid,
                        &mut self.ref_tab_viewer,
                    );
                });
            }
            ActiveTab::Reference => {
                egui::TopBottomPanel::top("ref_tab_toolbar").show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.ref_tab_viewer.show_grid, "格子を表示");
                        ui.separator();
                        if ui.button("－").clicked() {
                            self.ref_tab_viewer.zoom =
                                (self.ref_tab_viewer.zoom / 1.2).clamp(0.2, 10.0);
                        }
                        ui.label(format!("{:.0}%", self.ref_tab_viewer.zoom * 100.0));
                        if ui.button("＋").clicked() {
                            self.ref_tab_viewer.zoom =
                                (self.ref_tab_viewer.zoom * 1.2).clamp(0.2, 10.0);
                        }
                        if ui.button("画面に合わせる").clicked() {
                            self.ref_tab_viewer.zoom = 1.0;
                            self.ref_tab_viewer.pan = egui::Vec2::ZERO;
                        }
                        ui.separator();
                        ui.small("ホイールで拡大縮小 / ドラッグで移動 / ダブルクリックでリセット");
                    });
                });

                egui::CentralPanel::default().show(ctx, |ui| {
                    draw_interactive_canvas(
                        ui,
                        self.loaded.as_ref(),
                        &self.grid,
                        &mut self.ref_tab_viewer,
                    );
                });
            }
        }

        // 別ウィンドウ（お手本専用ビューポート）の描画
        self.show_detached_reference_window(ctx);
    }
}

fn color_rgba_picker(ui: &mut egui::Ui, label: &str, rgba: &mut [u8; 4]) {
    ui.horizontal(|ui| {
        let mut color = egui::Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
        if ui.color_edit_button_srgba(&mut color).changed() {
            *rgba = [color.r(), color.g(), color.b(), color.a()];
        }
        ui.label(label);
    });
}

fn draw_interactive_canvas(
    ui: &mut egui::Ui,
    loaded: Option<&LoadedImage>,
    config: &GridConfig,
    viewer: &mut ViewerState,
) {
    let available = ui.available_size();
    let (response, painter) = ui.allocate_painter(available, egui::Sense::click_and_drag());
    let rect = response.rect;

    // 背景塗りつぶし
    painter.rect_filled(rect, egui::CornerRadius::ZERO, egui::Color32::from_rgb(30, 32, 36));

    let Some(loaded) = loaded else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "お手本画像をここにドラッグ＆ドロップ\nまたは左上の「お手本画像を開く」を選択",
            egui::FontId::proportional(16.0),
            egui::Color32::from_gray(170),
        );
        return;
    };

    // ズーム・パン操作
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.0 {
            let factor = (1.0 + scroll * 0.002).clamp(0.5, 2.0);
            viewer.zoom = (viewer.zoom * factor).clamp(0.2, 10.0);
        }
    }
    if response.dragged() {
        viewer.pan += response.drag_delta();
    }
    if response.double_clicked() {
        viewer.zoom = 1.0;
        viewer.pan = egui::Vec2::ZERO;
    }

    let img_w = loaded.rgba.width() as f32;
    let img_h = loaded.rgba.height() as f32;
    let margin = 16.0;
    let fit_w = (rect.width() - margin * 2.0).max(1.0);
    let fit_h = (rect.height() - margin * 2.0).max(1.0);
    let fit_scale = (fit_w / img_w).min(fit_h / img_h);

    let draw_w = img_w * fit_scale * viewer.zoom;
    let draw_h = img_h * fit_scale * viewer.zoom;
    let center = rect.center() + viewer.pan;
    let img_rect = egui::Rect::from_center_size(center, egui::vec2(draw_w, draw_h));

    // 画像描画
    painter.image(
        loaded.texture.id(),
        img_rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );

    if !viewer.show_grid {
        return;
    }

    // 格子オーバーレイ（書き出しロジックと同一の正規化座標を使用）
    let grid_lines = compute_grid_lines(loaded.rgba.width(), loaded.rgba.height(), config);
    let to_c32 = |c: [u8; 4]| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);

    let main_stroke = egui::Stroke::new(config.line_thickness.max(1.0), to_c32(config.line_color));
    for &nx in &grid_lines.v_lines {
        let x = img_rect.left() + nx * img_rect.width();
        painter.line_segment(
            [egui::pos2(x, img_rect.top()), egui::pos2(x, img_rect.bottom())],
            main_stroke,
        );
    }
    for &ny in &grid_lines.h_lines {
        let y = img_rect.top() + ny * img_rect.height();
        painter.line_segment(
            [egui::pos2(img_rect.left(), y), egui::pos2(img_rect.right(), y)],
            main_stroke,
        );
    }

    if config.show_diagonals {
        let diag_stroke = egui::Stroke::new(
            config.diagonal_thickness.max(1.0),
            to_c32(config.diagonal_color),
        );
        painter.line_segment([img_rect.left_top(), img_rect.right_bottom()], diag_stroke);
        painter.line_segment([img_rect.right_top(), img_rect.left_bottom()], diag_stroke);
    }

    if config.show_center_lines {
        let center_stroke = egui::Stroke::new(
            config.center_thickness.max(1.0),
            to_c32(config.center_color),
        );
        let cx = img_rect.center().x;
        let cy = img_rect.center().y;
        painter.line_segment(
            [egui::pos2(cx, img_rect.top()), egui::pos2(cx, img_rect.bottom())],
            center_stroke,
        );
        painter.line_segment(
            [egui::pos2(img_rect.left(), cy), egui::pos2(img_rect.right(), cy)],
            center_stroke,
        );
    }

    if config.show_border {
        painter.rect_stroke(img_rect, egui::CornerRadius::ZERO, main_stroke, egui::StrokeKind::Inside);
    }
                  }
