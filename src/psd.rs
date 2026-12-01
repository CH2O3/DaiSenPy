use std::io::{self, Write};

/// PSD に書き出す1レイヤー分のデータ（下から上の順に並べる）
pub struct PsdLayer<'a> {
    /// ASCII フォールバック名（Pascal 文字列用）
    pub ascii_name: &'a str,
    /// Unicode レイヤー名（クリスタ・Photoshop で日本語表示するための `luni` ブロック用）
    pub unicode_name: &'a str,
    /// width * height * 4 の RGBA バイト列
    pub rgba: &'a [u8],
    /// 不透明度 (0..=255)
    pub opacity: u8,
    /// 表示状態
    pub visible: bool,
}

/// Adobe Photoshop File Formats Specification に準拠した
/// 8bit RGB + マルチRGBAレイヤー（PackBits RLE圧縮）PSD を書き出す。
pub fn write_psd<W: Write>(
    writer: &mut W,
    width: u32,
    height: u32,
    layers: &[PsdLayer<'_>],
    merged_rgb: &[u8],
) -> io::Result<()> {
    let pixel_count = (width as usize) * (height as usize);
    assert!(width >= 1 && width <= 30_000, "PSD width must be 1..=30000");
    assert!(height >= 1 && height <= 30_000, "PSD height must be 1..=30000");
    assert_eq!(merged_rgb.len(), pixel_count * 3);
    for layer in layers {
        assert_eq!(layer.rgba.len(), pixel_count * 4);
    }

    // 1. File Header Section (26 bytes)
    writer.write_all(b"8BPS")?;
    writer.write_all(&1u16.to_be_bytes())?; // Version 1 (PSD)
    writer.write_all(&[0u8; 6])?; // Reserved
    writer.write_all(&3u16.to_be_bytes())?; // Channels: 3 (RGB composite)
    writer.write_all(&height.to_be_bytes())?;
    writer.write_all(&width.to_be_bytes())?;
    writer.write_all(&8u16.to_be_bytes())?; // Depth: 8 bits/channel
    writer.write_all(&3u16.to_be_bytes())?; // Color mode: RGB (3)

    // 2. Color Mode Data Section (empty)
    writer.write_all(&0u32.to_be_bytes())?;

    // 3. Image Resources Section (empty)
    writer.write_all(&0u32.to_be_bytes())?;

    // 4. Layer and Mask Information Section
    let layer_info = build_layer_info(width, height, layers);
    let global_mask_len: u32 = 0;
    let lm_total_len = 4u32 + (layer_info.len() as u32) + 4u32 + global_mask_len;

    writer.write_all(&lm_total_len.to_be_bytes())?;
    writer.write_all(&(layer_info.len() as u32).to_be_bytes())?;
    writer.write_all(&layer_info)?;
    writer.write_all(&global_mask_len.to_be_bytes())?;

    // 5. Image Data Section (merged RGB preview, PackBits RLE)
    write_merged_image_data(writer, width, height, merged_rgb)?;

    Ok(())
}

fn build_layer_info(width: u32, height: u32, layers: &[PsdLayer<'_>]) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;

    // 各レイヤーの各チャンネル (-1: A, 0: R, 1: G, 2: B) を事前に RLE 圧縮してサイズを確定
    let mut encoded_layers: Vec<[Vec<u8>; 4]> = Vec::with_capacity(layers.len());
    for layer in layers {
        let ch_a = encode_planar_channel_rle(layer.rgba, w, h, 4, 3);
        let ch_r = encode_planar_channel_rle(layer.rgba, w, h, 4, 0);
        let ch_g = encode_planar_channel_rle(layer.rgba, w, h, 4, 1);
        let ch_b = encode_planar_channel_rle(layer.rgba, w, h, 4, 2);
        encoded_layers.push([ch_a, ch_r, ch_g, ch_b]);
    }

    let mut buf = Vec::new();
    // Layer count (i16)
    buf.extend_from_slice(&(layers.len() as i16).to_be_bytes());

    // Layer records
    let channel_ids: [i16; 4] = [-1, 0, 1, 2];
    for (layer, channels) in layers.iter().zip(encoded_layers.iter()) {
        // Bounding rectangle: top, left, bottom, right
        buf.extend_from_slice(&0i32.to_be_bytes());
        buf.extend_from_slice(&0i32.to_be_bytes());
        buf.extend_from_slice(&(height as i32).to_be_bytes());
        buf.extend_from_slice(&(width as i32).to_be_bytes());

        // Number of channels
        buf.extend_from_slice(&4u16.to_be_bytes());
        for (ch_id, ch_data) in channel_ids.iter().zip(channels.iter()) {
            buf.extend_from_slice(&ch_id.to_be_bytes());
            // 2 bytes for compression method + payload bytes
            let total_ch_len = (2 + ch_data.len()) as u32;
            buf.extend_from_slice(&total_ch_len.to_be_bytes());
        }

        // Blend mode signature & key
        buf.extend_from_slice(b"8BIM");
        buf.extend_from_slice(b"norm");
        buf.push(layer.opacity);
        buf.push(0); // Clipping: base
        let flags = if layer.visible { 0u8 } else { 0x02 };
        buf.push(flags);
        buf.push(0); // Filler

        // Extra data field
        let mut extra = Vec::new();
        extra.extend_from_slice(&0u32.to_be_bytes()); // Layer mask data (empty)
        extra.extend_from_slice(&0u32.to_be_bytes()); // Layer blending ranges (empty)

        // Pascal string (padded to multiple of 4 bytes)
        let ascii_bytes = layer.ascii_name.as_bytes();
        let name_len = ascii_bytes.len().min(255);
        extra.push(name_len as u8);
        extra.extend_from_slice(&ascii_bytes[..name_len]);
        let pascal_total = 1 + name_len;
        let pad = (4 - (pascal_total % 4)) % 4;
        extra.resize(extra.len() + pad, 0);

        // Additional Layer Information: 'luni' (Unicode layer name)
        let utf16: Vec<u16> = layer.unicode_name.encode_utf16().collect();
        let mut luni_data = Vec::with_capacity(4 + utf16.len() * 2 + 2);
        luni_data.extend_from_slice(&(utf16.len() as u32).to_be_bytes());
        for unit in &utf16 {
            luni_data.extend_from_slice(&unit.to_be_bytes());
        }
        // 4バイト境界に揃える（PSD仕様で安全）
        while luni_data.len() % 4 != 0 {
            luni_data.push(0);
        }
        extra.extend_from_slice(b"8BIM");
        extra.extend_from_slice(b"luni");
        extra.extend_from_slice(&(luni_data.len() as u32).to_be_bytes());
        extra.extend_from_slice(&luni_data);

        buf.extend_from_slice(&(extra.len() as u32).to_be_bytes());
        buf.extend_from_slice(&extra);
    }

    // Channel image data
    for channels in &encoded_layers {
        for ch_data in channels {
            buf.extend_from_slice(&1u16.to_be_bytes()); // Compression: 1 (RLE / PackBits)
            buf.extend_from_slice(ch_data);
        }
    }

    // Layer info length must be even
    if buf.len() % 2 != 0 {
        buf.push(0);
    }

    buf
}

fn encode_planar_channel_rle(
    pixels: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    offset: usize,
) -> Vec<u8> {
    let mut row_buf = vec![0u8; width];
    let mut encoded_rows: Vec<Vec<u8>> = Vec::with_capacity(height);
    let mut total_payload = 0usize;

    for y in 0..height {
        let row_start = y * width * stride;
        for x in 0..width {
            row_buf[x] = pixels[row_start + x * stride + offset];
        }
        let enc = packbits_encode(&row_buf);
        total_payload += enc.len();
        encoded_rows.push(enc);
    }

    let mut out = Vec::with_capacity(height * 2 + total_payload);
    for enc in &encoded_rows {
        out.extend_from_slice(&(enc.len() as u16).to_be_bytes());
    }
    for enc in encoded_rows {
        out.extend_from_slice(&enc);
    }
    out
}

fn write_merged_image_data<W: Write>(
    writer: &mut W,
    width: u32,
    height: u32,
    merged_rgb: &[u8],
) -> io::Result<()> {
    let w = width as usize;
    let h = height as usize;
    let mut row_buf = vec![0u8; w];
    let mut all_rows: Vec<Vec<u8>> = Vec::with_capacity(h * 3);

    for ch in 0..3 {
        for y in 0..h {
            let row_start = y * w * 3;
            for x in 0..w {
                row_buf[x] = merged_rgb[row_start + x * 3 + ch];
            }
            all_rows.push(packbits_encode(&row_buf));
        }
    }

    // Compression method: 1 (RLE / PackBits)
    writer.write_all(&1u16.to_be_bytes())?;
    // Byte counts for all scanlines (3 * height)
    for enc in &all_rows {
        writer.write_all(&(enc.len() as u16).to_be_bytes())?;
    }
    // Compressed scanlines
    for enc in &all_rows {
        writer.write_all(enc)?;
    }
    Ok(())
}

/// 標準 PackBits (RLE) エンコーダ
pub fn packbits_encode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 2 + 4);
    let n = input.len();
    let mut i = 0;

    while i < n {
        // 同じバイトの連続長を数える
        let mut run = 1;
        while i + run < n && run < 128 && input[i + run] == input[i] {
            run += 1;
        }

        if run >= 3 {
            // 繰り返しラン: header = (257 - run) as u8 == (1 - run as i8) as u8
            out.push((1i32 - run as i32) as i8 as u8);
            out.push(input[i]);
            i += run;
        } else {
            // リテラルランを集める
            let lit_start = i;
            let mut lit_len = 0;
            while i < n && lit_len < 128 {
                let mut next_run = 1;
                while i + next_run < n && next_run < 3 && input[i + next_run] == input[i] {
                    next_run += 1;
                }
                if next_run >= 3 && lit_len > 0 {
                    break;
                }
                i += 1;
                lit_len += 1;
            }
            out.push((lit_len - 1) as u8);
            out.extend_from_slice(&input[lit_start..lit_start + lit_len]);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packbits_decode(encoded: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < encoded.len() {
            let n = encoded[i] as i8;
            i += 1;
            if n >= 0 {
                let count = (n as usize) + 1;
                out.extend_from_slice(&encoded[i..i + count]);
                i += count;
            } else if n != -128 {
                let count = (1 - n as i32) as usize;
                let val = encoded[i];
                i += 1;
                out.resize(out.len() + count, val);
            }
        }
        out
    }

    #[test]
    fn packbits_roundtrip() {
        let data = vec![0u8, 0, 0, 0, 1, 2, 3, 4, 4, 4, 4, 4, 5, 6, 6, 7];
        let enc = packbits_encode(&data);
        let dec = packbits_decode(&enc);
        assert_eq!(data, dec);
    }

    #[test]
    fn writes_valid_psd_header() {
        let w = 4u32;
        let h = 4u32;
        let white = vec![255u8; (w * h * 4) as usize];
        let merged = vec![255u8; (w * h * 3) as usize];
        let layers = [PsdLayer {
            ascii_name: "Paper",
            unicode_name: "用紙",
            rgba: &white,
            opacity: 255,
            visible: true,
        }];
        let mut out = Vec::new();
        write_psd(&mut out, w, h, &layers, &merged).unwrap();
        assert_eq!(&out[0..4], b"8BPS");
    }
}
