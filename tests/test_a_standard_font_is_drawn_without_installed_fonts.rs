//! ISO 32000-1:2008 §9.6.2.2 has a reader supply the standard 14 fonts when a
//! file does not embed them. On a host with no fonts installed (a minimal
//! container) that leaves the faces the library carries: the text is drawn
//! with them, as letters rather than as filled boxes.
//!
//! Every test here hides the host's fonts, so this is a test binary of its
//! own. Fontconfig is what the host's fonts are read through on Linux only.
#![cfg(all(feature = "rendering", target_os = "linux"))]

use pdf_oxide::rendering::{render_page, RenderOptions};
use pdf_oxide::PdfDocument;

/// Leaves the process a fontconfig configuration that lists one empty
/// directory. Called before anything is rendered, as the host's fonts are read
/// once.
fn hide_installed_fonts() {
    static HIDDEN: std::sync::Once = std::sync::Once::new();
    HIDDEN.call_once(|| {
        let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("no_installed_fonts");
        let fonts = root.join("fonts");
        std::fs::create_dir_all(&fonts).expect("an empty font directory");
        let config = root.join("fonts.conf");
        let listed = format!("<fontconfig><dir>{}</dir></fontconfig>", fonts.display());
        std::fs::write(&config, listed).expect("a fontconfig file");
        std::env::set_var("FONTCONFIG_FILE", &config);
    });
}

const SIDE: usize = 100;

/// Whether each pixel of a 100 x 100 page is dark where `text` is shown at
/// 80 pt in the font `base`, which is not embedded.
fn page(base: &str, text: &str) -> Vec<bool> {
    hide_installed_fonts();
    let content = format!("BT /F1 80 Tf 10 20 Td ({text}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} >>"),
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF").as_bytes(),
    );
    let doc = PdfDocument::from_bytes(pdf).expect("a well-formed page");
    let options = RenderOptions::with_dpi(72).as_raw();
    let image = render_page(&doc, 0, &options).expect("the page renders");
    let dark: Vec<bool> = image.data.chunks(4).map(|p| p[0] < 128).collect();
    assert_eq!(dark.len(), SIDE * SIDE);
    dark
}

fn ink(page: &[bool]) -> usize {
    page.iter().filter(|dark| **dark).count()
}

/// The share of the smallest rectangle around the ink that is inked: 1 for a
/// filled box, 0 for a page with no ink.
fn fill(page: &[bool]) -> f64 {
    let dark = || (0..page.len()).filter(|&i| page[i]);
    let columns = || dark().map(|i| i % SIDE);
    let rows = || dark().map(|i| i / SIDE);
    let (Some(left), Some(right)) = (columns().min(), columns().max()) else {
        return 0.0;
    };
    let (Some(top), Some(bottom)) = (rows().min(), rows().max()) else {
        return 0.0;
    };
    ink(page) as f64 / ((right - left + 1) * (bottom - top + 1)) as f64
}

/// No glyph asked for here (`R`, a small alpha, a pair of scissors) fills the
/// rectangle around it.
#[test]
fn test_each_standard_font_draws_a_glyph_and_no_box() {
    for (base, text) in [
        ("Helvetica", "R"),
        ("Helvetica-Bold", "R"),
        ("Helvetica-Oblique", "R"),
        ("Helvetica-BoldOblique", "R"),
        ("Times-Roman", "R"),
        ("Times-Bold", "R"),
        ("Times-Italic", "R"),
        ("Times-BoldItalic", "R"),
        ("Courier", "R"),
        ("Courier-Bold", "R"),
        ("Courier-Oblique", "R"),
        ("Courier-BoldOblique", "R"),
        ("Symbol", "a"),
        ("ZapfDingbats", "\\\""),
    ] {
        let filled = fill(&page(base, text));
        assert!((0.05..0.8).contains(&filled), "{base}: {filled:.2} of the box is inked");
    }
}

/// An `O` is a ring and an `L` a corner: the page has the letter's own shape.
#[test]
fn test_a_letter_has_its_own_shape() {
    let shown = page("Helvetica", "L");
    let dark = || (0..shown.len()).filter(|&i| shown[i]);
    let rows = || dark().map(|i| i / SIDE);
    let width = |row: usize| {
        shown[row * SIDE..(row + 1) * SIDE]
            .iter()
            .filter(|d| **d)
            .count()
    };
    let (top, bottom) = (rows().min().expect("ink"), rows().max().expect("ink"));
    assert!(width(bottom) > 2 * width(top), "{} over {}", width(top), width(bottom));

    let ring = page("Helvetica", "O");
    let changes = |row: usize| {
        (1..SIDE)
            .filter(|x| ring[row * SIDE + x] != ring[row * SIDE + x - 1])
            .count()
    };
    assert_eq!(changes(SIDE / 2), 4, "a row through the middle crosses the ring twice");
}

#[test]
fn test_a_bold_font_is_drawn_bold() {
    let (regular, bold) = (ink(&page("Helvetica", "L")), ink(&page("Helvetica-Bold", "L")));
    assert!(bold as f64 > 1.2 * regular as f64, "bold {bold}, regular {regular}");
}
