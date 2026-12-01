mod fonts;
mod grid;
mod psd;
mod theme;

use eframe::egui;
use grid::{compute_grid_lines, GridConfig, GridMode};
use image::RgbaImage;
use psd::PsdLayer;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use theme::{
    apply_theme, bar_frame, card_frame, icon_button, pin_toggle_button, section_header, IconKind,
    Palette, ThemeMode,
};

struct LaunchOptions {
    initial_image: Option<PathBuf>,
    theme: ThemeMode,
    tab: ActiveTab,
    always_on_top: bool,
}

fn parse_launch_options() -> LaunchOptions {
    let mut opts = LaunchOptions {
        initial_image: None,
        theme: ThemeMode::Dark,
        tab: ActiveTab::Setup,
        always_on_top: false,
    };

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--light" => opts.theme = ThemeMode::Light,
            "--dark" => opts.theme = ThemeMode::Dark,
            "--reference" => opts.tab = ActiveTab::Reference,
            "--pin" => opts.always_on_top = true,
            "--theme" => {
                if let Some(val) = args.next() {
                    if val.eq_ignore_ascii_case("light") {
                        opts.theme = ThemeMode::Light;
                    } else if val.eq_ignore_ascii_case("dark") {
                        opts.theme = ThemeMode::Dark;
                    }
                }
            }
            other if !other.starts_with("--") && opts.initial_image.is_none() => {
                opts.initial_image = Some(PathBuf::from(other));
            }
            _ => {}
        }
    }
    opts
}

fn main() -> eframe::Result<()> {
    let launch = parse_launch_options();
    let window_level = if launch.always_on_top {
        egui::WindowLevel::AlwaysOnTop
    } else {
        egui::WindowLevel::Normal
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DaiSenPy — 模写アタリ格子 & クリスタ用PSDジェネレータ")
            .with_inner_size([1160.0, 800.0])
            .with_min_inner_size([740.0, 520.0])
            .with_window_level(window_level),
        ..Default::default()
    };

    eframe::run_native(
        "DaiSenPy",
        options,
        Box::new(move |cc| {
            fonts::setup_japanese_fonts(&cc.egui_ctx);
            let mut app = MoshaApp::new(launch.theme, launch.tab, launch.always_on_top);
            if let Some(path) = launch.initial_image {
                app.load_image_from_path(&cc.egui_ctx, path);
            }
            Ok(Box::new(app))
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
    theme_mode: ThemeMode,
    active_tab: ActiveTab,
    loaded: Option<LoadedImage>,
    grid: GridConfig,
    export_scale: f32,

    main_always_on_top: bool,
    detached_open: bool,
    detached_always_on_top: bool,
    detached_always_on_top_applied: bool,

    ref_tab_viewer: ViewerState,
    detached_viewer: ViewerState,

    status_message: String,
}

impl MoshaApp {
    fn new(theme_mode: ThemeMode, active_tab: ActiveTab, main_always_on_top: bool) -> Self {
        Self {
            theme_mode,
            active_tab,
            loaded: None,
            grid: GridConfig::default(),
            export_scale: 1.0,
            main_always_on_top,
            detached_open: false,
            detached_always_on_top: true,
            detached_always_on_top_applied: false,
            ref_tab_viewer: ViewerState::default(),
            detached_viewer: ViewerState::default(),
            status_message: "お手本画像を開くか、キャンバスへドラッグ＆ドロップしてください。".to_owned(),
        }
    }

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
        let (w, h) = self
            .export_dimensions()
            .ok_or("お手本画像が読み込まれていません。")?;
        let pixel_count = (w as usize) * (h as usize);

        let paper_rgba = vec![255u8; pixel_count * 4];
        let drawing_rgba = vec![0u8; pixel_count * 4];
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
        let loaded = self
            .loaded
            .as_ref()
            .ok_or("お手本画像が読み込まれていません。")?;
        let (w, h) = loaded.rgba.dimensions();
        let grid_img = grid::render_grid_layer(w, h, &self.grid, 1.0);
        let combined = grid::composite_over(&loaded.rgba, &grid_img);
        combined
            .save(path)
            .map_err(|e| format!("PNG書き出しエラー: {e}"))?;
        Ok(())
    }

    fn save_reference_psd(&self, path: &Path) -> Result<(), String> {
        let loaded = self
            .loaded
            .as_ref()
            .ok_or("お手本画像が読み込まれていません。")?;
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

    fn draw_settings_panel(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, p: &Palette) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);

                // Card 1: お手本画像
                card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    section_header(ui, p, "01", "お手本画像");

                    if icon_button(ui, p, IconKind::Folder, "画像ファイルを開く...", false, false, true)
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("画像ファイル", &["png", "jpg", "jpeg", "webp", "bmp"])
                            .pick_file()
                        {
                            self.load_image_from_path(ctx, path);
                        }
                    }

                    ui.add_space(4.0);
                    if let Some(loaded) = &self.loaded {
                        let name = loaded
                            .path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("image");
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(name)
                                    .size(11.5)
                                    .color(p.text_primary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} × {} px",
                                            loaded.rgba.width(),
                                            loaded.rgba.height()
                                        ))
                                        .size(11.0)
                                        .color(p.text_secondary),
                                    );
                                },
                            );
                        });
                    } else {
                        ui.label(
                            egui::RichText::new("ウィンドウへのドラッグ＆ドロップにも対応")
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    }
                });

                ui.add_space(7.0);

                // Card 2: 格子設定
                card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    section_header(ui, p, "02", "アタリ格子の設定");

                    // モード切替セグメント
                    ui.columns(2, |cols| {
                        let div_active = self.grid.mode == GridMode::Divisions;
                        if cols[0]
                            .add_sized(
                                [cols[0].available_width(), 26.0],
                                egui::SelectableLabel::new(div_active, "縦横N分割"),
                            )
                            .clicked()
                        {
                            self.grid.mode = GridMode::Divisions;
                        }
                        let sq_active = self.grid.mode == GridMode::SquareCells;
                        if cols[1]
                            .add_sized(
                                [cols[1].available_width(), 26.0],
                                egui::SelectableLabel::new(sq_active, "正方形マス"),
                            )
                            .clicked()
                        {
                            self.grid.mode = GridMode::SquareCells;
                        }
                    });

                    ui.add_space(4.0);
                    match self.grid.mode {
                        GridMode::Divisions => {
                            ui.add(egui::Slider::new(&mut self.grid.cols, 1..=24).text("横分割"));
                            ui.add(egui::Slider::new(&mut self.grid.rows, 1..=24).text("縦分割"));
                        }
                        GridMode::SquareCells => {
                            ui.add(
                                egui::Slider::new(&mut self.grid.short_side_divs, 1..=24)
                                    .text("短辺分割"),
                            );
                            ui.label(
                                egui::RichText::new("中央基準で正方形マスを均等配置")
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                        }
                    }

                    ui.add_space(4.0);
                    color_rgba_picker(ui, p, "格子の色・不透明度", &mut self.grid.line_color);
                    ui.add(
                        egui::Slider::new(&mut self.grid.line_thickness, 1.0..=8.0)
                            .text("線幅 (px)"),
                    );
                    ui.checkbox(&mut self.grid.show_border, "外枠を表示");

                    ui.add_space(4.0);
                    ui.checkbox(&mut self.grid.show_center_lines, "中央線を強調");
                    if self.grid.show_center_lines {
                        ui.indent("center_opts", |ui| {
                            color_rgba_picker(ui, p, "中央線の色", &mut self.grid.center_color);
                            ui.add(
                                egui::Slider::new(&mut self.grid.center_thickness, 1.0..=10.0)
                                    .text("線幅"),
                            );
                        });
                    }

                    ui.checkbox(&mut self.grid.show_diagonals, "対角線を表示");
                    if self.grid.show_diagonals {
                        ui.indent("diag_opts", |ui| {
                            color_rgba_picker(ui, p, "対角線の色", &mut self.grid.diagonal_color);
                            ui.add(
                                egui::Slider::new(&mut self.grid.diagonal_thickness, 1.0..=8.0)
                                    .text("線幅"),
                            );
                        });
                    }
                });

                ui.add_space(7.0);

                // Card 3: 書き出し
                card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    section_header(ui, p, "03", "クリスタ用 書き出し");

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("解像度倍率")
                                .size(11.5)
                                .color(p.text_secondary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for &preset in [3.0f32, 2.0, 1.5, 1.0].iter() {
                                let selected = (self.export_scale - preset).abs() < 0.01;
                                if ui
                                    .selectable_label(selected, format!("{preset:.1}x"))
                                    .clicked()
                                {
                                    self.export_scale = preset;
                                }
                            }
                        });
                    });
                    ui.add(egui::Slider::new(&mut self.export_scale, 0.5..=4.0).text("倍率"));

                    if let Some((ew, eh)) = self.export_dimensions() {
                        ui.label(
                            egui::RichText::new(format!("出力サイズ: {ew} × {eh} px（比率維持）"))
                                .size(11.5)
                                .color(p.text_secondary),
                        );
                    }
                    ui.label(
                        egui::RichText::new("構成: 用紙（白） / 描画（透明） / アタリ格子")
                            .size(11.0)
                            .color(p.text_muted),
                    );

                    ui.add_space(5.0);
                    let has_img = self.loaded.is_some();

                    ui.add_enabled_ui(has_img, |ui| {
                        // Primary CTA
                        if icon_button(
                            ui,
                            p,
                            IconKind::Layers,
                            "白紙PSDを書き出す（クリスタ用）",
                            false,
                            true,
                            true,
                        )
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
                                        self.status_message =
                                            format!("白紙PSDを保存しました: {}", path.display());
                                    }
                                    Err(e) => self.status_message = e,
                                }
                            }
                        }

                        ui.add_space(4.0);
                        ui.columns(2, |cols| {
                            if icon_button(
                                &mut cols[0],
                                p,
                                IconKind::Image,
                                "お手本PNG",
                                false,
                                false,
                                true,
                            )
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
                                            self.status_message = format!(
                                                "お手本PNGを保存しました: {}",
                                                path.display()
                                            );
                                        }
                                        Err(e) => self.status_message = e,
                                    }
                                }
                            }

                            if icon_button(
                                &mut cols[1],
                                p,
                                IconKind::Layers,
                                "お手本PSD",
                                false,
                                false,
                                true,
                            )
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
                                            self.status_message = format!(
                                                "お手本PSDを保存しました: {}",
                                                path.display()
                                            );
                                        }
                                        Err(e) => self.status_message = e,
                                    }
                                }
                            }
                        });

                        ui.add_space(2.0);
                        if icon_button(
                            ui,
                            p,
                            IconKind::Package,
                            "白紙PSD＋お手本PNGを一括保存",
                            false,
                            false,
                            true,
                        )
                        .clicked()
                        {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                let stem = self.default_stem();
                                let psd_path = dir.join(format!("{stem}_canvas.psd"));
                                let png_path = dir.join(format!("{stem}_ref_grid.png"));
                                match (
                                    self.save_blank_psd(&psd_path),
                                    self.save_reference_png(&png_path),
                                ) {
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

                ui.add_space(6.0);
            });
    }

    fn show_detached_reference_window(&mut self, ctx: &egui::Context, p: &Palette) {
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
            .with_inner_size([560.0, 640.0])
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

            egui::TopBottomPanel::top("detached_toolbar")
                .frame(bar_frame(p))
                .show(child_ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if pin_toggle_button(ui, p, self.detached_always_on_top).clicked() {
                            self.detached_always_on_top = !self.detached_always_on_top;
                            let new_level = if self.detached_always_on_top {
                                egui::WindowLevel::AlwaysOnTop
                            } else {
                                egui::WindowLevel::Normal
                            };
                            child_ctx
                                .send_viewport_cmd(egui::ViewportCommand::WindowLevel(new_level));
                        }

                        ui.separator();
                        ui.checkbox(&mut self.detached_viewer.show_grid, "格子");
                        if ui.button("－").clicked() {
                            self.detached_viewer.zoom =
                                (self.detached_viewer.zoom / 1.2).clamp(0.2, 10.0);
                        }
                        ui.label(format!("{:.0}%", self.detached_viewer.zoom * 100.0));
                        if ui.button("＋").clicked() {
                            self.detached_viewer.zoom =
                                (self.detached_viewer.zoom * 1.2).clamp(0.2, 10.0);
                        }
                        if ui.button("フィット").clicked() {
                            self.detached_viewer.zoom = 1.0;
                            self.detached_viewer.pan = egui::Vec2::ZERO;
                        }
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.bg_canvas))
                .show(child_ctx, |ui| {
                    draw_interactive_canvas(
                        ui,
                        p,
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
        let p = apply_theme(ctx, self.theme_mode);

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

        // 上部ヘッダーバー
        egui::TopBottomPanel::top("top_tabs")
            .frame(bar_frame(&p))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // ブランドマーク
                    ui.label(
                        egui::RichText::new("DaiSenPy")
                            .size(15.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(10.0);

                    // タブ切替
                    if icon_button(
                        ui,
                        &p,
                        IconKind::Sliders,
                        "設定・書き出し",
                        self.active_tab == ActiveTab::Setup,
                        false,
                        false,
                    )
                    .clicked()
                    {
                        self.active_tab = ActiveTab::Setup;
                    }
                    if icon_button(
                        ui,
                        &p,
                        IconKind::Frame,
                        "お手本表示",
                        self.active_tab == ActiveTab::Reference,
                        false,
                        false,
                    )
                    .clicked()
                    {
                        self.active_tab = ActiveTab::Reference;
                    }

                    // 右側ユーティリティ群
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // 最前面固定 ON/OFF
                        if pin_toggle_button(ui, &p, self.main_always_on_top)
                            .on_hover_text("ウィンドウを常にクリスタ等の最前面に固定します")
                            .clicked()
                        {
                            self.set_main_always_on_top(ctx, !self.main_always_on_top);
                        }

                        // 別ウィンドウ切り離し
                        let detach_label = if self.detached_open {
                            "別ウィンドウを閉じる"
                        } else {
                            "別ウィンドウ"
                        };
                        if icon_button(
                            ui,
                            &p,
                            IconKind::Popout,
                            detach_label,
                            self.detached_open,
                            false,
                            false,
                        )
                        .on_hover_text("格子付きのお手本だけを独立ウィンドウで常時表示します")
                        .clicked()
                        {
                            self.detached_open = !self.detached_open;
                        }

                        // ダーク / ライト切替
                        let (theme_icon, theme_label) = match self.theme_mode {
                            ThemeMode::Dark => (IconKind::Sun, "ライト"),
                            ThemeMode::Light => (IconKind::Moon, "ダーク"),
                        };
                        if icon_button(ui, &p, theme_icon, theme_label, false, false, false)
                            .on_hover_text("ダークモードとライトモードを切り替えます")
                            .clicked()
                        {
                            self.theme_mode = self.theme_mode.toggled();
                        }
                    });
                });
            });

        // 下部ステータスバー（設定タブ時）
        if self.active_tab == ActiveTab::Setup {
            egui::TopBottomPanel::bottom("status_bar")
                .frame(
                    egui::Frame::new()
                        .fill(p.bg_bar)
                        .stroke(egui::Stroke::new(1.0_f32, p.border_subtle))
                        .inner_margin(egui::Margin::symmetric(14, 5)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&self.status_message)
                                .size(11.5)
                                .color(p.text_secondary),
                        );
                    });
                });
        }

        match self.active_tab {
            ActiveTab::Setup => {
                egui::SidePanel::left("settings_panel")
                    .default_width(340.0)
                    .min_width(300.0)
                    .max_width(420.0)
                    .resizable(true)
                    .frame(
                        egui::Frame::new()
                            .fill(p.bg_sidebar)
                            .stroke(egui::Stroke::new(1.0_f32, p.border_subtle))
                            .inner_margin(egui::Margin::symmetric(10, 8)),
                    )
                    .show(ctx, |ui| {
                        self.draw_settings_panel(ctx, ui, &p);
                    });

                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(p.bg_canvas))
                    .show(ctx, |ui| {
                        draw_interactive_canvas(
                            ui,
                            &p,
                            self.loaded.as_ref(),
                            &self.grid,
                            &mut self.ref_tab_viewer,
                        );
                    });
            }
            ActiveTab::Reference => {
                egui::TopBottomPanel::top("ref_tab_toolbar")
                    .frame(
                        egui::Frame::new()
                            .fill(p.bg_sidebar)
                            .stroke(egui::Stroke::new(1.0_f32, p.border_subtle))
                            .inner_margin(egui::Margin::symmetric(14, 6)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.ref_tab_viewer.show_grid, "格子を表示");
                            ui.separator();
                            if ui.button("－").clicked() {
                                self.ref_tab_viewer.zoom =
                                    (self.ref_tab_viewer.zoom / 1.2).clamp(0.2, 10.0);
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "{:.0}%",
                                    self.ref_tab_viewer.zoom * 100.0
                                ))
                                .color(p.text_primary),
                            );
                            if ui.button("＋").clicked() {
                                self.ref_tab_viewer.zoom =
                                    (self.ref_tab_viewer.zoom * 1.2).clamp(0.2, 10.0);
                            }
                            if ui.button("画面に合わせる").clicked() {
                                self.ref_tab_viewer.zoom = 1.0;
                                self.ref_tab_viewer.pan = egui::Vec2::ZERO;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(
                                            "ホイール: 拡大縮小 / ドラッグ: 移動 / ダブルクリック: リセット",
                                        )
                                        .size(11.0)
                                        .color(p.text_muted),
                                    );
                                },
                            );
                        });
                    });

                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(p.bg_canvas))
                    .show(ctx, |ui| {
                        draw_interactive_canvas(
                            ui,
                            &p,
                            self.loaded.as_ref(),
                            &self.grid,
                            &mut self.ref_tab_viewer,
                        );
                    });
            }
        }

        // 別ウィンドウ（お手本専用ビューポート）
        self.show_detached_reference_window(ctx, &p);
    }
}

fn color_rgba_picker(ui: &mut egui::Ui, p: &Palette, label: &str, rgba: &mut [u8; 4]) {
    ui.horizontal(|ui| {
        let mut color = egui::Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
        if ui.color_edit_button_srgba(&mut color).changed() {
            *rgba = [color.r(), color.g(), color.b(), color.a()];
        }
        ui.label(egui::RichText::new(label).size(12.0).color(p.text_secondary));
    });
}

fn draw_interactive_canvas(
    ui: &mut egui::Ui,
    p: &Palette,
    loaded: Option<&LoadedImage>,
    config: &GridConfig,
    viewer: &mut ViewerState,
) {
    let available = ui.available_size();
    let (response, painter) = ui.allocate_painter(available, egui::Sense::click_and_drag());
    let rect = response.rect;

    painter.rect_filled(rect, egui::CornerRadius::ZERO, p.bg_canvas);

    let Some(loaded) = loaded else {
        let box_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(340.0, 120.0));
        painter.rect(
            box_rect,
            egui::CornerRadius::same(12),
            p.bg_card,
            egui::Stroke::new(1.0_f32, p.border_subtle),
            egui::StrokeKind::Inside,
        );
        painter.text(
            box_rect.center() - egui::vec2(0.0, 12.0),
            egui::Align2::CENTER_CENTER,
            "お手本画像をここにドラッグ＆ドロップ",
            egui::FontId::proportional(14.0),
            p.text_primary,
        );
        painter.text(
            box_rect.center() + egui::vec2(0.0, 14.0),
            egui::Align2::CENTER_CENTER,
            "または左の「画像ファイルを開く」から選択",
            egui::FontId::proportional(11.5),
            p.text_muted,
        );
        return;
    };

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
    let margin = 28.0;
    let fit_w = (rect.width() - margin * 2.0).max(1.0);
    let fit_h = (rect.height() - margin * 2.0).max(1.0);
    let fit_scale = (fit_w / img_w).min(fit_h / img_h);

    let draw_w = img_w * fit_scale * viewer.zoom;
    let draw_h = img_h * fit_scale * viewer.zoom;
    let center = rect.center() + viewer.pan;
    let img_rect = egui::Rect::from_center_size(center, egui::vec2(draw_w, draw_h));

    // アートワーク周囲の控えめなマット枠
    painter.rect_stroke(
        img_rect.expand(1.0),
        egui::CornerRadius::ZERO,
        egui::Stroke::new(1.0_f32, p.border_strong),
        egui::StrokeKind::Outside,
    );

    painter.image(
        loaded.texture.id(),
        img_rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );

    if viewer.show_grid {
        let grid_lines = compute_grid_lines(loaded.rgba.width(), loaded.rgba.height(), config);
        let to_c32 = |c: [u8; 4]| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);

        let main_stroke =
            egui::Stroke::new(config.line_thickness.max(1.0), to_c32(config.line_color));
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
            painter.rect_stroke(
                img_rect,
                egui::CornerRadius::ZERO,
                main_stroke,
                egui::StrokeKind::Inside,
            );
        }
    }

    // 右下に控えめなキャンバス情報ピル
    let badge_text = format!(
        "{:.0}%  |  {} × {} px",
        viewer.zoom * 100.0,
        loaded.rgba.width(),
        loaded.rgba.height()
    );
    let galley = painter.layout_no_wrap(badge_text, egui::FontId::proportional(11.0), p.text_secondary);
    let pad = egui::vec2(10.0, 5.0);
    let badge_size = galley.size() + pad * 2.0;
    let badge_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - badge_size.x - 14.0, rect.bottom() - badge_size.y - 12.0),
        badge_size,
    );
    painter.rect(
        badge_rect,
        egui::CornerRadius::same(6),
        p.bg_bar,
        egui::Stroke::new(1.0_f32, p.border_subtle),
        egui::StrokeKind::Inside,
    );
    painter.galley(badge_rect.min + pad, galley, p.text_secondary);
                                }
