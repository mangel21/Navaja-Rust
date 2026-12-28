use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, codecs::jpeg::JpegEncoder,
    imageops::FilterType,
};
use navaja_core::{BatchOutputs, Reservation};
use rayon::prelude::*;
use serde::Serialize;
use std::{
    fs,
    io::{self, BufWriter, Cursor, Seek, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub const TARGETS: &[&str] = &[
    "jpg", "png", "webp", "bmp", "gif", "tiff", "ico", "tga", "qoi",
];

#[derive(Debug, Serialize)]
pub struct Probe {
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub has_alpha: bool,
    pub bytes: u64,
}

pub fn probe(path: &Path) -> io::Result<Probe> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let format = reader
        .format()
        .ok_or_else(|| io::Error::other("Formato de imagen desconocido."))?;
    let decoder = reader.into_decoder().map_err(io::Error::other)?;
    let (width, height) = decoder.dimensions();
    Ok(Probe {
        width,
        height,
        format: format!("{format:?}").to_lowercase(),
        has_alpha: decoder.color_type().has_alpha(),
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

fn flatten(img: DynamicImage, bg: [u8; 3]) -> DynamicImage {
    if !img.color().has_alpha() {
        return DynamicImage::ImageRgb8(img.into_rgb8());
    }
    let rgba = img.into_rgba8();
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    rgb.par_chunks_mut(3)
        .zip(rgba.par_chunks(4))
        .for_each(|(dest, src)| {
            let alpha = src[3] as u16;
            for i in 0..3 {
                dest[i] =
                    ((src[i] as u16 * alpha + bg[i] as u16 * (255 - alpha) + 127) / 255) as u8;
            }
        });
    DynamicImage::ImageRgb8(rgb)
}

fn load(path: &Path) -> io::Result<DynamicImage> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()
        .map_err(io::Error::other)?;
    let orientation = decoder.orientation().map_err(io::Error::other)?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(io::Error::other)?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn encode<W: Write + Seek>(
    mut out: W,
    img: DynamicImage,
    fmt: ImageFormat,
    quality: u8,
) -> io::Result<()> {
    if fmt == ImageFormat::Jpeg {
        JpegEncoder::new_with_quality(&mut out, quality).encode_image(&img)
    } else {
        let img = match img {
            DynamicImage::ImageRgba8(_) | DynamicImage::ImageRgb8(_) => img,
            _ if img.color().has_alpha() => DynamicImage::ImageRgba8(img.into_rgba8()),
            _ => DynamicImage::ImageRgb8(img.into_rgb8()),
        };
        img.write_to(&mut out, fmt)
    }
    .map_err(io::Error::other)?;
    out.flush()
}

pub fn thumbnail(path: &Path, side: u32, png: bool) -> io::Result<Vec<u8>> {
    if side == 0 {
        return Err(io::Error::other(
            "La miniatura necesita un lado mayor que cero.",
        ));
    }
    let mut img = load(path)?;
    if img.width().max(img.height()) > side {
        img = img.thumbnail(side, side)
    }
    let mut out = Cursor::new(Vec::new());
    if png {
        encode(&mut out, img, ImageFormat::Png, 85)?
    } else {
        encode(&mut out, flatten(img, [255; 3]), ImageFormat::Jpeg, 85)?
    }
    Ok(out.into_inner())
}

fn convert_one(
    path: &Path,
    slot: Reservation,
    fmt: ImageFormat,
    opts: &Options,
) -> io::Result<PathBuf> {
    let mut img = load(path)?;
    if matches!(fmt, ImageFormat::Jpeg | ImageFormat::Bmp) {
        img = flatten(img, opts.background)
    }
    let side = match (fmt, opts.max_side) {
        (ImageFormat::Ico, 0 | 257..) => 256,
        (_, side) => side,
    };
    if side > 0 && img.width().max(img.height()) > side {
        img = img.resize(side, side, FilterType::Lanczos3);
    }
    let mut tmp = NamedTempFile::new_in(slot.path().parent().unwrap_or(Path::new(".")))?;
    encode(BufWriter::new(tmp.as_file_mut()), img, fmt, opts.quality)?;
    tmp.persist(slot.path()).map_err(|e| e.error)?;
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
        fs::create_dir_all(dir)?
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
