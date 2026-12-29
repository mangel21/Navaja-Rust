use super::{DynamicImage, Orientation, Path, Probe, RgbaImage, fs, io};
use navaja_core::ext_of;
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, RPC_E_CHANGED_MODE},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICBitmapFrameDecode,
            IWICImagingFactory, IWICPixelFormatInfo2, WICConvertBitmapSource,
            WICDecodeMetadataCacheOnDemand,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, StructuredStorage::PROPVARIANT,
        },
    },
    core::{HSTRING, Interface, w},
};

struct ComGuard;
impl Drop for ComGuard {
    fn drop(&mut self) {
        // Solo se construye si este hilo debe equilibrar CoInitializeEx.
        unsafe { CoUninitialize() };
    }
}

fn orientation(frame: &IWICBitmapFrameDecode) -> Option<Orientation> {
    let reader = unsafe { frame.GetMetadataQueryReader() }.ok()?;
    for query in [
        w!("/ifd/{ushort=274}"),
        w!("/app1/ifd/{ushort=274}"),
        w!("/heif/ifd/{ushort=274}"),
    ] {
        let mut value = PROPVARIANT::default();
        if unsafe { reader.GetMetadataByName(query, &mut value) }.is_ok()
            && let Ok(tag) = u16::try_from(&value)
            && let Ok(tag) = u8::try_from(tag)
            && let Some(orient) = Orientation::from_exif(tag)
        {
            return Some(orient);
        }
    }
    None
}

fn codec_error(path: &Path, err: windows::core::Error) -> io::Error {
    let extension = if ext_of(path) == "avif" {
        "Extensiones de imagen AV1 (Extensiones de vídeo AV1) y Extensiones de imagen HEIF"
    } else {
        "Extensiones de imagen HEIF y, para fotos HEVC, Extensiones de vídeo HEVC"
    };
    io::Error::other(format!(
        "WIC no pudo leer «{}». Comprueba que el archivo sea válido y que estén instaladas las {extension}. {err}",
        path.display()
    ))
}

fn with_frame<T>(
    path: &Path,
    read: impl FnOnce(
        &IWICImagingFactory,
        &IWICBitmapFrameDecode,
        u32,
        u32,
        Orientation,
    ) -> io::Result<T>,
) -> io::Result<T> {
    // Rayon y WebView2 pueden usar apartamentos distintos. Si el hilo ya es STA,
    // se aprovecha su inicialización sin adquirir ni liberar una referencia.
    let status = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _guard = if status == RPC_E_CHANGED_MODE {
        None
    } else {
        status.ok().map_err(io::Error::other)?;
        Some(ComGuard)
    };
    let factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(io::Error::other)?;
    let decoder = unsafe {
        factory.CreateDecoderFromFilename(
            &HSTRING::from(path.as_os_str()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )
    }
    .map_err(|e| codec_error(path, e))?;
    let frame = unsafe { decoder.GetFrame(0) }.map_err(|e| codec_error(path, e))?;
    let (mut width, mut height) = (0, 0);
    unsafe { frame.GetSize(&mut width, &mut height) }.map_err(|e| codec_error(path, e))?;
    let orient = orientation(&frame).unwrap_or(Orientation::NoTransforms);
    read(&factory, &frame, width, height, orient)
}

pub(super) fn probe(path: &Path) -> io::Result<Probe> {
    let bytes = fs::metadata(path)?.len();
    with_frame(path, |factory, frame, mut width, mut height, orient| {
        let orientation = orient.to_exif();
        if orientation >= 5 {
            std::mem::swap(&mut width, &mut height);
        }
        let has_alpha = unsafe {
            frame
                .GetPixelFormat()
                .and_then(|id| factory.CreateComponentInfo(&id))
                .and_then(|info| info.cast::<IWICPixelFormatInfo2>())
                .and_then(|info| info.SupportsTransparency())
                .is_ok_and(|value| value.as_bool())
        };
        Ok(Probe {
            width,
            height,
            format: ext_of(path),
            orientation,
            has_alpha,
            bytes,
        })
    })
}

pub(super) fn decode(path: &Path) -> io::Result<DynamicImage> {
    with_frame(path, |_, frame, width, height, orient| {
        // WIC expresa tanto el ancho de fila como el tamaño del búfer en UINT.
        let len = width
            .checked_mul(4)
            .and_then(|stride| stride.checked_mul(height))
            .filter(|&n| n != 0)
            .ok_or_else(|| io::Error::other("Dimensiones inválidas para WIC."))?;
        image::Limits::default()
            .reserve(u64::from(len))
            .map_err(io::Error::other)?;
        let source = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, frame) }
            .map_err(|e| codec_error(path, e))?;
        let mut pixels = vec![0; len as usize];
        unsafe { source.CopyPixels(std::ptr::null(), width * 4, &mut pixels) }
            .map_err(|e| codec_error(path, e))?;
        let rgba = RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| io::Error::other("Búfer RGBA inválido."))?;
        let mut image = DynamicImage::ImageRgba8(rgba);
        image.apply_orientation(orient);
        Ok(image)
    })
}
