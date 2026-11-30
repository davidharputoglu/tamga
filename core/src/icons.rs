//! Icônes des programmes : image choisie, icône trouvée dans le .jar, ou icône créée par TAMGA
//! (initiales sur un carré arrondi coloré). Tailles pour Linux (PNG 16 à 512 px) et
//! fichier .ico pour Windows.
//! Program icons: user image, embedded icon, or a generated one; Linux PNG sizes and Windows .ico.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use anyhow::{Context, Result};
use image::{imageops::FilterType, DynamicImage, ImageFormat, Rgba, RgbaImage};

/// Police des initiales (Noto Sans Bold, licence SIL OFL 1.1, voir assets/OFL-NotoSans.txt).
const FONT: &[u8] = include_bytes!("../assets/NotoSans-Bold-subset.ttf");

/// Tailles installées dans /usr/share/icons/hicolor.
pub const LINUX_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];
/// Tailles du fichier .ico de Windows.
pub const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// Lit une image (PNG, JPG, BMP, GIF, WebP, ICO) et la rend carrée.
pub fn load(data: &[u8]) -> Result<RgbaImage> {
    let img = image::load_from_memory(data).map_err(|_| anyhow::anyhow!("err.icon_unreadable"))?;
    Ok(square(img))
}

/// Centre l'image dans un carré transparent (sans la déformer).
fn square(img: DynamicImage) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    if w == h {
        return img.to_rgba8();
    }
    let s = w.max(h);
    let mut canvas = RgbaImage::from_pixel(s, s, Rgba([0, 0, 0, 0]));
    image::imageops::overlay(&mut canvas, &img.to_rgba8(), ((s - w) / 2) as i64, ((s - h) / 2) as i64);
    canvas
}

/// Initiales d'un nom : « Bonjour TAMGA » → « BT », « jpegoptim » → « J ».
pub fn initials(title: &str) -> String {
    let words: Vec<&str> = title.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut s: String = words.iter().take(2).filter_map(|w| w.chars().next()).collect();
    if s.is_empty() {
        s = "?".into();
    }
    s.to_uppercase()
}

/// Couleur choisie d'après le nom (toujours la même pour un même programme).
fn color_for(title: &str) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 10] = [
        [0, 123, 153], [0, 150, 136], [46, 125, 50], [104, 159, 56], [245, 124, 0],
        [216, 67, 21], [194, 24, 91], [123, 31, 162], [69, 39, 160], [21, 101, 192],
    ];
    let h = title.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    PALETTE[(h % PALETTE.len() as u32) as usize]
}

/// Icône créée par TAMGA : carré arrondi coloré avec les initiales en blanc (512 × 512).
pub fn generated(title: &str) -> RgbaImage {
    let size = 512u32;
    let [r, g, b] = color_for(title);
    let mut img = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    // Carré arrondi avec un léger dégradé (plus clair en haut).
    let radius = 96.0f32;
    let margin = 24.0f32;
    let (lo, hi) = (margin, size as f32 - margin);
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = fx.clamp(lo + radius, hi - radius);
            let cy = fy.clamp(lo + radius, hi - radius);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let inside = fx >= lo && fx <= hi && fy >= lo && fy <= hi;
            let alpha = if !inside { 0.0 } else { (radius + 0.5 - d).clamp(0.0, 1.0) };
            if alpha > 0.0 {
                let t = (fy - lo) / (hi - lo);
                let shade = |c: u8| ((c as f32) * (1.12 - 0.24 * t)).clamp(0.0, 255.0) as u8;
                img.put_pixel(x, y, Rgba([shade(r), shade(g), shade(b), (alpha * 255.0) as u8]));
            }
        }
    }
    // Initiales en blanc, centrées.
    if let Ok(font) = FontRef::try_from_slice(FONT) {
        let text = initials(title);
        let px = if text.chars().count() > 1 { 230.0 } else { 300.0 };
        let scaled = font.as_scaled(PxScale::from(px));
        let width: f32 = text.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum();
        let mut x = (size as f32 - width) / 2.0;
        let baseline = (size as f32 + scaled.ascent() + scaled.descent()) / 2.0;
        for c in text.chars() {
            let gid = font.glyph_id(c);
            let glyph = gid.with_scale_and_position(PxScale::from(px), ab_glyph::point(x, baseline));
            x += scaled.h_advance(gid);
            if let Some(outline) = font.outline_glyph(glyph) {
                let bb = outline.px_bounds();
                outline.draw(|gx, gy, cov| {
                    let (ix, iy) = (bb.min.x as i32 + gx as i32, bb.min.y as i32 + gy as i32);
                    if ix >= 0 && iy >= 0 && (ix as u32) < size && (iy as u32) < size {
                        let p = img.get_pixel_mut(ix as u32, iy as u32);
                        let a = cov.clamp(0.0, 1.0);
                        for k in 0..3 {
                            p.0[k] = (p.0[k] as f32 * (1.0 - a) + 255.0 * a) as u8;
                        }
                    }
                });
            }
        }
    }
    img
}

/// Image redimensionnée, encodée en PNG.
pub fn png(img: &RgbaImage, size: u32) -> Result<Vec<u8>> {
    let resized = if img.width() == size { img.clone() } else { image::imageops::resize(img, size, size, FilterType::Lanczos3) };
    let mut out = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(resized).write_to(&mut out, ImageFormat::Png).context("encodage PNG")?;
    Ok(out.into_inner())
}

/// Fichier .ico de Windows (images PNG de 16 à 256 px).
pub fn ico(img: &RgbaImage) -> Result<Vec<u8>> {
    let images: Vec<(u32, Vec<u8>)> = ICO_SIZES.iter().map(|s| Ok((*s, png(img, *s)?))).collect::<Result<_>>()?;
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (s, data) in &images {
        let dim = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // plans
        out.extend_from_slice(&32u16.to_le_bytes()); // bits par pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        out.extend_from_slice(data);
    }
    Ok(out)
}

/// « data:image/png;base64,… » pour l'aperçu dans l'interface.
pub fn data_url(img: &RgbaImage) -> String {
    use base64::Engine;
    let p = png(img, 128).unwrap_or_default();
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_icon_and_ico() {
        assert_eq!(initials("Bonjour TAMGA"), "BT");
        assert_eq!(initials("jpegoptim"), "J");
        assert_eq!(initials("çiçek dağı"), "ÇD");
        let img = generated("Bonjour TAMGA");
        assert_eq!(img.dimensions(), (512, 512));
        // Le centre (lettres blanches ou fond coloré) n'est pas transparent ; le coin l'est.
        assert!(img.get_pixel(256, 256).0[3] > 200);
        assert_eq!(img.get_pixel(2, 2).0[3], 0);
        let ico = ico(&img).unwrap();
        assert_eq!(&ico[..4], &[0, 0, 1, 0]);
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 7);
        let back = image::load_from_memory_with_format(&ico, ImageFormat::Ico).unwrap();
        assert_eq!(back.width(), 256);
        let p = png(&img, 48).unwrap();
        assert_eq!(image::load_from_memory(&p).unwrap().width(), 48);
    }
}
