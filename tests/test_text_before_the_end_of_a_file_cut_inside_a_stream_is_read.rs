//! A file cut short inside a stream has no `endstream` for it. What is left
//! of the stream's data is still its data (ISO 32000-1 §7.3.8.1), so the
//! text drawn before the cut is read, also where the data is compressed.

use flate2::write::ZlibEncoder;
use flate2::Compression;
use pdf_oxide::PdfDocument;
use std::io::Write;

const PAGE: &str = "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                    /Contents 4 0 R /Resources << /Font << /F1 << /Type /Font \
                    /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>\nendobj\n";

/// A one-page document whose last object is its content stream: a stream of
/// `declared` bytes of which the file holds only `data`.
fn cut_in_contents(filter: &str, declared: usize, data: &[u8]) -> Vec<u8> {
    let mut pdf = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                    2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n"
        .to_vec();
    pdf.extend_from_slice(PAGE.as_bytes());
    pdf.extend_from_slice(
        format!("4 0 obj\n<< {filter} /Length {declared} >>\nstream\n").as_bytes(),
    );
    pdf.extend_from_slice(data);
    pdf
}

fn text_of(pdf: Vec<u8>) -> String {
    PdfDocument::from_bytes(pdf)
        .expect("the document opens")
        .extract_text(0)
        .expect("the page reads")
}

fn lines() -> String {
    (0..200)
        .map(|i| format!("BT /F1 10 Tf 20 {} Td (Lantern {i}) Tj ET\n", 280 - (i % 25) * 11))
        .collect()
}

#[test]
fn test_text_before_the_end_of_a_file_cut_inside_its_stream_is_read() {
    let content = lines();
    let cut = &content.as_bytes()[..content.len() / 2];
    let text = text_of(cut_in_contents("", content.len(), cut));
    assert!(text.contains("Lantern 0"), "{text:?}");
    assert!(!text.contains("Lantern 199"), "nothing past the cut is read: {text:?}");
}

#[test]
fn test_text_before_the_end_of_a_file_cut_inside_a_compressed_stream_is_read() {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(lines().as_bytes()).unwrap();
    let full = encoder.finish().unwrap();
    let cut = &full[..full.len() / 2];
    let text = text_of(cut_in_contents("/Filter /FlateDecode", full.len(), cut));
    assert!(text.contains("Lantern 0"), "{text:?}");
}

/// Objects cut short in half an object stream read as other objects, here a
/// page tree short of pages. So that stream is left unread wherever the file
/// ends in it, and the pages are found by their own objects.
#[test]
fn test_every_page_is_read_wherever_the_object_stream_of_the_page_tree_is_cut() {
    let content = "BT /F1 12 Tf 40 150 Td (Lantern) Tj ET";
    let mut head = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec();
    for (page, contents) in [(3, 4), (6, 7)] {
        head.extend_from_slice(
            format!(
                "{page} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                 /Contents {contents} 0 R /Resources << /Font << /F1 << /Type /Font \
                 /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>\nendobj\n\
                 {contents} 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
                content.len()
            )
            .as_bytes(),
        );
    }
    let tree = "2 0 << /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>";
    head.extend_from_slice(
        format!("5 0 obj\n<< /Type /ObjStm /N 1 /First 4 /Length {} >>\nstream\n", tree.len())
            .as_bytes(),
    );
    for cut in 0..tree.len() {
        let doc = PdfDocument::from_bytes([&head, &tree.as_bytes()[..cut]].concat())
            .expect("the document opens");
        assert_eq!(doc.page_count().expect("the pages count"), 2, "cut after {cut} bytes");
        for page in 0..2 {
            let text = doc.extract_text(page).expect("the page reads");
            assert!(text.contains("Lantern"), "page {page}, cut after {cut} bytes: {text:?}");
        }
    }
}
