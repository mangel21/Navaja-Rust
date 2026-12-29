use image::{Rgba, RgbaImage};
use lopdf::{Dictionary, Document, Object, Stream, dictionary};
use navaja_pdf::{
    PdfSignatureRect, create_synthetic_pdf, pdf_add_signature_rgba, pdf_extract,
    pdf_extract_text_pages, pdf_info, pdf_merge, pdf_render_page_png, pdf_rotate,
};
use std::path::Path;

#[test]
fn pdf_integration_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let p1 = dir.path().join("cap1.pdf");
    let p2 = dir.path().join("cap2.pdf");
    let p3 = dir.path().join("cap3.pdf");

    create_synthetic_pdf(&p1, 4, Some("Capítulo 1"), Some("Autor A")).unwrap();
    create_synthetic_pdf(&p2, 3, Some("Capítulo 2"), None).unwrap();
    create_synthetic_pdf(&p3, 2, None, None).unwrap();

    // Unir los 3 PDFs (4 + 3 + 2 = 9 páginas)
    let merged = dir.path().join("libro.pdf");
    let mres = pdf_merge(&[p1.clone(), p2.clone(), p3.clone()], &merged).unwrap();
    assert_eq!(mres.pages, 9);
    assert_eq!(pdf_info(&merged).unwrap().pages, 9);

    // Extraer impares de 9 páginas -> 5 páginas (1, 3, 5, 7, 9)
    let odd = dir.path().join("impares.pdf");
    let ores = pdf_extract(&merged, "impares", &odd).unwrap();
    assert_eq!(ores.pages, 5);
    assert_eq!(pdf_info(&odd).unwrap().pages, 5);

    // Extraer en orden inverso/reordenado ("9, 1-2, 5") -> 4 páginas
    let reordered = dir.path().join("reordenado.pdf");
    let rres = pdf_extract(&merged, "9, 1-2, 5", &reordered).unwrap();
    assert_eq!(rres.pages, 4);

    // Rotar 270 grados todas las páginas
    let rotated = dir.path().join("rot270.pdf");
    let rot_res = pdf_rotate(&reordered, "todas", 270, &rotated).unwrap();
    assert_eq!(rot_res.pages, 4);
    assert!(rot_res.bytes > 0);

    // Errores esperados
    assert!(pdf_merge(&[], &dir.path().join("empty.pdf")).is_err());
    assert!(pdf_extract(&merged, "99", &dir.path().join("oob.pdf")).is_err());
    assert!(pdf_rotate(&merged, "1", 0, &dir.path().join("zero.pdf")).is_err());
}

#[test]
fn extract_text_pages_by_range_and_limit() {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("texto.pdf");
    create_synthetic_pdf(&pdf, 5, None, None).unwrap();

    let all = pdf_extract_text_pages(&pdf, "", None).unwrap();
    assert_eq!((all.total_pages, all.extracted_pages), (5, 5));
    assert!(!all.truncated);

    let some = pdf_extract_text_pages(&pdf, "4, 1-2", None).unwrap();
    let got: Vec<(u32, &str)> = some.pages.iter().map(|p| (p.page, p.text.as_str())).collect();
    assert_eq!(
        got,
        [(4, "Navaja Pagina 4"), (1, "Navaja Pagina 1"), (2, "Navaja Pagina 2")]
    );

    // Cada página tiene 15 caracteres: 20 = la primera entera y 5 de la segunda.
    let cut = pdf_extract_text_pages(&pdf, "1-3", Some(20)).unwrap();
    assert!(cut.truncated);
    assert_eq!((cut.total_pages, cut.extracted_pages), (5, 2));
    assert_eq!(cut.pages[1].text, "Navaj");

    let exact = pdf_extract_text_pages(&pdf, "1-2", Some(30)).unwrap();
    assert!(!exact.truncated);
    assert_eq!(exact.extracted_pages, 2);

    let none = pdf_extract_text_pages(&pdf, "1", Some(0)).unwrap();
    assert!(none.truncated && none.pages.is_empty());

    assert!(pdf_extract_text_pages(&pdf, "6", None).is_err());
}

#[test]
fn extract_text_pages_cuts_on_utf8_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("acentos.pdf");
    let font = dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    };
    build_pdf(
        &pdf,
        dictionary! {
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        },
        Dictionary::new(),
        &["BT /F1 18 Tf 20 50 Td <F1E1E9F1> Tj ET"],
    );
    let full = pdf_extract_text_pages(&pdf, "", None).unwrap();
    assert_eq!(full.pages[0].text, "ñáéñ");
    let cut = pdf_extract_text_pages(&pdf, "", Some(2)).unwrap();
    assert!(cut.truncated);
    assert_eq!(cut.pages[0].text, "ñá");
}

/// PDF de una página cuyos atributos se reparten entre el nodo `/Pages` y la propia `/Page`.
fn build_pdf(path: &Path, pages_attrs: Dictionary, page_attrs: Dictionary, contents: &[&str]) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let streams: Vec<Object> = contents
        .iter()
        .map(|c| {
            doc.add_object(Stream::new(Dictionary::new(), c.as_bytes().to_vec()))
                .into()
        })
        .collect();
    let mut page = dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => streams,
    };
    page.extend(&page_attrs);
    let page_id = doc.add_object(page);
    let mut pages = dictionary! {
        "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        "MediaBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
    };
    pages.extend(&pages_attrs);
    doc.objects.insert(pages_id, pages.into());
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    doc.save(path).unwrap();
}

fn render(path: &Path, page: u32) -> RgbaImage {
    image::load_from_memory(&pdf_render_page_png(path, page, 2.0).unwrap())
        .unwrap()
        .to_rgba8()
}

/// Cuadrantes rojo, verde y azul; el inferior derecho es transparente.
fn quadrants() -> RgbaImage {
    RgbaImage::from_fn(40, 40, |x, y| match (x < 20, y < 20) {
        (true, true) => Rgba([255, 0, 0, 255]),
        (false, true) => Rgba([0, 255, 0, 255]),
        (true, false) => Rgba([0, 0, 255, 255]),
        (false, false) => Rgba([0, 0, 0, 0]),
    })
}

const RECT: PdfSignatureRect = PdfSignatureRect {
    x: 0.5,
    y: 0.6,
    width: 0.4,
    height: 0.3,
};

/// Comprueba en el render que `quadrants()` se ve derecha dentro de `RECT`.
fn assert_quadrants_in_rect(img: &RgbaImage, context: &str) {
    let at = |fx: f32, fy: f32| {
        let x = (RECT.x + RECT.width * fx) * img.width() as f32;
        let y = (RECT.y + RECT.height * fy) * img.height() as f32;
        img.get_pixel(x as u32, y as u32).0
    };
    assert_eq!(at(0.25, 0.25), [255, 0, 0, 255], "sup. izq.: {context}");
    assert_eq!(at(0.75, 0.25), [0, 255, 0, 255], "sup. der.: {context}");
    assert_eq!(at(0.25, 0.75), [0, 0, 255, 255], "inf. izq.: {context}");
    assert_eq!(at(0.75, 0.75), [255; 4], "inf. der. transparente: {context}");
    assert_eq!(at(-0.1, 0.5), [255; 4], "fuera, izquierda: {context}");
    assert_eq!(at(0.5, -0.1), [255; 4], "fuera, arriba: {context}");
}

fn sign(src: &Path, img: &RgbaImage, rect: PdfSignatureRect, out: &Path) -> std::io::Result<()> {
    pdf_add_signature_rgba(src, 1, img.as_raw(), img.width(), img.height(), rect, out).map(|_| ())
}

#[test]
fn signature_changes_only_its_zone() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("contrato.pdf");
    let out = dir.path().join("firmado.pdf");
    create_synthetic_pdf(&src, 2, Some("Contrato"), None).unwrap();

    // Trazo oscuro semitransparente en la franja central, resto transparente.
    let ink = RgbaImage::from_fn(120, 40, |_, y| {
        Rgba([10, 10, 60, if (15..25).contains(&y) { 128 } else { 0 }])
    });
    let res = pdf_add_signature_rgba(&src, 1, ink.as_raw(), 120, 40, RECT, &out).unwrap();
    assert_eq!(res.pages, 2);
    assert_eq!(res.bytes, std::fs::metadata(&out).unwrap().len());

    let (before, after) = (render(&src, 1), render(&out, 1));
    assert_eq!(before.dimensions(), after.dimensions());
    let (w, h) = (after.width() as f32, after.height() as f32);
    let mut changed = 0;
    for (x, y, px) in after.enumerate_pixels() {
        if px == before.get_pixel(x, y) {
            continue;
        }
        changed += 1;
        let (fx, fy) = (x as f32 / w, y as f32 / h);
        assert!(
            (RECT.x - 0.01..=RECT.x + RECT.width + 0.01).contains(&fx)
                && (RECT.y - 0.01..=RECT.y + RECT.height + 0.01).contains(&fy),
            "píxel cambiado fuera de la firma: {x},{y}"
        );
    }
    assert!(changed > 1000, "la firma apenas se ve: {changed} píxeles");

    let ink_px = after.get_pixel((w * 0.7) as u32, (h * 0.75) as u32).0;
    assert!(
        (100..180).contains(&ink_px[0]),
        "la tinta al 50 % debe mezclarse con el papel: {ink_px:?}"
    );
    assert_eq!(render(&src, 2), render(&out, 2), "la página 2 no se toca");
}

#[test]
fn signature_is_upright_with_rotation_and_offset_boxes() {
    let dir = tempfile::tempdir().unwrap();
    let boxes: [(&str, Dictionary); 3] = [
        ("MediaBox heredado", Dictionary::new()),
        (
            "MediaBox desplazado",
            dictionary! { "MediaBox" => vec![(-50).into(), 30.into(), 150.into(), 130.into()] },
        ),
        (
            "CropBox",
            dictionary! { "CropBox" => vec![40.into(), 20.into(), 160.into(), 90.into()] },
        ),
    ];
    for (label, attrs) in boxes {
        for rotate in [0, 90, 180, 270] {
            let src = dir.path().join("src.pdf");
            let out = dir.path().join(format!("{label}-{rotate}.pdf"));
            build_pdf(&src, dictionary! { "Rotate" => rotate }, attrs.clone(), &[]);
            sign(&src, &quadrants(), RECT, &out).unwrap();
            assert_quadrants_in_rect(&render(&out, 1), &format!("{label}, /Rotate {rotate}"));
        }
    }
}

#[test]
fn signature_ignores_leftover_graphics_state() {
    let dir = tempfile::tempdir().unwrap();
    for contents in [
        &["0.24 0 0 -0.24 0 100 cm"][..],
        &["q 0.5 0 0 0.5 9 9 cm", "q 2 0 0 2 0 0 cm"],
        &["Q Q 0.5 0 0 0.5 0 0 cm"],
        &["q 0 0 1 1 re W n"],
    ] {
        let src = dir.path().join("src.pdf");
        let out = dir.path().join("out.pdf");
        build_pdf(&src, Dictionary::new(), Dictionary::new(), contents);
        sign(&src, &quadrants(), RECT, &out).unwrap();
        assert_quadrants_in_rect(&render(&out, 1), &format!("{contents:?}"));
    }
}

#[test]
fn signing_twice_keeps_both_signatures_and_inherited_text() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src.pdf");
    let once = dir.path().join("uno.pdf");
    let twice = dir.path().join("dos.pdf");
    let font = dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" };
    build_pdf(
        &src,
        dictionary! {
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        },
        Dictionary::new(),
        &["BT /F1 12 Tf 10 80 Td (Texto heredado) Tj ET"],
    );
    sign(&src, &quadrants(), RECT, &once).unwrap();
    let solid = RgbaImage::from_pixel(8, 8, Rgba([200, 0, 200, 255]));
    let corner = PdfSignatureRect { x: 0.0, y: 0.8, width: 0.2, height: 0.2 };
    sign(&once, &solid, corner, &twice).unwrap();

    let img = render(&twice, 1);
    assert_quadrants_in_rect(&img, "primera firma tras la segunda");
    assert_eq!(img.get_pixel(20, img.height() - 10).0, [200, 0, 200, 255]);
    let text = pdf_extract_text_pages(&twice, "1", None).unwrap();
    assert!(text.pages[0].text.contains("Texto heredado"));
    let has_ink = |i: &RgbaImage| i.enumerate_pixels().any(|(_, y, p)| y < 60 && p[0] < 100);
    assert!(has_ink(&render(&src, 1)) && has_ink(&img), "el texto debe seguir viéndose");
}

#[test]
fn signature_rejects_bad_input() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src.pdf");
    let out = dir.path().join("out.pdf");
    create_synthetic_pdf(&src, 1, None, None).unwrap();
    let original = std::fs::read(&src).unwrap();
    let px = [0u8; 16];

    assert!(pdf_add_signature_rgba(&src, 1, &px, 2, 2, RECT, &src).is_err());
    let alias = dir.path().join(".").join("SRC.PDF");
    if alias.exists() {
        assert!(pdf_add_signature_rgba(&src, 1, &px, 2, 2, RECT, &alias).is_err());
    }
    assert!(pdf_add_signature_rgba(&src, 1, &px, 2, 3, RECT, &out).is_err());
    assert!(pdf_add_signature_rgba(&src, 1, &[], 0, 0, RECT, &out).is_err());
    assert!(pdf_add_signature_rgba(&src, 2, &px, 2, 2, RECT, &out).is_err());
    for bad in [
        PdfSignatureRect { x: 0.8, ..RECT },
        PdfSignatureRect { y: -0.1, ..RECT },
        PdfSignatureRect { width: 0.0, ..RECT },
        PdfSignatureRect { height: f32::NAN, ..RECT },
    ] {
        assert!(pdf_add_signature_rgba(&src, 1, &px, 2, 2, bad, &out).is_err());
    }
    assert!(!out.exists());
    assert_eq!(std::fs::read(&src).unwrap(), original);
}
