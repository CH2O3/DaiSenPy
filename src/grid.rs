use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridMode {
    /// 縦横それぞれ指定数で分割
    Divisions,
    /// 短辺をN分割した正方形マスを敷き詰める
    SquareCells,
}

#[derive(Clone, Debug)]
pub struct GridConfig {
    pub mode: GridMode,
    pub cols: u32,
    pub rows: u32,
    pub short_side_divs: u32,

    pub line_color: [u8; 4],
    pub line_thickness: f32,

    pub show_center_lines: bool,
    pub center_color: [u8; 4],
    pub center_thickness: f32,

    pub show_diagonals: bool,
    pub diagonal_color: [u8; 4],
    pub diagonal_thickness: f32,

    pub show_border: bool,
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            mode: GridMode::Divisions,
            cols: 4,
            rows: 4,
            short_side_divs: 6,
            line_color: [0, 175, 255, 185],
            line_thickness: 1.5,
            show_center_lines: true,
            center_color: [255, 80, 80, 215],
            center_thickness: 2.2,
            show_diagonals: false,
            diagonal_color: [255, 195, 45, 175],
            diagonal_thickness: 1.5,
            show_border: true,
        }
    }
}

/// 0.0..=1.0 の正規化座標で表した格子線の位置集合。
/// GUIプレビューと書き出しラスタライザで同じ座標計算を共有する。
#[derive(Clone, Debug)]
pub struct NormalizedGrid {
    /// 縦線の X 位置 (0.0..1.0 の内部線)
    pub v_lines: Vec<f32>,
    /// 横線の Y 位置 (0.0..1.0 の内部線)
    pub h_lines: Vec<f32>,
}

pub fn compute_grid_lines(width: u32, height: u32, config: &GridConfig) -> NormalizedGrid {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;

    match config.mode {
        GridMode::Divisions => {
            let cols = config.cols.max(1);
            let rows = config.rows.max(1);
            let v_lines = (1..cols).map(|i| i as f32 / cols as f32).collect();
            let h_lines = (1..rows).map(|i| i as f32 / rows as f32).collect();
            NormalizedGrid { v_lines, h_lines }
        }
        GridMode::SquareCells => {
            let divs = config.short_side_divs.max(1) as f32;
            let cell = w.min(h) / divs;

            // 中央揃えで正方形マスを敷き詰める
            let mut v_lines = Vec::new();
            let cx = w * 0.5;
            let mut step = 0;
            loop {
                let offset = step as f32 * cell;
                let left = cx - offset;
                let right = cx + offset;
                let mut added = false;
                if step == 0 {
                    if cx > 0.5 && cx < w - 0.5 {
                        v_lines.push(cx / w);
                    }
                    added = true;
                } else {
                    if left > 0.5 {
                        v_lines.push(left / w);
                        added = true;
                    }
                    if right < w - 0.5 {
                        v_lines.push(right / w);
                        added = true;
                    }
                }
                if !added {
                    break;
                }
                step += 1;
            }
            v_lines.sort_by(|a, b| a.total_cmp(b));

            let mut h_lines = Vec::new();
            let cy = h * 0.5;
            let mut step = 0;
            loop {
                let offset = step as f32 * cell;
                let top = cy - offset;
                let bottom = cy + offset;
                let mut added = false;
                if step == 0 {
                    if cy > 0.5 && cy < h - 0.5 {
                        h_lines.push(cy / h);
                    }
                    added = true;
                } else {
                    if top > 0.5 {
                        h_lines.push(top / h);
                        added = true;
                    }
                    if bottom < h - 0.5 {
                        h_lines.push(bottom / h);
                        added = true;
                    }
                }
                if !added {
                    break;
                }
                step += 1;
            }
            h_lines.sort_by(|a, b| a.total_cmp(b));

            NormalizedGrid { v_lines, h_lines }
        }
    }
}

/// 透過背景に格子だけを描画した RGBA 画像を生成する。
pub fn render_grid_layer(
    width: u32,
    height: u32,
    config: &GridConfig,
    thickness_scale: f32,
) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    let grid = compute_grid_lines(width, height, config);
    let w = width as f32;
    let h = height as f32;
    let scale = thickness_scale.max(0.25);

    let main_thick = (config.line_thickness * scale).max(1.0);
    let center_thick = (config.center_thickness * scale).max(1.0);
    let diag_thick = (config.diagonal_thickness * scale).max(1.0);

    // 1. 通常の格子線
    for &nx in &grid.v_lines {
        let x = nx * w;
        draw_segment(&mut img, x, 0.0, x, h - 1.0, main_thick, config.line_color);
    }
    for &ny in &grid.h_lines {
        let y = ny * h;
        draw_segment(&mut img, 0.0, y, w - 1.0, y, main_thick, config.line_color);
    }

    // 2. 対角線
    if config.show_diagonals {
        draw_segment(
            &mut img,
            0.0,
            0.0,
            w - 1.0,
            h - 1.0,
            diag_thick,
            config.diagonal_color,
        );
        draw_segment(
            &mut img,
            w - 1.0,
            0.0,
            0.0,
            h - 1.0,
            diag_thick,
            config.diagonal_color,
        );
    }

    // 3. 中央線の強調
    if config.show_center_lines {
        let cx = w * 0.5;
        let cy = h * 0.5;
        draw_segment(
            &mut img,
            cx,
            0.0,
            cx,
            h - 1.0,
            center_thick,
            config.center_color,
        );
        draw_segment(
            &mut img,
            0.0,
            cy,
            w - 1.0,
            cy,
            center_thick,
            config.center_color,
        );
    }

    // 4. 外枠
    if config.show_border {
        let half = main_thick * 0.5;
        draw_segment(&mut img, 0.0, half, w - 1.0, half, main_thick, config.line_color);
        draw_segment(
            &mut img,
            0.0,
            (h - 1.0 - half).max(0.0),
            w - 1.0,
            (h - 1.0 - half).max(0.0),
            main_thick,
            config.line_color,
        );
        draw_segment(&mut img, half, 0.0, half, h - 1.0, main_thick, config.line_color);
        draw_segment(
            &mut img,
            (w - 1.0 - half).max(0.0),
            0.0,
            (w - 1.0 - half).max(0.0),
            h - 1.0,
            main_thick,
            config.line_color,
        );
    }

    img
}

/// アンチエイリアス付きの太線描画（線分への距離ベース）
fn draw_segment(
    img: &mut RgbaImage,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    thickness: f32,
    color: [u8; 4],
) {
    if color[3] == 0 {
        return;
    }
    let w = img.width() as i32;
    let h = img.height() as i32;
    let half = thickness * 0.5;
    let pad = half + 1.5;

    let min_x = (x0.min(x1) - pad).floor().max(0.0) as i32;
    let max_x = (x0.max(x1) + pad).ceil().min((w - 1) as f32) as i32;
    let min_y = (y0.min(y1) - pad).floor().max(0.0) as i32;
    let max_y = (y0.max(y1) + pad).ceil().min((h - 1) as f32) as i32;

    let dx = x1 - x0;
    let dy = y1 - y0;
    let len_sq = dx * dx + dy * dy;

    for py in min_y..=max_y {
        let fy = py as f32 + 0.5;
        for px in min_x..=max_x {
            let fx = px as f32 + 0.5;
            let dist = if len_sq < 1e-6 {
                ((fx - x0).powi(2) + (fy - y0).powi(2)).sqrt()
            } else {
                let t = (((fx - x0) * dx + (fy - y0) * dy) / len_sq).clamp(0.0, 1.0);
                let proj_x = x0 + t * dx;
                let proj_y = y0 + t * dy;
                ((fx - proj_x).powi(2) + (fy - proj_y).powi(2)).sqrt()
            };

            let coverage = (half + 0.5 - dist).clamp(0.0, 1.0);
            if coverage > 0.0 {
                let src_a = (color[3] as f32 / 255.0) * coverage;
                blend_pixel(img, px as u32, py as u32, color[0], color[1], color[2], src_a);
            }
        }
    }
}

fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, sr: u8, sg: u8, sb: u8, sa: f32) {
    let dst = img.get_pixel_mut(x, y);
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-6 {
        return;
    }
    let blend = |s: u8, d: u8| -> u8 {
        let v = (s as f32 * sa + d as f32 * da * (1.0 - sa)) / out_a;
        v.round().clamp(0.0, 255.0) as u8
    };
    dst[0] = blend(sr, dst[0]);
    dst[1] = blend(sg, dst[1]);
    dst[2] = blend(sb, dst[2]);
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// `overlay` を `base` の上にアルファ合成して新しい画像を返す。
pub fn composite_over(base: &RgbaImage, overlay: &RgbaImage) -> RgbaImage {
    assert_eq!(base.dimensions(), overlay.dimensions());
    let mut out = base.clone();
    for (x, y, ov) in overlay.enumerate_pixels() {
        let sa = ov[3] as f32 / 255.0;
        if sa > 0.0 {
            blend_pixel(&mut out, x, y, ov[0], ov[1], ov[2], sa);
        }
    }
    out
}

/// RGBA 画像を白背景と合成して RGB バイト列（PSD合成プレビュー用）にする。
pub fn flatten_to_rgb(base_rgb: [u8; 3], overlay: &RgbaImage) -> Vec<u8> {
    let (w, h) = overlay.dimensions();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for px in overlay.pixels() {
        let a = px[3] as f32 / 255.0;
        let inv = 1.0 - a;
        let r = (px[0] as f32 * a + base_rgb[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        let g = (px[1] as f32 * a + base_rgb[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        let b = (px[2] as f32 * a + base_rgb[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        rgb.push(r);
        rgb.push(g);
        rgb.push(b);
    }
    rgb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divisions_grid_counts() {
        let cfg = GridConfig {
            mode: GridMode::Divisions,
            cols: 4,
            rows: 3,
            ..Default::default()
        };
        let g = compute_grid_lines(400, 300, &cfg);
        assert_eq!(g.v_lines.len(), 3);
        assert_eq!(g.h_lines.len(), 2);
    }

    #[test]
    fn square_cells_preserve_equal_pitch() {
        let cfg = GridConfig {
            mode: GridMode::SquareCells,
            short_side_divs: 4,
            ..Default::default()
        };
        let g = compute_grid_lines(800, 400, &cfg);
        assert!(g.v_lines.len() >= 7);
        assert_eq!(g.h_lines.len(), 3);
    }
}
