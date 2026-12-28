use serde_json::Value;
use std::{path::Path, process::Command};

fn invoke(dir: &Path, args: &[&str], success: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_navaja"))
        .current_dir(dir)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(output.status.success(), success, "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn commands() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for file in ["foto10.png", "foto2.png"] {
        image::RgbaImage::new(8, 4).save(dir.join(file)).unwrap();
    }
    let families = invoke(dir, &["formatos", "image"], true);
    assert_eq!(families[0]["targets"].as_array().unwrap().len(), 9);
    assert_eq!(invoke(dir, &["formatos", "otra"], false)["ok"], false);
    let list = invoke(dir, &["ls", "."], true);
    assert_eq!(list[0][0], "foto2.png");
    assert_eq!(list[0].as_array().unwrap().len(), 4);
    let found = invoke(dir, &["buscar", ".", "FOTO?.PNG", "--limite", "1"], true);
    assert_eq!(found.as_array().unwrap().len(), 1);
    let hash = invoke(dir, &["hash", "foto2.png"], true);
    assert_eq!(hash["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(
        invoke(dir, &["paginas", "-2,4", "4"], true),
        serde_json::json!([0, 1, 3])
    );
    assert_eq!(invoke(dir, &["paginas", "5", "4"], false)["ok"], false);
    let jobs = invoke(
        dir,
        &[
            "convertir",
            "*.png",
            "-a",
            "jpg",
            "-o",
            "out",
            "--max-lado",
            "4",
            "--fondo",
            "#ffaa00",
            "--calidad",
            "90",
            "--reemplazar",
        ],
        true,
    );
    assert_eq!(jobs["jobs"].as_array().unwrap().len(), 2);
    let meta = invoke(dir, &["info", "out", "out/foto2.jpg"], true);
    assert_eq!(meta.as_array().unwrap().len(), 2);
    assert_eq!(meta[0]["meta"]["width"], 4);
    assert_eq!(meta[0]["meta"]["height"], 2);
    assert_eq!(meta[0]["kind"], "image");
}

#[test]
fn mixed_batch() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    image::RgbImage::new(8, 8).save(dir.join("ok.png")).unwrap();
    std::fs::write(dir.join("mal.png"), b"mal").unwrap();
    let result = invoke(
        dir,
        &["convertir", "ok.png", "mal.png", "-a", "webp"],
        false,
    );
    assert_eq!(result["ok"], false);
    assert_eq!(result["jobs"][0]["status"], "done");
    assert_eq!(result["jobs"][1]["status"], "error");
    assert!(dir.join("ok.webp").exists());
    assert!(!dir.join("mal.webp").exists());
}

#[test]
fn encoger_help_works() {
    let output = Command::new(env!("CARGO_BIN_EXE_navaja"))
        .args(["encoger", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--preset"));
    assert!(stdout.contains("--mb"));
    assert!(stdout.contains("--formato"));
    assert!(stdout.contains("--sin-gpu"));
    assert!(stdout.contains("--mantener-fps"));
    assert!(stdout.contains("--copiar"));
}

#[test]
fn pdf_subcommands() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let a = dir.join("uno.pdf");
    let b = dir.join("dos.pdf");
    navaja_pdf::create_synthetic_pdf(&a, 3, Some("Doc Uno"), Some("Autor")).unwrap();
    navaja_pdf::create_synthetic_pdf(&b, 2, Some("Doc Dos"), None).unwrap();

    let info = invoke(dir, &["pdf", "info", "uno.pdf"], true);
    assert_eq!(info[0]["pages"], 3);
    assert_eq!(info[0]["title"], "Doc Uno");

    let merged = invoke(dir, &["pdf", "unir", "uno.pdf", "dos.pdf", "-o", "todo.pdf"], true);
    assert_eq!(merged["ok"], true);
    assert_eq!(merged["result"]["pages"], 5);

    let extracted = invoke(
        dir,
        &["pdf", "extraer", "todo.pdf", "--paginas", "1-2, 5", "-o", "sel.pdf"],
        true,
    );
    assert_eq!(extracted["ok"], true);
    assert_eq!(extracted["result"]["pages"], 3);

    let rotated = invoke(
        dir,
        &["pdf", "rotar", "sel.pdf", "--grados", "90", "--paginas", "1,3", "-o", "rot.pdf"],
        true,
    );
    assert_eq!(rotated["ok"], true);
    assert_eq!(rotated["result"]["pages"], 3);
}

#[test]
fn datos_doc_and_zip_subcommands() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();

    let csv_path = dir.join("tabla.csv");
    std::fs::write(&csv_path, "Nombre,Ciudad\n\"Pérez, Ana\",Málaga\n").unwrap();
    let d1 = invoke(dir, &["datos", "tabla.csv", "-a", "json", "-o", "tabla.json"], true);
    assert_eq!(d1["ok"], true);
    let d2 = invoke(dir, &["datos", "tabla.json", "-a", "md", "-o", "tabla.md"], true);
    assert_eq!(d2["ok"], true);
    assert!(std::fs::read_to_string(dir.join("tabla.md")).unwrap().contains("Málaga"));

    let md_path = dir.join("nota.md");
    std::fs::write(&md_path, "# Hola\n\nTexto **claro** con ñ.\n").unwrap();
    let doc1 = invoke(dir, &["doc", "nota.md", "-a", "html", "-o", "nota.html"], true);
    assert_eq!(doc1["ok"], true);
    let doc2 = invoke(dir, &["doc", "nota.html", "-a", "txt", "-o", "nota.txt"], true);
    assert_eq!(doc2["ok"], true);
    assert!(std::fs::read_to_string(dir.join("nota.txt")).unwrap().contains("Texto claro con ñ."));

    let zc = invoke(
        dir,
        &["zip", "crear", "tabla.csv", "nota.md", "-o", "lote.zip"],
        true,
    );
    assert_eq!(zc["ok"], true);
    assert_eq!(zc["result"]["files"], 2);

    let ze = invoke(dir, &["zip", "extraer", "lote.zip", "-o", "out_zip"], true);
    assert_eq!(ze["ok"], true);
    assert_eq!(ze["result"]["files"], 2);
    assert!(dir.join("out_zip").join("nota.md").exists());
}
