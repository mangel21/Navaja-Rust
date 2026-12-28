use navaja_pdf::{create_synthetic_pdf, pdf_extract, pdf_info, pdf_merge, pdf_rotate};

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
