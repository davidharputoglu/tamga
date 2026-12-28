//! Pochettes : livret et arrière d'un boîtier de CD (avec les tranches), étiquette ronde du disque,
//! jaquette de boîtier DVD et Blu-ray. L'écran de TAMGA dessine chaque partie en couleurs ; ici elles
//! sont mises dans un PDF à leur vraie taille (feuilles A4), avec les traits de coupe et de pliage.

use anyhow::{anyhow, bail, Result};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

/// Une partie de pochette : sa taille (mm), ses plis (positions depuis la gauche, mm) et si elle est ronde.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub w: f64,
    pub h: f64,
    pub folds: Vec<f64>,
    /// Étiquette de disque : diamètre du trou du milieu (mm).
    pub hole: Option<f64>,
}

/// Tailles des parties (boîtiers du commerce) :
/// - « front » : livret du boîtier de CD, 120 × 120 mm ;
/// - « back » : arrière du boîtier de CD, 150 × 118 mm, deux tranches de 6,5 mm ;
/// - « label » : étiquette du disque, 117 mm, trou de 41 mm ;
/// - « dvd » : jaquette du boîtier DVD, 273 × 183 mm (dos 129,5, tranche 14, devant 129,5) ;
/// - « bluray » : jaquette du boîtier Blu-ray, 269 × 148 mm (dos 128,5, tranche 12, devant 128,5).
pub fn shape(kind: &str) -> Option<Shape> {
    Some(match kind {
        "front" => Shape { w: 120.0, h: 120.0, folds: vec![], hole: None },
        "back" => Shape { w: 150.0, h: 118.0, folds: vec![6.5, 143.5], hole: None },
        "label" => Shape { w: 117.0, h: 117.0, folds: vec![], hole: Some(41.0) },
        "dvd" => Shape { w: 273.0, h: 183.0, folds: vec![129.5, 143.5], hole: None },
        "bluray" => Shape { w: 269.0, h: 148.0, folds: vec![128.5, 140.5], hole: None },
        _ => return None,
    })
}

/// Une partie dessinée par l'écran : son genre et son image (JPEG).
pub struct Part {
    pub kind: String,
    pub jpeg: Vec<u8>,
}

const MM: f64 = 72.0 / 25.4;
const A4: (f64, f64) = (210.0, 297.0);
const MARGIN: f64 = 12.0;
const GAP: f64 = 14.0;

/// Où va chaque partie : (page, x, y depuis le haut, mm). Les petites parties se suivent sur des pages A4
/// en hauteur ; une jaquette de DVD ou de Blu-ray a sa page A4 en largeur.
pub fn layout(shapes: &[Shape]) -> Vec<(usize, bool, f64, f64)> {
    let mut out = Vec::new();
    let mut page = 0usize;
    let mut y = MARGIN;
    let mut started = false;
    for s in shapes {
        let landscape = s.w > A4.0 - 2.0 * MARGIN;
        if landscape {
            if started {
                page += 1;
            }
            let (pw, ph) = (A4.1, A4.0);
            out.push((page, true, (pw - s.w) / 2.0, (ph - s.h) / 2.0));
            page += 1;
            started = false;
            y = MARGIN;
            continue;
        }
        if started && y + s.h > A4.1 - MARGIN {
            page += 1;
            y = MARGIN;
        }
        out.push((page, false, (A4.0 - s.w) / 2.0, y));
        y += s.h + GAP;
        started = true;
    }
    out
}

/// Traits de coupe (aux coins, en dehors), de pliage (en dehors, en pointillés) et cercles d'une
/// étiquette ronde. `x`, `y` : coin en bas à gauche (points PDF).
fn marks(s: &Shape, x: f64, y: f64) -> String {
    let mut c = String::new();
    let (w, h) = (s.w * MM, s.h * MM);
    let (gap, len) = (2.0 * MM, 6.0 * MM);
    c += "q 0.35 w 0 G\n";
    if let Some(hole) = s.hole {
        // Cercles : le bord du disque et le trou.
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        for r in [w / 2.0, hole * MM / 2.0] {
            let k = 0.552_284_75 * r;
            let _ = writeln!(c, "{:.2} {:.2} m", cx + r, cy);
            let _ = writeln!(c, "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c", cx + r, cy + k, cx + k, cy + r, cx, cy + r);
            let _ = writeln!(c, "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c", cx - k, cy + r, cx - r, cy + k, cx - r, cy);
            let _ = writeln!(c, "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c", cx - r, cy - k, cx - k, cy - r, cx, cy - r);
            let _ = writeln!(c, "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c S", cx + k, cy - r, cx + r, cy - k, cx + r, cy);
        }
        // Repères en croix autour du disque.
        for (dx, dy) in [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)] {
            let (px, py) = (x + w / 2.0 + dx * (w / 2.0 + gap), y + h / 2.0 + dy * (h / 2.0 + gap));
            let _ = writeln!(c, "{:.2} {:.2} m {:.2} {:.2} l S", px, py, px + dx * len, py + dy * len);
        }
    } else {
        for (cx, cy, sx, sy) in [(x, y, -1.0, -1.0), (x + w, y, 1.0, -1.0), (x, y + h, -1.0, 1.0), (x + w, y + h, 1.0, 1.0)] {
            let _ = writeln!(c, "{:.2} {:.2} m {:.2} {:.2} l S", cx + sx * gap, cy, cx + sx * (gap + len), cy);
            let _ = writeln!(c, "{:.2} {:.2} m {:.2} {:.2} l S", cx, cy + sy * gap, cx, cy + sy * (gap + len));
        }
        c += "[2 2] 0 d\n";
        for f in &s.folds {
            let fx = x + f * MM;
            let _ = writeln!(c, "{:.2} {:.2} m {:.2} {:.2} l S", fx, y - gap, fx, y - gap - len);
            let _ = writeln!(c, "{:.2} {:.2} m {:.2} {:.2} l S", fx, y + h + gap, fx, y + h + gap + len);
        }
    }
    c += "Q\n";
    c
}

/// Taille d'une image JPEG (pixels).
fn jpeg_size(data: &[u8]) -> Result<(u32, u32)> {
    let r = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()?;
    if r.format() != Some(image::ImageFormat::Jpeg) {
        bail!("err.cover_image");
    }
    Ok(r.into_dimensions().map_err(|_| anyhow!("err.cover_image"))?)
}

/// Fait le PDF : chaque partie à sa vraie taille, sur des feuilles A4, avec ses traits de coupe.
pub fn pdf(parts: &[Part], out: &Path) -> Result<()> {
    if parts.is_empty() {
        bail!("err.cover_nothing");
    }
    let shapes: Vec<Shape> = parts.iter().map(|p| shape(&p.kind).ok_or_else(|| anyhow!("err.cover_kind: {}", p.kind))).collect::<Result<_>>()?;
    let places = layout(&shapes);
    let pages = places.iter().map(|p| p.0).max().unwrap_or(0) + 1;
    // Objets : 1 catalogue, 2 pages, puis pour chaque page (page, contenu), puis les images.
    let mut objects: Vec<Vec<u8>> = vec![Vec::new(), Vec::new()];
    let first_image = 3 + 2 * pages;
    let mut kids = Vec::new();
    for page in 0..pages {
        let on: Vec<usize> = (0..parts.len()).filter(|i| places[*i].0 == page).collect();
        let landscape = on.first().is_some_and(|i| places[*i].1);
        let (pw, ph) = if landscape { (A4.1, A4.0) } else { A4 };
        let mut content = String::new();
        let mut res = String::new();
        for i in &on {
            let (_, _, xm, ym) = places[*i];
            let s = &shapes[*i];
            let (x, y) = (xm * MM, (ph - ym - s.h) * MM);
            let _ = writeln!(content, "q {:.3} 0 0 {:.3} {:.3} {:.3} cm /Im{i} Do Q", s.w * MM, s.h * MM, x, y);
            content += &marks(s, x, y);
            let _ = write!(res, "/Im{i} {} 0 R ", first_image + i);
        }
        let page_obj = 3 + 2 * page;
        kids.push(format!("{page_obj} 0 R"));
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /XObject << {res}>> >> /Contents {} 0 R >>", pw * MM, ph * MM, page_obj + 1).into_bytes());
        let mut c = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        c.extend_from_slice(content.as_bytes());
        c.extend_from_slice(b"\nendstream");
        objects.push(c);
    }
    for p in parts {
        let (w, h) = jpeg_size(&p.jpeg)?;
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", p.jpeg.len()).into_bytes();
        o.extend_from_slice(&p.jpeg);
        o.extend_from_slice(b"\nendstream");
        objects.push(o);
    }
    objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    objects[1] = format!("<< /Type /Pages /Kids [{}] /Count {pages} >>", kids.join(" ")).into_bytes();
    let mut buf: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::new();
    for (n, o) in objects.iter().enumerate() {
        offsets.push(buf.len());
        buf.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        buf.extend_from_slice(o);
        buf.extend_from_slice(b"\nendobj\n");
    }
    let xref = buf.len();
    buf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for off in offsets {
        buf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    buf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Producer (TAMGA) >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    let tmp = out.with_extension("pdf.part");
    std::fs::File::create(&tmp)?.write_all(&buf)?;
    std::fs::rename(&tmp, out)?;
    Ok(())
}

/// « data:image/jpeg;base64,… » ou base64 seul → octets.
pub fn from_base64(data: &str) -> Result<Vec<u8>> {
    use base64::Engine;
    let b64 = data.split_once("base64,").map(|(_, b)| b).unwrap_or(data);
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|_| anyhow!("err.cover_image"))
}

/// Enregistre une image (base64) telle quelle : l'étiquette en PNG pour une imprimante de disques.
pub fn save_image(data: &str, out: &Path) -> Result<()> {
    let bytes = from_base64(data)?;
    let tmp = out.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, out)?;
    Ok(())
}

/// Une image de l'ordinateur pour la pochette (fond, photo) : « data:… » que l'écran sait afficher.
/// Les très grandes photos sont réduites (4 000 points de côté au plus : assez pour imprimer).
pub fn image_data_url(path: &Path) -> Result<String> {
    use base64::Engine;
    let bytes = std::fs::read(path).map_err(|_| anyhow!("err.cover_image"))?;
    let img = image::load_from_memory(&bytes).map_err(|_| anyhow!("err.cover_image"))?;
    let img = if img.width().max(img.height()) > 4000 { img.resize(4000, 4000, image::imageops::FilterType::Lanczos3) } else { img };
    let mut out = Vec::new();
    // PNG si l'image a de la transparence, sinon JPEG (bien plus léger).
    let (mime, fmt) = if img.color().has_alpha() { ("image/png", image::ImageFormat::Png) } else { ("image/jpeg", image::ImageFormat::Jpeg) };
    let img = if fmt == image::ImageFormat::Jpeg { image::DynamicImage::ImageRgb8(img.to_rgb8()) } else { img };
    img.write_to(&mut std::io::Cursor::new(&mut out), fmt).map_err(|_| anyhow!("err.cover_image"))?;
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(out)))
}

/// Importe une pochette : une image (JPG, PNG, WebP, BMP, GIF, TIFF, ICO) ou la première page d'un PDF
/// (Linux : pdftoppm ; err.cover_need_pdftoppm s'il manque). Rend « data:… » pour l'écran.
pub fn import(path: &Path) -> Result<String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let is_pdf = ext == "pdf" || std::fs::read(path).map(|b| b.starts_with(b"%PDF")).unwrap_or(false);
    if !is_pdf {
        return image_data_url(path);
    }
    if cfg!(windows) {
        bail!("err.cover_pdf_windows");
    }
    if crate::distro::which("pdftoppm").is_none() {
        bail!("err.cover_need_pdftoppm");
    }
    let dir = tempfile::tempdir()?;
    let base = dir.path().join("page");
    let o = std::process::Command::new("pdftoppm").args(["-png", "-scale-to", "3000", "-f", "1", "-l", "1", "-singlefile"]).arg(path).arg(&base).output()?;
    let png = base.with_extension("png");
    if !o.status.success() || !png.is_file() {
        bail!("err.cover_image");
    }
    image_data_url(&png)
}

/// Installe l'outil qui lit les PDF (Linux : poppler-utils, un mot de passe).
pub fn install_pdf_tool(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    if crate::distro::which("pdftoppm").is_some() {
        return Ok(());
    }
    let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.cover_need_pdftoppm") };
    crate::builddeps::install(&[crate::builddeps::Need::Tool("pdftoppm".into())], m, elevation, on_line)?;
    if crate::distro::which("pdftoppm").is_none() {
        bail!("err.cover_need_pdftoppm");
    }
    Ok(())
}

/// Enregistre une partie refaite (`data` : PNG de l'écran) dans le format de `out` : PNG, JPG, WebP,
/// BMP, TIFF, ou PDF à la vraie taille (`kind` : la partie). JPG et BMP n'ont pas de transparence : fond
/// blanc.
pub fn save_part(kind: &str, data: &str, out: &Path) -> Result<()> {
    let bytes = from_base64(data)?;
    let img = image::load_from_memory(&bytes).map_err(|_| anyhow!("err.cover_image"))?;
    let ext = out.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let white = || {
        let rgba = img.to_rgba8();
        let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
        for (x, y, p) in rgba.enumerate_pixels() {
            let a = p[3] as u32;
            let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
            rgb.put_pixel(x, y, image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])]));
        }
        rgb
    };
    let tmp = out.with_extension(format!("{ext}.part"));
    match ext.as_str() {
        "png" => std::fs::write(&tmp, &bytes)?,
        "jpg" | "jpeg" => {
            let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 95).encode_image(&white())?;
        }
        "bmp" => white().save_with_format(&tmp, image::ImageFormat::Bmp)?,
        "webp" => {
            let rgba = img.to_rgba8();
            let f = std::fs::File::create(&tmp)?;
            image::codecs::webp::WebPEncoder::new_lossless(f).encode(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)?;
        }
        "tif" | "tiff" => img.to_rgba8().save_with_format(&tmp, image::ImageFormat::Tiff)?,
        "pdf" => {
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92).encode_image(&white())?;
            pdf(&[Part { kind: kind.into(), jpeg }], &tmp)?;
        }
        _ => bail!("err.cover_format"),
    }
    std::fs::rename(&tmp, out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 128]));
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&img).unwrap();
        out
    }

    #[test]
    fn shapes_and_pages() {
        assert_eq!(shape("back").unwrap().folds, vec![6.5, 143.5]);
        assert!(shape("affiche").is_none());
        let s: Vec<Shape> = ["front", "back", "label", "dvd", "bluray"].iter().map(|k| shape(k).unwrap()).collect();
        let l = layout(&s);
        // Livret et arrière sur la page 1 ; l'étiquette sur la page 2 ; DVD et Blu-ray chacun sur leur page.
        assert_eq!(l.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), vec![(0, false), (0, false), (1, false), (2, true), (3, true)]);
        assert!((l[0].2 - 45.0).abs() < 1e-9 && (l[0].3 - 12.0).abs() < 1e-9);
        assert!((l[1].3 - (12.0 + 120.0 + 14.0)).abs() < 1e-9);
        assert!(l[1].3 + 118.0 <= 297.0 - 12.0);
        assert!((l[3].2 - (297.0 - 273.0) / 2.0).abs() < 1e-9);
    }

    #[test]
    fn makes_pdf() {
        let d = tempfile::tempdir().unwrap();
        let out = d.path().join("pochette.pdf");
        let parts = vec![Part { kind: "front".into(), jpeg: jpeg(142, 142) }, Part { kind: "label".into(), jpeg: jpeg(138, 138) }, Part { kind: "dvd".into(), jpeg: jpeg(322, 216) }];
        pdf(&parts, &out).unwrap();
        let b = std::fs::read(&out).unwrap();
        let t = String::from_utf8_lossy(&b);
        assert!(t.starts_with("%PDF-1.4") && t.trim_end().ends_with("%%EOF"));
        assert_eq!(t.matches("/Type /Page ").count(), 2);
        assert!(t.contains("/Count 2") && t.contains("/Filter /DCTDecode") && t.contains("/Width 322 /Height 216"));
        // Livret : 120 mm = 340,157 points ; jaquette DVD en largeur (A4 : 841,89 × 595,28).
        assert!(t.contains("340.157 0 0 340.157"), "{t}");
        assert!(t.contains("/MediaBox [0 0 841.89 595.28]"));
        // Les positions de la table xref sont justes (comptées en octets).
        let find = |needle: &[u8]| b.windows(needle.len()).rposition(|w| w == needle).unwrap();
        let xref = find(b"startxref\n");
        let tail = String::from_utf8_lossy(&b[xref + 10..]).to_string();
        let at: usize = tail.lines().next().unwrap().trim().parse().unwrap();
        assert!(b[at..].starts_with(b"xref"));
        let table = String::from_utf8_lossy(&b[at..]).to_string();
        for (n, line) in table.lines().skip(3).take_while(|l| l.ends_with(" n ")).enumerate() {
            let off: usize = line[..10].parse().unwrap();
            assert!(b[off..].starts_with(format!("{} 0 obj", n + 1).as_bytes()), "objet {}", n + 1);
        }
        if crate::distro::which("pdfinfo").is_some() {
            let o = std::process::Command::new("pdfinfo").arg(&out).output().unwrap();
            let info = String::from_utf8_lossy(&o.stdout);
            assert!(o.status.success() && info.lines().any(|l| l.starts_with("Pages:") && l.trim_end().ends_with(" 2")), "{info}");
            assert!(!String::from_utf8_lossy(&o.stderr).contains("Syntax Error"), "{}", String::from_utf8_lossy(&o.stderr));
        }
        assert!(pdf(&[], &out).is_err());
        // Images : lues pour l'écran, et enregistrées.
        let png = d.path().join("photo.png");
        image::RgbaImage::from_pixel(30, 20, image::Rgba([10, 200, 30, 128])).save(&png).unwrap();
        let url = image_data_url(&png).unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
        let jpg = d.path().join("photo.jpg");
        std::fs::write(&jpg, jpeg(50, 40)).unwrap();
        let url2 = image_data_url(&jpg).unwrap();
        assert!(url2.starts_with("data:image/jpeg;base64,"));
        assert_eq!(jpeg_size(&from_base64(&url2).unwrap()).unwrap(), (50, 40));
        save_image(&url, &d.path().join("etiquette.png")).unwrap();
        assert_eq!(image::open(d.path().join("etiquette.png")).unwrap().width(), 30);
        assert!(image_data_url(&d.path().join("pochette.pdf")).is_err());
        // Une partie refaite dans tous les formats ; l'étiquette garde sa transparence en PNG, WebP, TIFF.
        for ext in ["png", "jpg", "webp", "bmp", "tiff", "pdf"] {
            let out = d.path().join(format!("refaite.{ext}"));
            save_part("front", &url, &out).unwrap();
            if ext == "pdf" {
                assert!(std::fs::read(&out).unwrap().starts_with(b"%PDF"));
                continue;
            }
            let back = image::open(&out).unwrap();
            assert_eq!((back.width(), back.height()), (30, 20), "{ext}");
            let alpha = back.color().has_alpha();
            assert_eq!(alpha, matches!(ext, "png" | "webp" | "tiff"), "{ext}");
        }
        assert!(save_part("front", &url, &d.path().join("x.doc")).is_err());
        // Importer : une image (TIFF compris), ou la première page d'un PDF (Linux, avec pdftoppm).
        assert!(import(&d.path().join("refaite.tiff")).unwrap().starts_with("data:image/png"));
        if !cfg!(windows) && crate::distro::which("pdftoppm").is_some() {
            let u = import(&d.path().join("refaite.pdf")).unwrap();
            assert!(u.starts_with("data:image/jpeg"), "{}", &u[..30]);
            let img = image::load_from_memory(&from_base64(&u).unwrap()).unwrap();
            assert!(img.width().max(img.height()) == 3000, "plus grand côté : 3 000 points");
        }
        assert!(pdf(&[Part { kind: "front".into(), jpeg: b"pas une image".to_vec() }], &out).is_err());
    }
}
