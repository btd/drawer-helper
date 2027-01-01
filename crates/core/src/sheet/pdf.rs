//! A PDF in which each page is one grey image.

use std::io::Write as _;

use flate2::{Compression, write::ZlibEncoder};
use image::GrayImage;

/// A4 in points.
const PAGE: [f64; 2] = [595.276, 841.89];

pub fn write(pages: &[GrayImage]) -> Vec<u8> {
    let mut file = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut places = Vec::new();
    let mut object = |file: &mut Vec<u8>, head: &str, stream: Option<&[u8]>| {
        places.push(file.len());
        file.extend(format!("{} 0 obj\n{head}\n", places.len()).bytes());
        if let Some(stream) = stream {
            file.extend(b"stream\n");
            file.extend(stream);
            file.extend(b"\nendstream\n");
        }
        file.extend(b"endobj\n");
    };
    // After the catalogue and the list of pages, each page has three objects.
    let first = |page: usize| 3 + page * 3;
    let list: Vec<_> = (0..pages.len())
        .map(|p| format!("{} 0 R", first(p)))
        .collect();
    object(&mut file, "<< /Type /Catalog /Pages 2 0 R >>", None);
    let kids = list.join(" ");
    let count = pages.len();
    object(
        &mut file,
        &format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>"),
        None,
    );
    let [wide, high] = PAGE;
    for (number, page) in pages.iter().enumerate() {
        let (drawing, picture) = (first(number) + 1, first(number) + 2);
        let head = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {wide} {high}] /Contents {drawing} 0 R /Resources << /XObject << /Page {picture} 0 R >> >> >>"
        );
        object(&mut file, &head, None);
        let draw = format!("q {wide} 0 0 {high} 0 0 cm /Page Do Q");
        let head = format!("<< /Length {} >>", draw.len());
        object(&mut file, &head, Some(draw.as_bytes()));
        let packed = pack(page.as_raw());
        let (width, height) = page.dimensions();
        let head = format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>",
            packed.len()
        );
        object(&mut file, &head, Some(&packed));
    }
    let table = file.len();
    let size = places.len() + 1;
    let mut end = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for place in &places {
        end += &format!("{place:010} 00000 n \n");
    }
    end += &format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n");
    file.extend(end.bytes());
    file
}

fn pack(bytes: &[u8]) -> Vec<u8> {
    let mut packer = ZlibEncoder::new(Vec::new(), Compression::default());
    let packed = packer.write_all(bytes).and_then(|()| packer.finish());
    packed.expect("writing to memory")
}
