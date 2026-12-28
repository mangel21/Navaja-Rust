use image::{ImageFormat, Rgba, RgbaImage};
use navaja_image::*;
use std::fs;

#[test]
fn round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("foto.png");
    RgbaImage::from_pixel(32, 16, Rgba([255, 0, 0, 128]))
        .save(&src)
        .unwrap();
    assert!(probe(&src).unwrap().has_alpha);
    let opts = Options {
        max_side: 16,
        background: parse_background("#0000fF").unwrap(),
        ..Default::default()
    };
    for ext in TARGETS {
        let path = convert_batch(std::slice::from_ref(&src), ext, &opts)
            .unwrap()
            .pop()
            .unwrap()
            .unwrap();
        assert_ne!(src, path);
        let meta = probe(&path).unwrap();
        assert_eq!((meta.width, meta.height), (16, 8), "{ext}");
        let pixels = image::open(path).unwrap().into_rgba8();
        let p = pixels.get_pixel(4, 4);
        match *ext {
            "bmp" => assert_eq!(p.0, [128, 0, 127, 255]),
            "jpg" => assert!(p[0].abs_diff(128) < 6 && p[2].abs_diff(127) < 6 && p[3] == 255),
            "png" | "webp" | "qoi" => assert_eq!(p[3], 128),
            _ => {}
        }
    }
    for (png, format) in [(true, ImageFormat::Png), (false, ImageFormat::Jpeg)] {
        let thumb = thumbnail(&src, 8, png).unwrap();
        assert_eq!(image::guess_format(&thumb).unwrap(), format);
        assert_eq!(image::load_from_memory(&thumb).unwrap().width(), 8);
    }
}

#[test]
fn overwrite_protects_batch_and_rolls_back_errors() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.png");
    let b = dir.path().join("a.jpg");
    let bad = dir.path().join("bad.png");
    let existing = dir.path().join("bad.jpg");
    RgbaImage::new(4, 4).save(&a).unwrap();
    image::RgbImage::new(5, 5).save(&b).unwrap();
    let before = fs::read(&b).unwrap();
    fs::write(&bad, b"bad").unwrap();
    fs::write(&existing, b"previous").unwrap();
    let opts = Options {
        overwrite: true,
        ..Default::default()
    };
    let result = convert_batch(&[a, b.clone(), bad.clone()], "jpg", &opts).unwrap();
    assert_ne!(result[0].as_ref().unwrap(), result[1].as_ref().unwrap());
    assert!(result[2].is_err());
    assert_eq!(fs::read(&b).unwrap(), before);
    assert_eq!(fs::read(existing).unwrap(), b"previous");
    assert!(convert_batch(&[bad], "bmp", &opts).unwrap()[0].is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 6);
    assert!(parse_background("#abzz00").is_err());
}
