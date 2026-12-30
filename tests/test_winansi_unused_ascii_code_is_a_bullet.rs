//! Code 0x7F (octal 177) of WinAnsiEncoding is unused, and ISO 32000-1:2008
//! Annex D.2, note 3 maps "all unused codes greater than 40" (octal) to the
//! bullet. Producers write list markers with it, so it is read, measured and
//! drawn as one; an encoding without that note leaves the code undefined.

use pdf_oxide::PdfDocument;

/// A 300 x 100 page showing `content` in the font dictionary entries `font`.
fn page(font: &str, content: &str) -> PdfDocument {
    let content = format!("BT /F1 24 Tf 20 50 Td {content} Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 100] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        format!("<< /Type /Font /Subtype /Type1 {font} >>"),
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
    PdfDocument::from_bytes(pdf).expect("a well-formed page")
}

const WIN_ANSI: &str = "/BaseFont /Helvetica /Encoding /WinAnsiEncoding";

fn text(font: &str, content: &str) -> String {
    let doc = page(font, content);
    doc.extract_text(0).expect("text").trim_end().to_string()
}

#[test]
fn test_every_extractor_reads_the_unused_code_as_a_bullet() {
    let doc = page(WIN_ANSI, "(\\177 First item)");
    let expected = "\u{2022} First item";
    assert_eq!(doc.extract_text(0).expect("text").trim_end(), expected);
    let chars: String = doc
        .extract_chars(0)
        .expect("chars")
        .iter()
        .map(|c| c.char)
        .collect();
    assert_eq!(chars, expected);
}

/// `/Differences` over WinAnsiEncoding keeps it for the codes left out
/// (Table 114).
#[test]
fn test_a_win_ansi_base_encoding_keeps_the_bullet() {
    let font = "/BaseFont /Helvetica \
                /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /B] >>";
    assert_eq!(text(font, "(\\177 A)"), "\u{2022} B");
}

/// The bullet advances by its own width, 350 units in Helvetica's AFM file,
/// when the dictionary gives no `/Widths` (§9.6.2.2): 24 pt x 0.350 = 8.4 pt.
#[test]
fn test_the_bullet_advances_by_its_standard_width() {
    let doc = page(WIN_ANSI, "(\\177I)");
    let chars = doc.extract_chars(0).expect("chars");
    let after = chars.iter().find(|c| c.char == 'I').expect("the I");
    assert!((after.origin_x - 28.4).abs() < 0.01, "origin {}", after.origin_x);
}

/// Note 3 is WinAnsiEncoding's alone, a glyph `/Differences` puts on the code
/// replaces it (§9.6.6.1), and a font of symbols has its own codes.
#[test]
fn test_the_code_is_no_bullet_elsewhere() {
    for font in [
        "/BaseFont /Helvetica /Encoding /MacRomanEncoding",
        "/BaseFont /Helvetica /Encoding /StandardEncoding",
        "/BaseFont /Helvetica \
         /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [127 /teapot] >>",
        "/BaseFont /Symbol /Encoding /WinAnsiEncoding",
    ] {
        let read = text(font, "(A\\177B)");
        assert!(!read.contains('\u{2022}'), "{font}: {read:?}");
    }
}

/// The page shows the same bullet for the unused code as for the code Annex
/// D.2 assigns to it (octal 225).
#[cfg(feature = "rendering")]
#[test]
fn test_the_page_shows_the_bullet() {
    use pdf_oxide::rendering::{render_page, RenderOptions};
    let render = |content: &str| {
        let doc = page(WIN_ANSI, content);
        let options = RenderOptions::with_dpi(72).as_raw();
        render_page(&doc, 0, &options)
            .expect("the page renders")
            .data
    };
    let ink = |data: &[u8]| data.chunks(4).filter(|p| p[0] < 128).count();
    let unused = render("(\\177 First item)");
    assert!(ink(&unused) > ink(&render("(  First item)")), "no ink for the bullet");
    assert!(unused == render("(\\225 First item)"), "not the bullet of code 225");
}
