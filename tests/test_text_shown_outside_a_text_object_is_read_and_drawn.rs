//! Text-showing operators outside a `BT … ET` text object are malformed
//! (ISO 32000-1 §9.4.1), but their strings are on the page. They are read
//! whatever else the page names and however long its content is, and they
//! leave ink on the rendered page and on the separation plates.

use pdf_oxide::PdfDocument;

/// A one-page document with `content` as its stream and Helvetica as `/F1`.
fn document(content: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    let size = objects.len() + 1;
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn open(content: &str) -> PdfDocument {
    PdfDocument::from_bytes(document(content)).expect("the document opens")
}

fn text_of(content: &str) -> String {
    open(content).extract_text(0).expect("the page reads")
}

/// Path operators that paint nothing, longer than the content length above
/// which the text reader looks only at the regions it finds beforehand.
fn long_graphics() -> String {
    "0 0 m 10 10 l n\n".repeat(20_000)
}

#[test]
fn test_text_shown_with_no_text_object_on_the_page_is_read() {
    let text = text_of("/F1 24 Tf 1 0 0 1 40 150 Tm (Lantern guild) Tj");
    assert!(text.contains("Lantern guild"), "{text:?}");
}

#[test]
fn test_text_shown_around_text_objects_in_long_content_is_read() {
    let text = text_of(&format!(
        "/F1 12 Tf 1 0 0 1 40 250 Tm (Before) Tj\n{}\
         BT /F1 12 Tf 40 150 Td (Inside) Tj ET\n1 0 0 1 40 50 Tm (After) Tj",
        long_graphics()
    ));
    for word in ["Before", "Inside", "After"] {
        assert_eq!(text.matches(word).count(), 1, "{word} is read once: {text:?}");
    }
}

/// A comment is not content (§7.2.3), so an operator in one shows nothing,
/// although its bytes make the reader parse the whole stream.
#[test]
fn test_text_operators_in_a_comment_are_not_read() {
    for graphics in [String::new(), long_graphics()] {
        let text = text_of(&format!(
            "{graphics}/F1 12 Tf\n% (Ghost) Tj\nBT 40 150 Td (Inside) Tj ET\n% (Ghost) Tj\n"
        ));
        assert_eq!(text.trim(), "Inside");
    }
}

#[cfg(feature = "rendering")]
#[test]
fn test_every_showing_operator_outside_a_text_object_leaves_ink() {
    use pdf_oxide::rendering::{render_page, render_separations, RenderOptions};

    for show in [
        "(HHHH) Tj",
        "[(HH) -50 (HH)] TJ",
        "(HHHH) '",
        "0 0 (HHHH) \"",
    ] {
        let doc = open(&format!("0 0 0 1 k /F1 48 Tf 1 0 0 1 40 150 Tm {show}"));

        let options = RenderOptions::with_dpi(72).as_raw();
        let page = render_page(&doc, 0, &options).expect("the page renders");
        let dark = page.data.chunks_exact(4).filter(|p| p[0] < 128).count();
        assert!(dark > 200, "{show} drew {dark} dark pixels");

        let plates = render_separations(&doc, 0, 72).expect("the plates render");
        let black = plates
            .iter()
            .find(|p| p.ink_name == "Black")
            .expect("a black plate");
        let inked = black.data.iter().filter(|&&tint| tint > 128).count();
        assert!(inked > 200, "{show} inked {inked} pixels of the black plate");
    }
}
