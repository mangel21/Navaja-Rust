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

fn inject_exif_orientation(jpeg: &[u8], orientation: u16) -> Vec<u8> {
    assert_eq!(&jpeg[0..2], &[0xFF, 0xD8]);
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"Exif\0\0");
    tiff.extend_from_slice(b"MM"); // big-endian
    tiff.extend_from_slice(&42u16.to_be_bytes());
    tiff.extend_from_slice(&8u32.to_be_bytes()); // IFD0 offset
    tiff.extend_from_slice(&1u16.to_be_bytes()); // 1 entry
    tiff.extend_from_slice(&0x0112u16.to_be_bytes()); // Orientation tag
    tiff.extend_from_slice(&3u16.to_be_bytes()); // SHORT
    tiff.extend_from_slice(&1u32.to_be_bytes()); // count = 1
    tiff.extend_from_slice(&orientation.to_be_bytes());
    tiff.extend_from_slice(&0u16.to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes()); // next IFD = 0

    let seg_len = (tiff.len() + 2) as u16;
    let mut out = Vec::with_capacity(jpeg.len() + tiff.len() + 4);
    out.extend_from_slice(&jpeg[0..2]);
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(&tiff);
    out.extend_from_slice(&jpeg[2..]);
    out
}

#[test]
fn exif_orientation_respected_on_probe_and_convert() {
    let dir = tempfile::tempdir().unwrap();
    // Imagen 24x12 con franja roja arriba y azul abajo -> al girar 90° horario (EXIF=6) queda 12x24
    let mut img = image::RgbImage::new(24, 12);
    for y in 0..12 {
        for x in 0..24 {
            let px = if y < 6 {
                image::Rgb([220, 20, 20])
            } else {
                image::Rgb([20, 40, 220])
            };
            img.put_pixel(x, y, px);
        }
    }
    let raw_jpg = dir.path().join("raw.jpg");
    img.save(&raw_jpg).unwrap();
    let oriented_bytes = inject_exif_orientation(&fs::read(&raw_jpg).unwrap(), 6);
    let oriented_jpg = dir.path().join("rotada.jpg");
    fs::write(&oriented_jpg, oriented_bytes).unwrap();

    let meta = probe(&oriented_jpg).unwrap();
    assert_eq!(meta.orientation, 6);
    assert_eq!((meta.width, meta.height), (12, 24));

    let out_png = convert_batch(
        std::slice::from_ref(&oriented_jpg),
        "png",
        &Options::default(),
    )
    .unwrap()
    .pop()
    .unwrap()
    .unwrap();
    let out_meta = probe(&out_png).unwrap();
    assert_eq!((out_meta.width, out_meta.height), (12, 24));
    // Al rotar 90° CW, la franja superior roja pasa al lado derecho (x >= 6).
    let decoded = image::open(&out_png).unwrap().into_rgb8();
    let right_px = decoded.get_pixel(9, 12);
    let left_px = decoded.get_pixel(2, 12);
    assert!(right_px[0] > 170 && right_px[2] < 80, "right={right_px:?}");
    assert!(left_px[2] > 170 && left_px[0] < 80, "left={left_px:?}");

    let transform = Transform {
        crop: Some(CropRect {
            x: 6,
            y: 12,
            width: 6,
            height: 12,
        }),
        rotate: 90,
        ..Default::default()
    };
    let opts = Options {
        max_side: 6,
        ..Default::default()
    };
    let output = transform_image(&oriented_jpg, "png", &opts, &transform).unwrap();
    let cropped = image::open(output).unwrap().into_rgb8();
    assert_eq!(cropped.dimensions(), (6, 3));
    assert!(cropped.get_pixel(3, 1)[0] > 170);
}

#[test]
fn transforms_match_clockwise_pixel_order_and_legacy_batch() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("orden.png");
    let pixels = RgbaImage::from_fn(3, 2, |x, y| Rgba([(1 + x + y * 3) as u8, 0, 0, 255]));
    pixels.save(&src).unwrap();
    let opts = Options {
        quality: 85,
        max_side: 0,
        background: [255; 3],
        output_dir: None,
        overwrite: true,
    };
    let inputs = std::slice::from_ref(&src);
    for (rotate, flip_h, flip_v, expected) in [
        (0, false, false, [1, 2, 3, 4, 5, 6]),
        (90, false, false, [4, 1, 5, 2, 6, 3]),
        (180, false, false, [6, 5, 4, 3, 2, 1]),
        (270, false, false, [3, 6, 2, 5, 1, 4]),
        (0, true, false, [3, 2, 1, 6, 5, 4]),
        (0, false, true, [4, 5, 6, 1, 2, 3]),
    ] {
        let transform = Transform {
            rotate,
            flip_h,
            flip_v,
            crop: None,
        };
        let out = transform_image(&src, "png", &opts, &transform).unwrap();
        let actual = image::open(&out).unwrap().into_rgba8();
        assert_eq!(
            actual.dimensions(),
            if rotate % 180 == 0 { (3, 2) } else { (2, 3) }
        );
        assert_eq!(actual.pixels().map(|p| p[0]).collect::<Vec<_>>(), expected);
        if transform == Transform::default() {
            let old = convert_batch(inputs, "png", &opts)
                .unwrap()
                .pop()
                .unwrap()
                .unwrap();
            assert_eq!(fs::read(old).unwrap(), fs::read(out).unwrap());
        }
    }
    let transform = Transform {
        crop: Some(CropRect {
            x: 1,
            y: 0,
            width: 2,
            height: 2,
        }),
        flip_h: true,
        rotate: 90,
        ..Default::default()
    };
    let out = transform_image(&src, "png", &opts, &transform).unwrap();
    let actual = image::open(out).unwrap().into_rgba8();
    assert_eq!(
        actual.pixels().map(|p| p[0]).collect::<Vec<_>>(),
        [6, 3, 5, 2]
    );
    assert_eq!(image::open(&src).unwrap().into_rgba8(), pixels);
}

#[test]
fn invalid_transforms_leave_no_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("foto.png");
    RgbaImage::new(4, 3).save(&src).unwrap();
    let opts = Options::default();
    for rotate in [1, 45, 360] {
        let transform = Transform {
            rotate,
            ..Default::default()
        };
        assert!(transform_image(&src, "jpg", &opts, &transform).is_err());
    }
    for (x, y, width, height) in [
        (0, 0, 0, 1),
        (0, 0, 2, 0),
        (3, 0, 2, 1),
        (0, 3, 1, 1),
        (1, 1, u32::MAX, 1),
    ] {
        let transform = Transform {
            crop: Some(CropRect {
                x,
                y,
                width,
                height,
            }),
            ..Default::default()
        };
        let err = transform_image(&src, "jpg", &opts, &transform).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(windows)]
#[test]
fn wic_decodes_red_samples_or_identifies_missing_extension() {
    let dir = tempfile::tempdir().unwrap();
    for (ext, data, codec) in [
        (
            "heic",
            include_bytes!("fixtures/red.heic").as_slice(),
            "HEIF",
        ),
        (
            "HEIF",
            include_bytes!("fixtures/red.heic").as_slice(),
            "HEIF",
        ),
        (
            "avif",
            include_bytes!("fixtures/red.avif").as_slice(),
            "AV1",
        ),
    ] {
        let src = dir.path().join(format!("Cámara.{ext}"));
        fs::write(&src, data).unwrap();
        let meta = probe(&src);
        let png = decode_to_png_bytes(&src, 8);
        let output = convert_batch(std::slice::from_ref(&src), "png", &Options::default())
            .unwrap()
            .pop()
            .unwrap();
        match png {
            Ok(bytes) => {
                let meta = meta.unwrap();
                assert_eq!((meta.width, meta.height), (32, 16));
                let image = image::load_from_memory(&bytes).unwrap().into_rgb8();
                assert_eq!(image.dimensions(), (8, 4));
                let p = image.get_pixel(3, 2);
                assert!(p[0] > 170 && p[2] < 80);
                assert_eq!(image::image_dimensions(output.unwrap()).unwrap(), (32, 16));
            }
            Err(e) => {
                eprintln!("{ext}: {e}");
                assert!(e.to_string().contains(codec));
                assert!(output.unwrap_err().to_string().contains(codec));
                if let Err(e) = meta {
                    assert!(e.to_string().contains(codec));
                }
            }
        }
    }
}
