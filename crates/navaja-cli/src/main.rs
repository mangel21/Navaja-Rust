use clap::{Args, Parser, Subcommand, ValueEnum, error::ErrorKind};
use navaja_convert::{
    DATA_TARGETS, DOC_TARGETS, TextBatch, describe_table, zip_create,
    zip_extract,
};
use navaja_core::{KINDS, Kind, ext_of, human_size, kind_of, parse_pages, size_change};
use navaja_fs::{
    F_CLOUD, F_DIR, F_HIDDEN, SearchFilter, Sort, batch_rename_apply, batch_rename_plan,
    find_duplicates, is_cloud_only, list_dir, map_folder, move_entries, safe_rename, safe_trash,
    search_dir, search_dir_filtered, sha256_file, sort_entries,
};
use navaja_image::{
    CropRect, Options, TARGETS, Transform, convert_batch, convert_batch_with_transform,
    decode_oriented, parse_background, probe,
};
use navaja_pdf::{
    PdfSignatureRect, pdf_add_signature_rgba, pdf_extract, pdf_extract_text_pages, pdf_info,
    pdf_merge, pdf_rotate,
};
use navaja_video::{
    AUDIO_TARGETS, AudioConvertOptions, OutputFormat, Preset, ShrinkOptions, TargetLimit,
    convert_audio_batch, copy_files_to_clipboard, shrink_batch,
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    error::Error,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(
    name = "navaja",
    version,
    about = "Explora, organiza y convierte archivos en local (CLI optimizada para personas y agentes)"
)]
struct Cli {
    /// Escribe el resultado en JSON
    #[arg(long, global = true)]
    json: bool,
    /// Permite procesar archivos OneDrive solo-nube (por defecto se omiten para no descargarlos)
    #[arg(long = "incluir-nube", alias = "include-cloud", global = true)]
    incluir_nube: bool,
    #[command(subcommand)]
    command: Action,
}

#[derive(ValueEnum, Clone, Copy)]
enum Order {
    #[value(alias = "name")]
    Nombre,
    #[value(alias = "size")]
    Tamano,
    #[value(alias = "date")]
    Fecha,
}

#[derive(ValueEnum, Clone, Copy)]
enum VideoPresetArg {
    Discord,
    Nitro,
    Whatsapp,
    #[value(name = "whatsapp-ligero", alias = "whatsapp-light")]
    WhatsappLigero,
    Messenger,
    #[value(alias = "email", alias = "mail")]
    Correo,
}
impl From<VideoPresetArg> for Preset {
    fn from(value: VideoPresetArg) -> Self {
        match value {
            VideoPresetArg::Discord => Preset::Discord,
            VideoPresetArg::Nitro => Preset::Nitro,
            VideoPresetArg::Whatsapp => Preset::Whatsapp,
            VideoPresetArg::WhatsappLigero => Preset::WhatsappLigero,
            VideoPresetArg::Messenger => Preset::Messenger,
            VideoPresetArg::Correo => Preset::Correo,
        }
    }
}

#[derive(ValueEnum, Clone, Copy)]
enum VideoFormatArg {
    Mp4,
    Webm,
    Gif,
}
impl From<VideoFormatArg> for OutputFormat {
    fn from(value: VideoFormatArg) -> Self {
        match value {
            VideoFormatArg::Mp4 => OutputFormat::Mp4,
            VideoFormatArg::Webm => OutputFormat::Webm,
            VideoFormatArg::Gif => OutputFormat::Gif,
        }
    }
}

fn parse_mb(raw: &str) -> std::result::Result<f64, String> {
    let parsed: f64 = raw
        .trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| format!("Valor de MB inválido: «{raw}»."))?;
    TargetLimit::custom_mb(parsed)?;
    Ok(parsed)
}

fn parse_crop(raw: &str) -> std::result::Result<CropRect, String> {
    let parts: Vec<&str> = raw.split([',', 'x', 'X', ':']).map(str::trim).collect();
    if parts.len() != 4 {
        return Err("Formato de recorte inválido. Usa x,y,ancho,alto (ej. 10,20,800,600).".into());
    }
    let vals: std::result::Result<Vec<u32>, _> = parts.iter().map(|p| p.parse::<u32>()).collect();
    let vals = vals
        .map_err(|_| "Las coordenadas de recorte deben ser enteros positivos (x,y,ancho,alto).")?;
    if vals[2] == 0 || vals[3] == 0 {
        return Err("El ancho y el alto del recorte deben ser mayores que 0.".into());
    }
    Ok(CropRect {
        x: vals[0],
        y: vals[1],
        width: vals[2],
        height: vals[3],
    })
}

fn parse_rotation(raw: &str) -> std::result::Result<u16, String> {
    match raw.trim().parse::<u16>() {
        Ok(deg @ (0 | 90 | 180 | 270)) => Ok(deg),
        _ => Err("El giro debe ser 0, 90, 180 o 270 grados.".into()),
    }
}

#[derive(Args)]
struct ConvertirArgs {
    rutas: Vec<PathBuf>,
    #[arg(short = 'a', long = "a", alias = "to")]
    formato: String,
    #[arg(short = 'o', long = "salida", alias = "output")]
    carpeta: Option<PathBuf>,
    /// Calidad JPEG
    #[arg(long, alias = "quality", default_value_t = 85, value_parser = clap::value_parser!(u8).range(1..=100))]
    calidad: u8,
    /// Limita el lado mayor en píxeles (0 conserva el tamaño)
    #[arg(long = "max-lado", alias = "max-side", default_value_t = 0)]
    max_lado: u32,
    #[arg(long, alias = "bg", default_value = "#ffffff", value_parser = parse_background)]
    fondo: [u8; 3],
    /// Giro horario en grados (0, 90, 180 o 270)
    #[arg(long, alias = "rotate", default_value_t = 0, value_parser = parse_rotation)]
    rotar: u16,
    /// Voltea horizontalmente la imagen
    #[arg(long = "voltear-h", alias = "flip-h")]
    voltear_h: bool,
    /// Voltea verticalmente la imagen
    #[arg(long = "voltear-v", alias = "flip-v")]
    voltear_v: bool,
    /// Recorta un rectángulo tras EXIF (formato: x,y,ancho,alto)
    #[arg(long, alias = "crop", value_parser = parse_crop)]
    recortar: Option<CropRect>,
    /// Permite sustituir salidas existentes, protegiendo todas las entradas
    #[arg(long, alias = "overwrite")]
    reemplazar: bool,
    /// Lee rutas adicionales desde stdin (una por línea)
    #[arg(long)]
    stdin: bool,
}

#[derive(Args)]
struct EncogerArgs {
    rutas: Vec<PathBuf>,
    /// Preset de destino (por defecto: discord = 20 MB)
    #[arg(long, value_enum, conflicts_with = "mb")]
    preset: Option<VideoPresetArg>,
    /// Límite personalizado en MB decimales (1 MB = 1 000 000 B)
    #[arg(long, value_parser = parse_mb)]
    mb: Option<f64>,
    /// Formato de salida
    #[arg(long, alias = "format", value_enum, default_value = "mp4")]
    formato: VideoFormatArg,
    /// Desactiva la codificación por GPU (fuerza libx264)
    #[arg(long = "sin-gpu", alias = "no-gpu")]
    sin_gpu: bool,
    /// Conserva los fotogramas por segundo originales (>35 fps)
    #[arg(long = "mantener-fps", alias = "keep-fps")]
    mantener_fps: bool,
    /// Copia las salidas al portapapeles de Windows (CF_HDROP)
    #[arg(long, alias = "copy")]
    copiar: bool,
    #[arg(short = 'o', long = "salida", alias = "output")]
    carpeta: Option<PathBuf>,
    /// Permite sustituir salidas existentes, protegiendo todas las entradas
    #[arg(long, alias = "overwrite")]
    reemplazar: bool,
    /// Lee rutas adicionales desde stdin (una por línea)
    #[arg(long)]
    stdin: bool,
}

#[derive(Args)]
struct AudioArgs {
    rutas: Vec<PathBuf>,
    /// Formato de salida: mp3, m4a, wav, flac, ogg, opus
    #[arg(short = 'a', long = "a", alias = "to")]
    formato: String,
    /// Bitrate en kbps para formatos con pérdida (por defecto 192)
    #[arg(long, default_value_t = 192)]
    bitrate: u32,
    #[arg(short = 'o', long = "salida", alias = "output")]
    carpeta: Option<PathBuf>,
    /// Permite sustituir salidas existentes
    #[arg(long, alias = "overwrite")]
    reemplazar: bool,
    /// Lee rutas adicionales desde stdin (una por línea)
    #[arg(long)]
    stdin: bool,
}

#[derive(Args)]
struct BuscarArgs {
    carpeta: PathBuf,
    #[arg(default_value = "*")]
    patron: String,
    #[arg(long, alias = "limit", default_value_t = 500)]
    limite: usize,
    /// Filtra por extensión sin punto (repetible o separada por comas, ej. --ext pdf,docx)
    #[arg(long = "ext", value_delimiter = ',')]
    exts: Vec<String>,
    /// Tamaño mínimo en KB
    #[arg(long = "min-kb")]
    min_kb: Option<u64>,
    /// Tamaño máximo en KB
    #[arg(long = "max-kb")]
    max_kb: Option<u64>,
    /// Solo archivos modificados en los últimos N días
    #[arg(long, alias = "days")]
    dias: Option<u64>,
    /// Omite archivos OneDrive solo-nube
    #[arg(long = "solo-local", alias = "local-only")]
    solo_local: bool,
}

#[derive(Args)]
struct ConvertFileArgs {
    rutas: Vec<PathBuf>,
    /// Formato de salida
    #[arg(short = 'a', long = "a", alias = "to")]
    formato: String,
    /// Archivo o carpeta de salida
    #[arg(short = 'o', long = "salida", alias = "output")]
    salida: Option<PathBuf>,
    /// Permite sustituir salidas existentes
    #[arg(long, alias = "overwrite")]
    reemplazar: bool,
    /// Lee rutas adicionales desde stdin (una por línea)
    #[arg(long)]
    stdin: bool,
}

#[derive(Subcommand)]
enum Action {
    /// Muestra familias y formatos de salida
    #[command(alias = "formats")]
    Formatos { familia: Option<String> },

    /// Consulta tamaños y metadatos
    Info {
        rutas: Vec<PathBuf>,
        /// Lee rutas adicionales desde stdin (una por línea)
        #[arg(long)]
        stdin: bool,
    },

    /// Convierte y transforma imágenes en paralelo (admite HEIC/AVIF vía WIC, giro, volteo y recorte)
    #[command(alias = "convert")]
    Convertir(Box<ConvertirArgs>),

    /// Encoge vídeos para ajustarlos a un límite estricto en MB (MP4, WebM o GIF)
    #[command(alias = "shrink")]
    Encoger(Box<EncogerArgs>),

    /// Convierte archivos de audio o extrae el audio de un vídeo (requiere FFmpeg)
    Audio(Box<AudioArgs>),

    /// Lista una carpeta con las subcarpetas primero (admite paginación y filtro solo-local)
    Ls {
        #[arg(default_value = ".")]
        carpeta: PathBuf,
        #[arg(long, alias = "sort", value_enum, default_value = "nombre")]
        orden: Order,
        /// Máximo de entradas a devolver (útil para limitar tokens en carpetas grandes)
        #[arg(long, alias = "limit")]
        limite: Option<usize>,
        /// Desplazamiento inicial para paginar resultados
        #[arg(long, default_value_t = 0)]
        offset: usize,
        /// Omite archivos OneDrive solo-nube
        #[arg(long = "solo-local", alias = "local-only")]
        solo_local: bool,
        /// Oculta archivos ocultos del sistema
        #[arg(long = "sin-ocultos", alias = "no-hidden")]
        sin_ocultos: bool,
    },

    /// Busca por nombre (comodines * y ?) y filtros rápidos en un pase Win32
    #[command(alias = "search")]
    Buscar(Box<BuscarArgs>),

    /// Calcula SHA-256
    Hash { archivo: PathBuf },

    /// Interpreta páginas de PDF y devuelve índices desde cero
    #[command(alias = "pages")]
    Paginas {
        #[arg(allow_hyphen_values = true)]
        spec: String,
        total: usize,
    },

    /// Operaciones nativas sobre archivos PDF (info, unir, extraer, rotar, texto, firmar)
    Pdf {
        #[command(subcommand)]
        accion: Box<PdfAction>,
    },

    /// Convierte datos tabulares en Rust puro (CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML ⇄ XLSX/ODS)
    #[command(alias = "data")]
    Datos(Box<ConvertFileArgs>),

    /// Convierte documentos de texto en Rust puro (Markdown → HTML, HTML → MD/TXT)
    Doc(Box<ConvertFileArgs>),

    /// Crea y extrae archivos ZIP en Rust puro (con protección zip-slip)
    Zip {
        #[command(subcommand)]
        accion: Box<ZipAction>,
    },

    /// Radiografía rápida de una carpeta (familias, top pesados y OneDrive solo-nube)
    #[command(alias = "map")]
    Mapa {
        #[arg(default_value = ".")]
        carpeta: PathBuf,
        /// Profundidad máxima de subcarpetas (omitir = completa)
        #[arg(long, alias = "depth")]
        profundidad: Option<usize>,
        /// Número de archivos y carpetas más pesados a listar
        #[arg(long, default_value_t = 15)]
        top: usize,
    },

    /// Detecta archivos duplicados exactos (tamaño -> hash 4 KB -> SHA-256 paralelo)
    #[command(alias = "dupes", alias = "duplicates")]
    Duplicados {
        #[arg(default_value = ".")]
        carpeta: PathBuf,
        /// Tamaño mínimo en KB (por defecto 1 KB)
        #[arg(long = "min-kb", default_value_t = 1)]
        min_kb: u64,
        /// Máximo de grupos de duplicados a devolver
        #[arg(long, alias = "limit", default_value_t = 200)]
        limite: usize,
    },

    /// Envía archivos o carpetas a la Papelera de Windows (reversible)
    #[command(alias = "trash")]
    Papelera {
        rutas: Vec<PathBuf>,
        /// Muestra el plan sin enviar nada a la Papelera
        #[arg(long, alias = "dry-run")]
        simular: bool,
        /// Lee rutas adicionales desde stdin (una por línea)
        #[arg(long)]
        stdin: bool,
    },

    /// Mueve archivos a una carpeta protegiendo colisiones (admite --simular)
    #[command(alias = "move", alias = "mv")]
    Mover {
        rutas: Vec<PathBuf>,
        #[arg(short = 'd', long = "destino", alias = "dest")]
        destino: PathBuf,
        /// Permite sobrescribir archivos existentes en destino
        #[arg(long, alias = "overwrite")]
        reemplazar: bool,
        /// Muestra el plan sin mover ningún archivo
        #[arg(long, alias = "dry-run")]
        simular: bool,
        /// Lee rutas adicionales desde stdin (una por línea)
        #[arg(long)]
        stdin: bool,
    },

    /// Renombra un archivo o carpeta de forma segura (admite --simular)
    #[command(alias = "rename")]
    Renombrar {
        ruta: PathBuf,
        nuevo_nombre: String,
        /// Muestra el plan sin renombrar nada
        #[arg(long, alias = "dry-run")]
        simular: bool,
    },

    /// Renombra varios archivos atómicamente en dos fases con plantilla ({nombre}, {n:03}, {carpeta}, {ext})
    #[command(name = "renombrar-lote", alias = "batch-rename")]
    RenombrarLote {
        rutas: Vec<PathBuf>,
        /// Plantilla de nombre (ej. "factura_{n:03}", "{carpeta}_{nombre}")
        #[arg(short = 'p', long = "plantilla", alias = "template")]
        plantilla: String,
        /// Muestra el plan validado sin renombrar ningún archivo
        #[arg(long, alias = "dry-run")]
        simular: bool,
        /// Lee rutas adicionales desde stdin (una por línea)
        #[arg(long)]
        stdin: bool,
    },
}

#[derive(Subcommand)]
enum PdfAction {
    /// Muestra páginas, tamaño y metadatos de uno o más PDF
    Info {
        rutas: Vec<PathBuf>,
        #[arg(long)]
        stdin: bool,
    },
    /// Une varios archivos PDF en uno solo
    #[command(alias = "merge")]
    Unir {
        rutas: Vec<PathBuf>,
        #[arg(short = 'o', long = "salida", alias = "output")]
        salida: PathBuf,
        #[arg(long)]
        stdin: bool,
    },
    /// Extrae páginas concretas (ej. "1-3, 5, 8-") a un nuevo PDF
    #[command(alias = "extract")]
    Extraer {
        archivo: PathBuf,
        #[arg(long = "paginas", alias = "pages", allow_hyphen_values = true)]
        paginas: String,
        #[arg(short = 'o', long = "salida", alias = "output")]
        salida: PathBuf,
    },
    /// Rota las páginas indicadas 90, 180 o 270 grados
    #[command(alias = "rotate")]
    Rotar {
        archivo: PathBuf,
        #[arg(long = "grados", alias = "degrees")]
        grados: i64,
        #[arg(
            long = "paginas",
            alias = "pages",
            default_value = "todas",
            allow_hyphen_values = true
        )]
        paginas: String,
        #[arg(short = 'o', long = "salida", alias = "output")]
        salida: PathBuf,
    },
    /// Extrae texto limpio por rango de páginas (con límite opcional de caracteres para agentes)
    #[command(alias = "text")]
    Texto {
        archivo: PathBuf,
        /// Rango de páginas (vacío o "todas" = documento completo)
        #[arg(
            long = "paginas",
            alias = "pages",
            default_value = "",
            allow_hyphen_values = true
        )]
        paginas: String,
        /// Máximo de caracteres Unicode a devolver (evita desbordar contexto)
        #[arg(long = "max-chars")]
        max_chars: Option<usize>,
    },
    /// Inserta una firma visual (PNG/imagen) sobre una página del PDF
    #[command(alias = "sign")]
    Firmar {
        archivo: PathBuf,
        /// Página 1-based donde estampar la firma
        #[arg(long = "pagina", alias = "page", default_value_t = 1)]
        pagina: u32,
        /// Imagen de la firma (recomendado PNG con fondo transparente)
        #[arg(long = "imagen", alias = "image")]
        imagen: PathBuf,
        /// Posición horizontal normalizada 0..1 (origen arriba-izquierda)
        #[arg(long, default_value_t = 0.62)]
        x: f32,
        /// Posición vertical normalizada 0..1 (origen arriba-izquierda)
        #[arg(long, default_value_t = 0.80)]
        y: f32,
        /// Ancho normalizado 0..1 respecto a la página
        #[arg(long = "ancho", alias = "width", default_value_t = 0.28)]
        ancho: f32,
        /// Alto normalizado 0..1 respecto a la página
        #[arg(long = "alto", alias = "height", default_value_t = 0.10)]
        alto: f32,
        #[arg(short = 'o', long = "salida", alias = "output")]
        salida: PathBuf,
    },
}

#[derive(Subcommand)]
enum ZipAction {
    /// Comprime archivos o carpetas en un archivo ZIP (omite OneDrive CLOUD_ONLY)
    #[command(alias = "create")]
    Crear {
        rutas: Vec<PathBuf>,
        #[arg(short = 'o', long = "salida", alias = "output")]
        salida: PathBuf,
        #[arg(long)]
        stdin: bool,
    },
    /// Extrae un archivo ZIP con protección estricta contra zip-slip
    #[command(alias = "extract")]
    Extraer {
        archivo: PathBuf,
        #[arg(short = 'o', long = "salida", alias = "output")]
        salida: Option<PathBuf>,
    },
}

fn collect_input_paths(mut rutas: Vec<PathBuf>, from_stdin: bool) -> Result<Vec<PathBuf>> {
    if from_stdin {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = line?;
            let trimmed = line.trim().trim_matches('"');
            if !trimmed.is_empty() {
                rutas.push(PathBuf::from(trimmed));
            }
        }
    }
    if rutas.is_empty() {
        return Err("Debes indicar al menos una ruta (o pasar rutas por --stdin).".into());
    }
    Ok(rutas)
}

fn expand(paths: Vec<PathBuf>, allow_cloud: bool) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    let mut skipped_cloud = 0usize;
    for p in paths {
        let text = p.to_string_lossy();
        let matches = if !p.exists() && text.contains(['*', '?', '[']) {
            glob::glob_with(
                &text,
                glob::MatchOptions {
                    case_sensitive: false,
                    ..Default::default()
                },
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?
        } else {
            vec![p.clone()]
        };
        if matches.is_empty() {
            return Err(format!("No hay coincidencias para «{text}».").into());
        }
        for path in matches {
            let mut add = |file: &Path| -> io::Result<()> {
                if !allow_cloud && is_cloud_only(file) {
                    skipped_cloud += 1;
                    return Ok(());
                }
                if seen.insert(file.canonicalize()?) {
                    files.push(std::path::absolute(file)?)
                }
                Ok(())
            };
            if path.is_dir() {
                for item in walkdir::WalkDir::new(path).sort_by_file_name() {
                    let item = item?;
                    let name = item.file_name().to_string_lossy();
                    if item.file_type().is_file()
                        && !name.starts_with('.')
                        && !name.starts_with("~$")
                    {
                        add(item.path())?
                    }
                }
            } else if path.is_file() {
                add(&path)?
            } else {
                return Err(format!("No existe «{}».", path.display()).into());
            }
        }
    }
    if files.is_empty() {
        if skipped_cloud > 0 {
            return Err(format!(
                "Se omitieron {skipped_cloud} archivo(s) OneDrive solo-nube (CLOUD_ONLY). Usa --incluir-nube si realmente quieres descargarlos."
            )
            .into());
        }
        return Err("No se encontraron archivos.".into());
    }
    Ok(files)
}

fn info(path: &Path) -> Result<Value> {
    let kind = kind_of(path);
    let meta = match kind {
        Some(Kind::Image) => probe(path).map(|p| json!(p)),
        Some(Kind::Pdf) => pdf_info(path).map(|p| json!(p)),
        Some(Kind::Data)
            if matches!(
                ext_of(path).as_str(),
                "csv" | "tsv" | "json" | "xlsx" | "xls" | "ods"
            ) =>
        {
            describe_table(path).map(|t| json!(t))
        }
        Some(Kind::Audio | Kind::Video) => navaja_media::ffprobe(path)
            .map(|value| value.unwrap_or_else(|| json!({"aviso":"FFprobe no está disponible."}))),
        _ => Ok(json!({})),
    }
    .unwrap_or_else(|e| json!({"error":e.to_string()}));
    Ok(json!({
        "path": path,
        "kind": kind,
        "size": fs::metadata(path)?.len(),
        "cloud_only": is_cloud_only(path),
        "meta": meta
    }))
}

fn print_json(data: &impl serde::Serialize) -> Result<()> {
    let mut out = io::BufWriter::with_capacity(262_144, io::stdout().lock());
    serde_json::to_writer(&mut out, data)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

fn run(cli: Cli) -> Result<bool> {
    let json = cli.json;
    let allow_cloud = cli.incluir_nube;
    match cli.command {
        Action::Formatos { familia } => {
            let mut rows = Vec::new();
            for f in KINDS {
                if familia
                    .as_deref()
                    .is_some_and(|s| s != f.id && !(s == "image.convert" && f.kind == Kind::Image))
                {
                    continue;
                }
                let (op_label, targets): (&str, &[&str]) = match f.kind {
                    Kind::Image => ("image.convert", TARGETS),
                    Kind::Video => ("video.encoger", &["mp4", "webm", "gif"]),
                    Kind::Audio => ("audio.convert", AUDIO_TARGETS),
                    Kind::Pdf => ("pdf", &["info", "unir", "extraer", "rotar", "texto", "firmar"]),
                    Kind::Data => ("data.convert", DATA_TARGETS),
                    Kind::Document => ("doc.convert", DOC_TARGETS),
                    Kind::Model3d => ("model3d", &[]),
                };
                if json {
                    rows.push(
                        json!({"kind": f.kind, "label": f.label, "op": op_label, "exts": f.exts, "targets": targets}),
                    );
                } else {
                    println!("{}  ({})  {}", f.id, f.label, f.exts.join(" "));
                    if !targets.is_empty() {
                        println!("  {op_label} → {}", targets.join(" "))
                    }
                }
            }
            if familia.is_some()
                && !KINDS.iter().any(|f| familia.as_deref() == Some(f.id))
                && familia.as_deref() != Some("image.convert")
            {
                return Err("Familia desconocida. Consulta «navaja formatos».".into());
            }
            if json {
                print_json(&rows)?
            }
        }
        Action::Info { rutas, stdin } => {
            let raw = collect_input_paths(rutas, stdin)?;
            let mut rows = Vec::new();
            for p in expand(raw, allow_cloud)? {
                let row = info(&p)?;
                if json {
                    rows.push(row)
                } else {
                    println!(
                        "{}  [{} · {}]  {}",
                        p.display(),
                        row["kind"].as_str().unwrap_or("sin clasificar"),
                        human_size(row["size"].as_u64().unwrap()),
                        row["meta"]
                    )
                }
            }
            if json {
                print_json(&rows)?
            }
        }
        Action::Convertir(boxed) => {
            let ConvertirArgs {
                rutas,
                formato,
                carpeta,
                calidad,
                max_lado,
                fondo,
                rotar,
                voltear_h,
                voltear_v,
                recortar,
                reemplazar,
                stdin,
            } = *boxed;
            let start = Instant::now();
            let raw = collect_input_paths(rutas, stdin)?;
            let paths = expand(raw, allow_cloud)?;
            let opts = Options {
                quality: calidad,
                max_side: max_lado,
                background: fondo,
                output_dir: carpeta,
                overwrite: reemplazar,
            };
            let transform = Transform {
                rotate: rotar,
                flip_h: voltear_h,
                flip_v: voltear_v,
                crop: recortar,
            };
            let has_transform =
                transform.rotate != 0 || transform.flip_h || transform.flip_v || transform.crop.is_some();
            let results = if has_transform {
                convert_batch_with_transform(&paths, &formato, &opts, &transform)?
            } else {
                convert_batch(&paths, &formato, &opts)?
            };
            let ok = results.iter().all(|r| r.is_ok());
            let mut jobs = Vec::new();
            for (p, result) in paths.iter().zip(results) {
                if json {
                    jobs.push(json!({"op":"image.convert","inputs":[p],"target":formato,
                        "status":if result.is_ok(){"done"}else{"error"},
                        "outputs":result.iter().collect::<Vec<_>>(),"error":result.err().map(|e|e.to_string()),"message":""}));
                } else {
                    match result {
                        Ok(dest) => println!("{} → {}", p.display(), dest.display()),
                        Err(e) => eprintln!("{} · {e}", p.display()),
                    }
                }
            }
            if json {
                print_json(&json!({"ok":ok,"seconds":start.elapsed().as_secs_f64(),"jobs":jobs}))?
            }
            return Ok(ok);
        }
        Action::Encoger(boxed) => {
            let EncogerArgs {
                rutas,
                preset,
                mb,
                formato,
                sin_gpu,
                mantener_fps,
                copiar,
                carpeta,
                reemplazar,
                stdin,
            } = *boxed;
            let start = Instant::now();
            let raw = collect_input_paths(rutas, stdin)?;
            let paths = expand(raw, allow_cloud)?;
            let target = match (preset, mb) {
                (_, Some(val)) => TargetLimit::custom_mb(val).map_err(io::Error::other)?,
                (Some(p), None) => TargetLimit::Preset(p.into()),
                (None, None) => TargetLimit::Preset(Preset::Discord),
            };
            let opts = ShrinkOptions {
                target,
                format: formato.into(),
                use_gpu: !sin_gpu,
                keep_fps: mantener_fps,
                max_height: None,
                output_dir: carpeta,
                overwrite: reemplazar,
            };
            let results = shrink_batch(&paths, &opts)?;
            let ok = results.iter().all(|r| r.is_ok());
            let mut outputs = Vec::new();
            let mut jobs = Vec::new();
            for (p, result) in paths.iter().zip(results) {
                match result {
                    Ok(res) => {
                        outputs.push(res.output.clone());
                        if json {
                            jobs.push(json!({
                                "op": "video.limit",
                                "inputs": [p],
                                "status": "done",
                                "outputs": [res.output],
                                "result": res,
                                "error": Value::Null,
                            }));
                        } else {
                            println!(
                                "{} → {}  [{} · {} · {} ms]",
                                p.display(),
                                res.output.display(),
                                size_change(res.input_bytes, res.output_bytes),
                                res.encoder,
                                res.elapsed_ms
                            );
                        }
                    }
                    Err(e) => {
                        if json {
                            jobs.push(json!({
                                "op": "video.limit",
                                "inputs": [p],
                                "status": "error",
                                "outputs": [],
                                "error": e.to_string(),
                            }));
                        } else {
                            eprintln!("{} · {e}", p.display());
                        }
                    }
                }
            }
            let mut copied = false;
            let mut copy_error = None;
            if copiar && !outputs.is_empty() {
                match copy_files_to_clipboard(&outputs) {
                    Ok(()) => {
                        copied = true;
                        if !json {
                            println!("Copiado al portapapeles ({} archivo(s)).", outputs.len());
                        }
                    }
                    Err(e) => {
                        copy_error = Some(e.to_string());
                        if !json {
                            eprintln!("Aviso portapapeles · {e}");
                        }
                    }
                }
            }
            if json {
                print_json(&json!({
                    "ok": ok,
                    "seconds": start.elapsed().as_secs_f64(),
                    "copied": copied,
                    "copy_error": copy_error,
                    "jobs": jobs
                }))?;
            }
            return Ok(ok);
        }
        Action::Audio(boxed) => {
            let AudioArgs {
                rutas,
                formato,
                bitrate,
                carpeta,
                reemplazar,
                stdin,
            } = *boxed;
            let start = Instant::now();
            let raw = collect_input_paths(rutas, stdin)?;
            let paths = expand(raw, allow_cloud)?;
            let opts = AudioConvertOptions {
                bitrate_kbps: bitrate,
                output_dir: carpeta,
                overwrite: reemplazar,
            };
            let results = convert_audio_batch(&paths, &formato, &opts)?;
            let ok = results.iter().all(|r| r.is_ok());
            let mut jobs = Vec::with_capacity(paths.len());
            for (p, result) in paths.iter().zip(results) {
                match result {
                    Ok(res) => {
                        if json {
                            jobs.push(json!({
                                "op": "audio.convert",
                                "inputs": [p],
                                "target": res.target,
                                "status": "done",
                                "outputs": [res.output],
                                "result": res,
                                "error": Value::Null,
                            }));
                        } else {
                            println!(
                                "{} → {}  [{} · {} ms]",
                                p.display(),
                                res.output.display(),
                                size_change(res.input_bytes, res.output_bytes),
                                res.elapsed_ms
                            );
                        }
                    }
                    Err(e) => {
                        if json {
                            jobs.push(json!({
                                "op": "audio.convert",
                                "inputs": [p],
                                "target": formato,
                                "status": "error",
                                "outputs": [],
                                "error": e.to_string(),
                            }));
                        } else {
                            eprintln!("{} · {e}", p.display());
                        }
                    }
                }
            }
            if json {
                print_json(&json!({
                    "ok": ok,
                    "seconds": start.elapsed().as_secs_f64(),
                    "jobs": jobs
                }))?;
            }
            return Ok(ok);
        }
        Action::Ls {
            carpeta,
            orden,
            limite,
            offset,
            solo_local,
            sin_ocultos,
        } => {
            let mut entries = list_dir(&carpeta)?;
            if solo_local {
                entries.retain(|e| (e.1 & F_CLOUD) == 0);
            }
            if sin_ocultos {
                entries.retain(|e| (e.1 & F_HIDDEN) == 0);
            }
            sort_entries(
                &mut entries,
                match orden {
                    Order::Nombre => Sort::Name,
                    Order::Tamano => Sort::Size,
                    Order::Fecha => Sort::Date,
                },
            );
            let entries: Vec<_> = entries
                .into_iter()
                .skip(offset)
                .take(limite.unwrap_or(usize::MAX))
                .collect();
            if json {
                print_json(&entries)?
            } else {
                let mut out = io::BufWriter::with_capacity(262_144, io::stdout().lock());
                for e in entries {
                    if e.1 & F_DIR != 0 {
                        writeln!(out, "{:>12}  {}", "<carpeta>", e.0)?;
                    } else {
                        writeln!(out, "{:>12}  {}", human_size(e.2), e.0)?;
                    }
                }
                out.flush()?;
            }
        }
        Action::Buscar(boxed) => {
            let BuscarArgs {
                carpeta,
                patron,
                limite,
                exts,
                min_kb,
                max_kb,
                dias,
                solo_local,
            } = *boxed;
            let has_filters = !exts.is_empty()
                || min_kb.is_some()
                || max_kb.is_some()
                || dias.is_some()
                || solo_local;
            if has_filters {
                let modified_after = dias.map(|d| {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|t| t.as_secs() as i64)
                        .unwrap_or(0);
                    now.saturating_sub((d as i64).saturating_mul(86_400))
                });
                let filter = SearchFilter {
                    exts,
                    min_bytes: min_kb.map(|k| k.saturating_mul(1024)),
                    max_bytes: max_kb.map(|k| k.saturating_mul(1024)),
                    modified_after,
                    only_local: solo_local,
                    only_files: false,
                };
                let hits = search_dir_filtered(&carpeta, &patron, limite, filter)?;
                if json {
                    print_json(&hits)?;
                } else {
                    let mut out = io::BufWriter::with_capacity(262_144, io::stdout().lock());
                    for h in hits {
                        writeln!(out, "{:>10}  {}", human_size(h.size), h.path.display())?;
                    }
                    out.flush()?;
                }
            } else {
                let paths = search_dir(&carpeta, &patron, limite)?;
                if json {
                    print_json(&paths)?
                } else {
                    let mut out = io::BufWriter::with_capacity(262_144, io::stdout().lock());
                    for path in paths {
                        writeln!(out, "{}", path.display())?;
                    }
                    out.flush()?;
                }
            }
        }
        Action::Hash { archivo } => {
            if !allow_cloud && is_cloud_only(&archivo) {
                return Err(
                    "Archivo OneDrive solo-nube (CLOUD_ONLY): hash omitido. Usa --incluir-nube para forzar."
                        .into(),
                );
            }
            let hash = sha256_file(&archivo)?;
            if json {
                print_json(&json!({"path":archivo,"sha256":hash}))?
            } else {
                println!("{hash}")
            }
        }
        Action::Paginas { spec, total } => {
            let pages = parse_pages(&spec, total)?;
            if json {
                print_json(&pages)?
            } else {
                println!(
                    "{}",
                    pages
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        Action::Pdf { accion } => match *accion {
            PdfAction::Info { rutas, stdin } => {
                let raw = collect_input_paths(rutas, stdin)?;
                let paths = expand(raw, allow_cloud)?;
                let mut rows = Vec::with_capacity(paths.len());
                for p in &paths {
                    let meta = pdf_info(p)?;
                    if !json {
                        println!(
                            "{}  [{} pág. · {}{}{}]",
                            p.display(),
                            meta.pages,
                            human_size(meta.bytes),
                            meta.title
                                .as_deref()
                                .map(|t| format!(" · «{t}»"))
                                .unwrap_or_default(),
                            if meta.encrypted { " · cifrado" } else { "" }
                        );
                    }
                    rows.push(meta);
                }
                if json {
                    print_json(&rows)?;
                }
            }
            PdfAction::Unir {
                rutas,
                salida,
                stdin,
            } => {
                let raw = collect_input_paths(rutas, stdin)?;
                let paths = expand(raw, allow_cloud)?;
                let res = pdf_merge(&paths, &salida)?;
                if json {
                    print_json(&json!({ "ok": true, "op": "pdf.merge", "result": res }))?;
                } else {
                    println!(
                        "Unidos {} PDF → {}  [{} pág. · {} · {} ms]",
                        paths.len(),
                        res.output.display(),
                        res.pages,
                        human_size(res.bytes),
                        res.elapsed_ms
                    );
                }
            }
            PdfAction::Extraer {
                archivo,
                paginas,
                salida,
            } => {
                let res = pdf_extract(&archivo, &paginas, &salida)?;
                if json {
                    print_json(&json!({ "ok": true, "op": "pdf.extract", "result": res }))?;
                } else {
                    println!(
                        "{} → {}  [{} pág. · {} · {} ms]",
                        archivo.display(),
                        res.output.display(),
                        res.pages,
                        human_size(res.bytes),
                        res.elapsed_ms
                    );
                }
            }
            PdfAction::Rotar {
                archivo,
                grados,
                paginas,
                salida,
            } => {
                let res = pdf_rotate(&archivo, &paginas, grados, &salida)?;
                if json {
                    print_json(&json!({ "ok": true, "op": "pdf.rotate", "result": res }))?;
                } else {
                    println!(
                        "{} → {}  [rotado {}° · {} pág. · {} ms]",
                        archivo.display(),
                        res.output.display(),
                        grados,
                        res.pages,
                        res.elapsed_ms
                    );
                }
            }
            PdfAction::Texto {
                archivo,
                paginas,
                max_chars,
            } => {
                let res = pdf_extract_text_pages(&archivo, &paginas, max_chars)?;
                if json {
                    print_json(&res)?;
                } else {
                    let mut out = io::BufWriter::with_capacity(65_536, io::stdout().lock());
                    for p in &res.pages {
                        writeln!(out, "--- Página {} ---", p.page)?;
                        writeln!(out, "{}", p.text)?;
                    }
                    if res.truncated {
                        writeln!(out, "[texto truncado por --max-chars]")?;
                    }
                    out.flush()?;
                }
            }
            PdfAction::Firmar {
                archivo,
                pagina,
                imagen,
                x,
                y,
                ancho,
                alto,
                salida,
            } => {
                if !allow_cloud && is_cloud_only(&imagen) {
                    return Err(
                        "Imagen de firma solo en la nube (OneDrive CLOUD_ONLY): omitida.".into(),
                    );
                }
                let file = File::open(&imagen)?;
                let dyn_img = decode_oriented(BufReader::new(file))?;
                let rgba = dyn_img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let rect = PdfSignatureRect {
                    x,
                    y,
                    width: ancho,
                    height: alto,
                };
                let res =
                    pdf_add_signature_rgba(&archivo, pagina, rgba.as_raw(), w, h, rect, &salida)?;
                if json {
                    print_json(&json!({ "ok": true, "op": "pdf.sign", "result": res }))?;
                } else {
                    println!(
                        "{} → {}  [firmado pág. {} · {} · {} ms]",
                        archivo.display(),
                        res.output.display(),
                        pagina,
                        human_size(res.bytes),
                        res.elapsed_ms
                    );
                }
            }
        },
        Action::Datos(boxed) => {
            let ConvertFileArgs {
                rutas,
                formato,
                salida,
                reemplazar,
                stdin,
            } = *boxed;
            let start = Instant::now();
            let raw = collect_input_paths(rutas, stdin)?;
            let paths = expand(raw, allow_cloud)?;
            let multi = paths.len() > 1;
            if multi && let Some(dir) = &salida {
                fs::create_dir_all(dir)?;
            }
            let mut ok = true;
            let mut jobs = Vec::with_capacity(paths.len());
            let mut batch = TextBatch::new(&paths, reemplazar);
            for p in &paths {
                match batch.convert_data(p, &formato, salida.as_deref()) {
                    Ok(res) => {
                        if json {
                            jobs.push(json!({
                                "op": "data.convert",
                                "inputs": [p],
                                "target": res.target,
                                "status": "done",
                                "outputs": [res.output],
                                "result": res,
                                "error": Value::Null
                            }));
                        } else {
                            println!(
                                "{} → {}  [{} · {} ms]",
                                p.display(),
                                res.output.display(),
                                size_change(res.input_bytes, res.output_bytes),
                                res.elapsed_ms
                            );
                        }
                    }
                    Err(e) => {
                        ok = false;
                        if json {
                            jobs.push(json!({
                                "op": "data.convert",
                                "inputs": [p],
                                "target": formato,
                                "status": "error",
                                "outputs": [],
                                "error": e.to_string()
                            }));
                        } else {
                            eprintln!("{} · {e}", p.display());
                        }
                    }
                }
            }
            if json {
                print_json(&json!({
                    "ok": ok,
                    "seconds": start.elapsed().as_secs_f64(),
                    "jobs": jobs
                }))?;
            }
            return Ok(ok);
        }
        Action::Doc(boxed) => {
            let ConvertFileArgs {
                rutas,
                formato,
                salida,
                reemplazar,
                stdin,
            } = *boxed;
            let start = Instant::now();
            let raw = collect_input_paths(rutas, stdin)?;
            let paths = expand(raw, allow_cloud)?;
            let multi = paths.len() > 1;
            if multi && let Some(dir) = &salida {
                fs::create_dir_all(dir)?;
            }
            let mut ok = true;
            let mut jobs = Vec::with_capacity(paths.len());
            let mut batch = TextBatch::new(&paths, reemplazar);
            for p in &paths {
                match batch.convert_doc(p, &formato, salida.as_deref()) {
                    Ok(res) => {
                        if json {
                            jobs.push(json!({
                                "op": "doc.convert",
                                "inputs": [p],
                                "target": res.target,
                                "status": "done",
                                "outputs": [res.output],
                                "result": res,
                                "error": Value::Null
                            }));
                        } else {
                            println!(
                                "{} → {}  [{} · {} ms]",
                                p.display(),
                                res.output.display(),
                                size_change(res.input_bytes, res.output_bytes),
                                res.elapsed_ms
                            );
                        }
                    }
                    Err(e) => {
                        ok = false;
                        if json {
                            jobs.push(json!({
                                "op": "doc.convert",
                                "inputs": [p],
                                "target": formato,
                                "status": "error",
                                "outputs": [],
                                "error": e.to_string()
                            }));
                        } else {
                            eprintln!("{} · {e}", p.display());
                        }
                    }
                }
            }
            if json {
                print_json(&json!({
                    "ok": ok,
                    "seconds": start.elapsed().as_secs_f64(),
                    "jobs": jobs
                }))?;
            }
            return Ok(ok);
        }
        Action::Zip { accion } => match *accion {
            ZipAction::Crear {
                rutas,
                salida,
                stdin,
            } => {
                let raw = collect_input_paths(rutas, stdin)?;
                let res = zip_create(&raw, &salida)?;
                if json {
                    print_json(&json!({ "ok": true, "op": "zip.create", "result": res }))?;
                } else {
                    println!(
                        "ZIP creado → {}  [{} archivo(s) · {} · {} ms]",
                        res.output.display(),
                        res.files,
                        size_change(res.input_bytes, res.output_bytes),
                        res.elapsed_ms
                    );
                }
            }
            ZipAction::Extraer { archivo, salida } => {
                let dest = match salida {
                    Some(d) => d,
                    None => {
                        let stem = archivo
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "extraido".to_owned());
                        archivo
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .unwrap_or(Path::new("."))
                            .join(stem)
                    }
                };
                let res = zip_extract(&archivo, &dest)?;
                if json {
                    print_json(&json!({ "ok": true, "op": "zip.extract", "result": res }))?;
                } else {
                    println!(
                        "{} → {}  [{} archivo(s) · {} · {} ms]",
                        archivo.display(),
                        res.output_dir.display(),
                        res.files,
                        human_size(res.bytes),
                        res.elapsed_ms
                    );
                }
            }
        },
        Action::Mapa {
            carpeta,
            profundidad,
            top,
        } => {
            let report = map_folder(&carpeta, profundidad, top)?;
            if json {
                print_json(&report)?;
            } else {
                println!(
                    "{}  [{} archivos · {} carpetas · {} · {} solo-nube · {:.1} ms]",
                    report.root,
                    report.files,
                    report.dirs,
                    report.total_human,
                    report.cloud_only_files,
                    report.elapsed_ms
                );
                for b in &report.by_kind {
                    println!("  {:<10} {:>6} archivos  {:>10}", b.kind, b.count, b.human);
                }
            }
        }
        Action::Duplicados {
            carpeta,
            min_kb,
            limite,
        } => {
            let report = find_duplicates(&carpeta, min_kb.saturating_mul(1024), limite)?;
            if json {
                print_json(&report)?;
            } else {
                println!(
                    "{} grupo(s) duplicado(s) · {} recuperables · {} archivos revisados ({} solo-nube omitidos) · {:.1} ms",
                    report.total_groups,
                    report.total_wasted_human,
                    report.scanned_files,
                    report.skipped_cloud_files,
                    report.elapsed_ms
                );
                for g in &report.groups {
                    println!("  {} ({} × {})", &g.sha256[..12], g.human, g.files.len());
                    for f in &g.files {
                        println!("    {f}");
                    }
                }
            }
        }
        Action::Papelera {
            rutas,
            simular,
            stdin,
        } => {
            let raw = collect_input_paths(rutas, stdin)?;
            let plan = safe_trash(&raw, simular)?;
            if json {
                print_json(&plan)?;
            } else if simular {
                println!(
                    "[SIMULACIÓN] Se enviarían {} elemento(s) ({}) a la Papelera.",
                    plan.count, plan.total_human
                );
            } else {
                println!(
                    "Enviados {} elemento(s) ({}) a la Papelera.",
                    plan.count, plan.total_human
                );
            }
        }
        Action::Mover {
            rutas,
            destino,
            reemplazar,
            simular,
            stdin,
        } => {
            let raw = collect_input_paths(rutas, stdin)?;
            let steps = move_entries(&raw, &destino, reemplazar, simular)?;
            if json {
                print_json(&json!({ "ok": true, "dry_run": simular, "steps": steps }))?;
            } else {
                for s in &steps {
                    let prefix = if s.dry_run { "[SIMULACIÓN] " } else { "" };
                    println!("{prefix}{} → {}", s.from, s.to);
                }
            }
        }
        Action::Renombrar {
            ruta,
            nuevo_nombre,
            simular,
        } => {
            let step = safe_rename(&ruta, &nuevo_nombre, simular)?;
            if json {
                print_json(&json!({ "ok": true, "step": step }))?;
            } else {
                let prefix = if step.dry_run { "[SIMULACIÓN] " } else { "" };
                println!("{prefix}{} → {}", step.from, step.to);
            }
        }
        Action::RenombrarLote {
            rutas,
            plantilla,
            simular,
            stdin,
        } => {
            let raw = collect_input_paths(rutas, stdin)?;
            let paths = expand(raw, allow_cloud)?;
            if simular {
                let plan = batch_rename_plan(&paths, &plantilla);
                if json {
                    print_json(&json!({ "ok": plan.ok, "dry_run": true, "plan": plan }))?;
                } else {
                    for it in &plan.items {
                        if let Some(err) = &it.error {
                            eprintln!("[ERROR] {} → {}: {}", it.old_name, it.new_name, err);
                        } else if it.changed {
                            println!("[SIMULACIÓN] {} → {}", it.old_name, it.new_name);
                        } else {
                            println!("[SIN CAMBIO] {}", it.old_name);
                        }
                    }
                }
                return Ok(plan.ok);
            }
            let res = batch_rename_apply(&paths, &plantilla)?;
            if json {
                print_json(&json!({ "ok": true, "dry_run": false, "result": res }))?;
            } else {
                for (from, to) in &res.renamed {
                    println!("{from} → {to}");
                }
                println!(
                    "Renombrados {} elemento(s){}.",
                    res.count,
                    if res.two_phase { " (en dos fases)" } else { "" }
                );
            }
        }
    }
    Ok(true)
}

fn main() -> ExitCode {
    let wants_json = std::env::args_os().any(|a| a == "--json");
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(err) => {
            if matches!(
                err.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) {
                let _ = err.print();
                return ExitCode::SUCCESS;
            }
            if wants_json {
                let _ = print_json(&json!({
                    "ok": false,
                    "code": 2,
                    "error": err.to_string().trim()
                }));
            } else {
                let _ = err.print();
            }
            return ExitCode::from(2);
        }
    };
    let json = cli.json;
    match run(cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            if json {
                let _ = print_json(&json!({"ok": false, "code": 1, "error": e.to_string()}));
            } else {
                eprintln!("Error · {e}")
            }
            ExitCode::FAILURE
        }
    }
}
