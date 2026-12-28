use fast_image_resize::{FilterType as FirFilter, ResizeAlg, ResizeOptions, Resizer, images::Image as FirImage};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, RgbaImage};
use jpeg_encoder::{ColorType as JpegColorType, Encoder as SimdJpegEncoder};
use navaja_core::{BatchOutputs, Reservation};
use rayon::prelude::*;
use serde::Serialize;
use std::{
    fs,
    io::{self, Cursor, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_png::PngDecoder;

pub const TARGETS: &[&str] = &[
    "jpg", "png", "webp", "bmp", "gif", "tiff", "ico", "tga", "qoi",
];

#[derive(Debug, Serialize)]
pub struct Probe {
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub has_alpha: bool,
    pub orientation: u8,
    pub bytes: u64,
}

pub fn probe(path: &Path) -> io::Result<Probe> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let format = reader
        .format()
        .ok_or_else(|| io::Error::other("Formato de imagen desconocido."))?;
    let mut decoder = reader.into_decoder().map_err(io::Error::other)?;
    let (raw_w, raw_h) = decoder.dimensions();
    let orient = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let orient_num = orient.to_exif();
    let (width, height) = match orient_num {
        5..=8 => (raw_h, raw_w),
        _ => (raw_w, raw_h),
    };
    Ok(Probe {
        width,
        height,
        format: format!("{format:?}").to_lowercase(),
        has_alpha: decoder.color_type().has_alpha(),
        orientation: orient_num,
        bytes: fs::metadata(path)?.len(),
    })
}

#[derive(Clone, Debug)]
pub struct Options {
    pub quality: u8,
    pub max_side: u32,
    pub background: [u8; 3],
    pub overwrite: bool,
    pub output_dir: Option<PathBuf>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            quality: 85,
            max_side: 0,
            background: [255; 3],
            overwrite: false,
            output_dir: None,
        }
    }
}

pub fn parse_background(hex: &str) -> Result<[u8; 3], String> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Usa un color hexadecimal como #ffffff.".into());
    }
    let [_, r, g, b] = u32::from_str_radix(hex, 16).unwrap().to_be_bytes();
    Ok([r, g, b])
}

/// División exacta entre 255 sin instrucción DIV: permite autovectorización SIMD.
#[inline(always)]
fn blend_channel(src: u8, bg: u8, alpha: u16) -> u8 {
    let t = src as u32 * alpha as u32 + bg as u32 * (255 - alpha) as u32 + 128;
    ((t + (t >> 8)) >> 8) as u8
}

fn flatten_rgba_to_rgb(rgba: &[u8], bg: [u8; 3]) -> Vec<u8> {
    let pixel_count = rgba.len() / 4;
    let mut rgb = vec![0u8; pixel_count * 3];
    for (dest, src) in rgb.chunks_exact_mut(3).zip(rgba.chunks_exact(4)) {
        let a = src[3] as u16;
        if a == 255 {
            dest[0] = src[0];
            dest[1] = src[1];
            dest[2] = src[2];
        } else if a == 0 {
            dest[0] = bg[0];
            dest[1] = bg[1];
            dest[2] = bg[2];
        } else {
            dest[0] = blend_channel(src[0], bg[0], a);
            dest[1] = blend_channel(src[1], bg[1], a);
            dest[2] = blend_channel(src[2], bg[2], a);
        }
    }
    rgb
}

fn flatten_luma_alpha_to_rgb(la: &[u8], bg: [u8; 3]) -> Vec<u8> {
    let pixel_count = la.len() / 2;
    let mut rgb = vec![0u8; pixel_count * 3];
    for (dest, src) in rgb.chunks_exact_mut(3).zip(la.chunks_exact(2)) {
        let g = src[0];
        let a = src[1] as u16;
        dest[0] = blend_channel(g, bg[0], a);
        dest[1] = blend_channel(g, bg[1], a);
        dest[2] = blend_channel(g, bg[2], a);
    }
    rgb
}

fn flatten_dynamic(img: DynamicImage, bg: [u8; 3]) -> RgbImage {
    match img {
        DynamicImage::ImageRgb8(rgb) => rgb,
        other if !other.color().has_alpha() => other.into_rgb8(),
        other => {
            let rgba = other.into_rgba8();
            let (w, h) = rgba.dimensions();
            let rgb = flatten_rgba_to_rgb(rgba.as_raw(), bg);
            RgbImage::from_raw(w, h, rgb).expect("dimensiones RGB válidas")
        }
    }
}

#[inline]
fn fit_dimensions(w: u32, h: u32, max_side: u32) -> (u32, u32) {
    if max_side == 0 || w.max(h) <= max_side {
        return (w, h);
    }
    let ratio = max_side as f64 / w.max(h) as f64;
    let nw = ((w as f64 * ratio).round() as u32).max(1);
    let nh = ((h as f64 * ratio).round() as u32).max(1);
    (nw, nh)
}

fn resize_rgb_simd(buf: Vec<u8>, w: u32, h: u32, nw: u32, nh: u32) -> io::Result<Vec<u8>> {
    let src = FirImage::from_vec_u8(w, h, buf, fast_image_resize::PixelType::U8x3)
        .map_err(io::Error::other)?;
    let mut dst = FirImage::new(nw, nh, fast_image_resize::PixelType::U8x3);
    let mut resizer = Resizer::new();
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FirFilter::Lanczos3));
    resizer
        .resize(&src, &mut dst, &options)
        .map_err(io::Error::other)?;
    Ok(dst.into_vec())
}

fn resize_dynamic_simd(img: DynamicImage, nw: u32, nh: u32) -> io::Result<DynamicImage> {
    let (w, h) = (img.width(), img.height());
    let mut resizer = Resizer::new();
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FirFilter::Lanczos3));
    if img.color().has_alpha() {
        let rgba = img.into_rgba8();
        let src = FirImage::from_vec_u8(w, h, rgba.into_raw(), fast_image_resize::PixelType::U8x4)
            .map_err(io::Error::other)?;
        let mut dst = FirImage::new(nw, nh, fast_image_resize::PixelType::U8x4);
        resizer
            .resize(&src, &mut dst, &options)
            .map_err(io::Error::other)?;
        Ok(DynamicImage::ImageRgba8(
            RgbaImage::from_raw(nw, nh, dst.into_vec()).expect("dimensiones RGBA válidas"),
        ))
    } else {
        let rgb = img.into_rgb8();
        let out = resize_rgb_simd(rgb.into_raw(), w, h, nw, nh)?;
        Ok(DynamicImage::ImageRgb8(
            RgbImage::from_raw(nw, nh, out).expect("dimensiones RGB válidas"),
        ))
    }
}

fn has_png_exif(bytes: &[u8]) -> bool {
    bytes.windows(4).any(|w| w == b"eXIf")
}

/// Decodificación rápida de PNG 8-bit con `zune-png` (SIMD) sin copia intermedia.
enum FastPng {
    Rgb { data: Vec<u8>, w: u32, h: u32 },
    Rgba { data: Vec<u8>, w: u32, h: u32 },
    Luma { data: Vec<u8>, w: u32, h: u32 },
    LumaA { data: Vec<u8>, w: u32, h: u32 },
}

fn try_decode_png_fast(bytes: &[u8]) -> Option<FastPng> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || has_png_exif(bytes) {
        return None;
    }
    let mut decoder = PngDecoder::new(ZCursor::new(bytes));
    decoder.decode_headers().ok()?;
    let (w, h) = decoder.dimensions()?;
    let depth = decoder.depth()?;
    if depth != zune_core::bit_depth::BitDepth::Eight {
        return None;
    }
    let cs = decoder.colorspace()?;
    let data = decoder.decode_raw().ok()?;
    let (w, h) = (w as u32, h as u32);
    match cs {
        ColorSpace::RGB => Some(FastPng::Rgb { data, w, h }),
        ColorSpace::RGBA => Some(FastPng::Rgba { data, w, h }),
        ColorSpace::Luma => Some(FastPng::Luma { data, w, h }),
        ColorSpace::LumaA => Some(FastPng::LumaA { data, w, h }),
        _ => None,
    }
}

fn load_from_bytes(bytes: &[u8]) -> io::Result<DynamicImage> {
    if let Some(fast) = try_decode_png_fast(bytes) {
        return match fast {
            FastPng::Rgb { data, w, h } => RgbImage::from_raw(w, h, data)
                .map(DynamicImage::ImageRgb8)
                .ok_or_else(|| io::Error::other("Búfer RGB inválido.")),
            FastPng::Rgba { data, w, h } => RgbaImage::from_raw(w, h, data)
                .map(DynamicImage::ImageRgba8)
                .ok_or_else(|| io::Error::other("Búfer RGBA inválido.")),
            FastPng::Luma { data, w, h } => image::GrayImage::from_raw(w, h, data)
                .map(DynamicImage::ImageLuma8)
                .ok_or_else(|| io::Error::other("Búfer Luma inválido.")),
            FastPng::LumaA { data, w, h } => image::GrayAlphaImage::from_raw(w, h, data)
                .map(DynamicImage::ImageLumaA8)
                .ok_or_else(|| io::Error::other("Búfer LumaA inválido.")),
        };
    }
    decode_oriented(Cursor::new(bytes))
}

/// Decodifica también el eXIf de PNG para el visor, que necesita la misma
/// orientación que el navegador incluso cuando hay un decodificador rápido.
pub fn decode_oriented(reader: impl std::io::BufRead + std::io::Seek) -> io::Result<DynamicImage> {
    let mut decoder = ImageReader::new(reader)
        .with_guessed_format()?
        .into_decoder()
        .map_err(io::Error::other)?;
    let orientation = decoder.orientation().map_err(io::Error::other)?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(io::Error::other)?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn encode_jpeg_simd_vec(
    data: &[u8],
    w: u32,
    h: u32,
    color: JpegColorType,
    quality: u8,
) -> io::Result<Vec<u8>> {
    let w16 = u16::try_from(w).map_err(|_| io::Error::other("Ancho demasiado grande para JPEG."))?;
    let h16 = u16::try_from(h).map_err(|_| io::Error::other("Alto demasiado grande para JPEG."))?;
    let mut out = Vec::with_capacity(((w as usize * h as usize) / 4).max(32 * 1024));
    let encoder = SimdJpegEncoder::new(&mut out, quality);
    encoder
        .encode(data, w16, h16, color)
        .map_err(io::Error::other)?;
    Ok(out)
}

fn write_atomic(slot: &Reservation, data: &[u8]) -> io::Result<()> {
    let parent = slot.path().parent().unwrap_or(Path::new("."));
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.as_file_mut().write_all(data)?;
    tmp.persist(slot.path()).map_err(|e| e.error)?;
    Ok(())
}

pub fn thumbnail(path: &Path, side: u32, png: bool) -> io::Result<Vec<u8>> {
    if side == 0 {
        return Err(io::Error::other(
            "La miniatura necesita un lado mayor que cero.",
        ));
    }
    let bytes = fs::read(path)?;
    let mut img = load_from_bytes(&bytes)?;
    let (nw, nh) = fit_dimensions(img.width(), img.height(), side);
    if (nw, nh) != (img.width(), img.height()) {
        img = resize_dynamic_simd(img, nw, nh)?;
    }
    if png {
        let mut out = Cursor::new(Vec::with_capacity(64 * 1024));
        let img = match img {
            DynamicImage::ImageRgba8(_) | DynamicImage::ImageRgb8(_) => img,
            _ if img.color().has_alpha() => DynamicImage::ImageRgba8(img.into_rgba8()),
            _ => DynamicImage::ImageRgb8(img.into_rgb8()),
        };
        img.write_to(&mut out, ImageFormat::Png)
            .map_err(io::Error::other)?;
        Ok(out.into_inner())
    } else {
        let rgb = flatten_dynamic(img, [255; 3]);
        encode_jpeg_simd_vec(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            JpegColorType::Rgb,
            85,
        )
    }
}

fn convert_one(
    path: &Path,
    slot: Reservation,
    fmt: ImageFormat,
    opts: &Options,
) -> io::Result<PathBuf> {
    let bytes = fs::read(path)?;

    // Ruta ultrarrápida directa PNG (zune-png SIMD) -> JPEG (jpeg-encoder SIMD) sin DynamicImage.
    if fmt == ImageFormat::Jpeg
        && let Some(fast) = try_decode_png_fast(&bytes)
    {
        let encoded = match fast {
            FastPng::Rgb { data, w, h } => {
                let (nw, nh) = fit_dimensions(w, h, opts.max_side);
                if (nw, nh) != (w, h) {
                    let resized = resize_rgb_simd(data, w, h, nw, nh)?;
                    encode_jpeg_simd_vec(&resized, nw, nh, JpegColorType::Rgb, opts.quality)?
                } else {
                    encode_jpeg_simd_vec(&data, w, h, JpegColorType::Rgb, opts.quality)?
                }
            }
            FastPng::Rgba { data, w, h } => {
                let rgb = flatten_rgba_to_rgb(&data, opts.background);
                let (nw, nh) = fit_dimensions(w, h, opts.max_side);
                if (nw, nh) != (w, h) {
                    let resized = resize_rgb_simd(rgb, w, h, nw, nh)?;
                    encode_jpeg_simd_vec(&resized, nw, nh, JpegColorType::Rgb, opts.quality)?
                } else {
                    encode_jpeg_simd_vec(&rgb, w, h, JpegColorType::Rgb, opts.quality)?
                }
            }
            FastPng::Luma { data, w, h } => {
                let (nw, nh) = fit_dimensions(w, h, opts.max_side);
                if (nw, nh) != (w, h) {
                    let mut rgb = Vec::with_capacity(data.len() * 3);
                    for &g in &data {
                        rgb.extend_from_slice(&[g, g, g]);
                    }
                    let resized = resize_rgb_simd(rgb, w, h, nw, nh)?;
                    encode_jpeg_simd_vec(&resized, nw, nh, JpegColorType::Rgb, opts.quality)?
                } else {
                    encode_jpeg_simd_vec(&data, w, h, JpegColorType::Luma, opts.quality)?
                }
            }
            FastPng::LumaA { data, w, h } => {
                let rgb = flatten_luma_alpha_to_rgb(&data, opts.background);
                let (nw, nh) = fit_dimensions(w, h, opts.max_side);
                if (nw, nh) != (w, h) {
                    let resized = resize_rgb_simd(rgb, w, h, nw, nh)?;
                    encode_jpeg_simd_vec(&resized, nw, nh, JpegColorType::Rgb, opts.quality)?
                } else {
                    encode_jpeg_simd_vec(&rgb, w, h, JpegColorType::Rgb, opts.quality)?
                }
            }
        };
        write_atomic(&slot, &encoded)?;
        return Ok(slot.commit());
    }

    let mut img = load_from_bytes(&bytes)?;
    if matches!(fmt, ImageFormat::Jpeg | ImageFormat::Bmp) {
        img = DynamicImage::ImageRgb8(flatten_dynamic(img, opts.background));
    }
    let side = match (fmt, opts.max_side) {
        (ImageFormat::Ico, 0 | 257..) => 256,
        (_, side) => side,
    };
    let (nw, nh) = fit_dimensions(img.width(), img.height(), side);
    if (nw, nh) != (img.width(), img.height()) {
        img = resize_dynamic_simd(img, nw, nh)?;
    }

    if fmt == ImageFormat::Jpeg {
        let rgb = flatten_dynamic(img, opts.background);
        let encoded = encode_jpeg_simd_vec(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            JpegColorType::Rgb,
            opts.quality,
        )?;
        write_atomic(&slot, &encoded)?;
        return Ok(slot.commit());
    }

    let img = match img {
        DynamicImage::ImageRgba8(_) | DynamicImage::ImageRgb8(_) => img,
        _ if img.color().has_alpha() => DynamicImage::ImageRgba8(img.into_rgba8()),
        _ => DynamicImage::ImageRgb8(img.into_rgb8()),
    };
    let mut out = Cursor::new(Vec::with_capacity(256 * 1024));
    img.write_to(&mut out, fmt).map_err(io::Error::other)?;
    write_atomic(&slot, out.get_ref())?;
    Ok(slot.commit())
}

/// El resultado interior corresponde a cada ruta, incluso si falla otra conversión.
pub fn convert_batch(
    inputs: &[PathBuf],
    target: &str,
    opts: &Options,
) -> io::Result<Vec<io::Result<PathBuf>>> {
    let target = target.trim_start_matches('.').to_ascii_lowercase();
    let ext = match target.as_str() {
        "jpeg" => "jpg",
        "tif" => "tiff",
        s => s,
    };
    let fmt = ImageFormat::from_extension(ext)
        .filter(|_| TARGETS.contains(&ext))
        .ok_or_else(|| io::Error::other(format!("Formato de salida desconocido «{target}».")))?;
    if !(1..=100).contains(&opts.quality) {
        return Err(io::Error::other("La calidad debe estar entre 1 y 100."));
    }
    let mut batch = BatchOutputs::new(inputs)?;
    if let Some(dir) = &opts.output_dir {
        fs::create_dir_all(dir)?;
    }
    let slots: Vec<_> = inputs
        .iter()
        .map(|p| {
            let name = p
                .file_name()
                .ok_or_else(|| io::Error::other("Falta el nombre de entrada."))?;
            let mut dest = opts
                .output_dir
                .as_ref()
                .map_or_else(|| p.clone(), |dir| dir.join(name));
            dest.set_extension(ext);
            batch.reserve(&dest, opts.overwrite)
        })
        .collect();
    Ok(inputs
        .par_iter()
        .zip(slots)
        .map(|(p, slot)| convert_one(p, slot?, fmt, opts))
        .collect())
}
