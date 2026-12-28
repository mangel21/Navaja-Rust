use clap::{Parser, Subcommand, ValueEnum};
use navaja_convert::{
    DATA_TARGETS, DOC_TARGETS, convert_data_file, convert_doc_file, describe_table, zip_create,
    zip_extract,
};
use navaja_core::{KINDS, Kind, ext_of, human_size, kind_of, parse_pages, size_change};
use navaja_fs::{
    F_DIR, Sort, find_duplicates, list_dir, map_folder, move_entries, safe_rename, safe_trash,
    search_dir, sha256_file, sort_entries,
};
use navaja_image::{Options, TARGETS, convert_batch, parse_background, probe};
use navaja_pdf::{pdf_extract, pdf_info, pdf_merge, pdf_rotate};
use navaja_video::{
    OutputFormat, Preset, ShrinkOptions, TargetLimit, copy_files_to_clipboard, shrink_batch,
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(
    name = "navaja",
    version,
    about = "Explora archivos y convierte imágenes en local"
)]
struct Cli {
    /// Escribe el resultado en JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Action,
}
#[derive(ValueEnum, Clone, Copy)]
enum Order {
    Nombre,
    Tamano,
    Fecha,
}

#[derive(ValueEnum, Clone, Copy)]
enum VideoPresetArg {
    Discord,
    Nitro,
    Whatsapp,
    #[value(name = "whatsapp-ligero")]
    WhatsappLigero,
    Messenger,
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

#[derive(Subcommand)]
enum Action {
    /// Muestra familias y formatos de salida
    Formatos { familia: Option<String> },
    /// Consulta tamaños y metadatos
    Info {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
    },
    /// Convierte imágenes en paralelo
    Convertir {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        #[arg(short = 'a', long = "a")]
        formato: String,
        #[arg(short = 'o', long = "salida")]
        carpeta: Option<PathBuf>,
        /// Calidad JPEG
        #[arg(long,default_value_t=85,value_parser=clap::value_parser!(u8).range(1..=100))]
        calidad: u8,
        /// Limita el lado mayor en píxeles (0 conserva el tamaño)
        #[arg(long, default_value_t = 0)]
        max_lado: u32,
        #[arg(long,default_value="#ffffff",value_parser=parse_background)]
        fondo: [u8; 3],
        /// Permite sustituir salidas existentes, protegiendo todas las entradas
        #[arg(long)]
        reemplazar: bool,
    },
    /// Encoge vídeos para ajustarlos a un límite estricto en MB (MP4 o GIF)
    Encoger {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        /// Preset de destino (por defecto: discord = 20 MB)
        #[arg(long, value_enum, conflicts_with = "mb")]
        preset: Option<VideoPresetArg>,
        /// Límite personalizado en MB decimales (1 MB = 1 000 000 B)
        #[arg(long, value_parser = parse_mb)]
        mb: Option<f64>,
        /// Formato de salida
        #[arg(long, value_enum, default_value = "mp4")]
        formato: VideoFormatArg,
        /// Desactiva la codificación por GPU (fuerza libx264)
        #[arg(long)]
        sin_gpu: bool,
        /// Conserva los fotogramas por segundo originales (>35 fps)
        #[arg(long)]
        mantener_fps: bool,
        /// Copia las salidas al portapapeles de Windows (CF_HDROP)
        #[arg(long)]
        copiar: bool,
        #[arg(short = 'o', long = "salida")]
        carpeta: Option<PathBuf>,
        /// Permite sustituir salidas existentes, protegiendo todas las entradas
        #[arg(long)]
        reemplazar: bool,
    },
    /// Lista una carpeta con las subcarpetas primero
    Ls {
        carpeta: PathBuf,
        #[arg(long, value_enum, default_value = "nombre")]
        orden: Order,
    },
    /// Busca por nombre, con comodines * y ?
    Buscar {
        carpeta: PathBuf,
        patron: String,
        #[arg(long, default_value_t = 500)]
        limite: usize,
    },
    /// Calcula SHA-256
    Hash { archivo: PathBuf },
    /// Interpreta páginas de PDF y devuelve índices desde cero
    Paginas {
        #[arg(allow_hyphen_values = true)]
        spec: String,
        total: usize,
    },
    /// Operaciones nativas sobre archivos PDF (info, unir, extraer, rotar)
    Pdf {
        #[command(subcommand)]
        accion: PdfAction,
    },
    /// Convierte datos tabulares en Rust puro (CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML)
    Datos {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        /// Formato de salida: csv, json, tsv, md, html
        #[arg(short = 'a', long = "a")]
        formato: String,
        /// Archivo o carpeta de salida
        #[arg(short = 'o', long = "salida")]
        salida: Option<PathBuf>,
        /// Permite sustituir salidas existentes
        #[arg(long)]
        reemplazar: bool,
    },
    /// Convierte documentos de texto en Rust puro (Markdown → HTML, HTML → MD/TXT)
    Doc {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        /// Formato de salida: html, md, txt
        #[arg(short = 'a', long = "a")]
        formato: String,
        /// Archivo o carpeta de salida
        #[arg(short = 'o', long = "salida")]
        salida: Option<PathBuf>,
        /// Permite sustituir salidas existentes
        #[arg(long)]
        reemplazar: bool,
    },
    /// Crea y extrae archivos ZIP en Rust puro (con protección zip-slip)
    Zip {
        #[command(subcommand)]
        accion: ZipAction,
    },
    /// Radiografía rápida de una carpeta (familias, top pesados y OneDrive solo-nube)
    Mapa {
        carpeta: PathBuf,
        /// Profundidad máxima de subcarpetas (omitir = completa)
        #[arg(long)]
        profundidad: Option<usize>,
        /// Número de archivos y carpetas más pesados a listar
        #[arg(long, default_value_t = 15)]
        top: usize,
    },
    /// Detecta archivos duplicados exactos (tamaño -> hash 4 KB -> SHA-256 paralelo)
    Duplicados {
        carpeta: PathBuf,
        /// Tamaño mínimo en KB (por defecto 1 KB)
        #[arg(long = "min-kb", default_value_t = 1)]
        min_kb: u64,
        /// Máximo de grupos de duplicados a devolver
        #[arg(long, default_value_t = 200)]
        limite: usize,
    },
    /// Envía archivos o carpetas a la Papelera de Windows (reversible)
    Papelera {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        /// Muestra el plan sin enviar nada a la Papelera
        #[arg(long)]
        simular: bool,
    },
    /// Mueve archivos a una carpeta protegiendo colisiones (admite --simular)
    Mover {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        #[arg(short = 'd', long = "destino")]
        destino: PathBuf,
        /// Permite sobrescribir archivos existentes en destino
        #[arg(long)]
        reemplazar: bool,
        /// Muestra el plan sin mover ningún archivo
        #[arg(long)]
        simular: bool,
    },
    /// Renombra un archivo o carpeta de forma segura (admite --simular)
    Renombrar {
        ruta: PathBuf,
        nuevo_nombre: String,
        /// Muestra el plan sin renombrar nada
        #[arg(long)]
        simular: bool,
    },
}

#[derive(Subcommand)]
enum PdfAction {
    /// Muestra páginas, tamaño y metadatos de uno o más PDF
    Info {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
    },
    /// Une varios archivos PDF en uno solo
    Unir {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        #[arg(short = 'o', long = "salida")]
        salida: PathBuf,
    },
    /// Extrae páginas concretas (ej. "1-3, 5, 8-") a un nuevo PDF
    Extraer {
        archivo: PathBuf,
        #[arg(long = "paginas", allow_hyphen_values = true)]
        paginas: String,
        #[arg(short = 'o', long = "salida")]
        salida: PathBuf,
    },
    /// Rota las páginas indicadas 90, 180 o 270 grados
    Rotar {
        archivo: PathBuf,
        #[arg(long = "grados")]
        grados: i64,
        #[arg(long = "paginas", default_value = "todas", allow_hyphen_values = true)]
        paginas: String,
        #[arg(short = 'o', long = "salida")]
        salida: PathBuf,
    },
}

#[derive(Subcommand)]
enum ZipAction {
    /// Comprime archivos o carpetas en un archivo ZIP (omite OneDrive CLOUD_ONLY)
    Crear {
        #[arg(required = true)]
        rutas: Vec<PathBuf>,
        #[arg(short = 'o', long = "salida")]
        salida: PathBuf,
    },
    /// Extrae un archivo ZIP con protección estricta contra zip-slip
    Extraer {
        archivo: PathBuf,
        #[arg(short = 'o', long = "salida")]
        salida: Option<PathBuf>,
    },
}

fn expand(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut seen = HashSet::new();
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
        return Err("No se encontraron archivos.".into());
    }
    Ok(files)
}

fn info(path: &Path) -> Result<Value> {
    let kind = kind_of(path);
    let meta = match kind {
        Some(Kind::Image) => probe(path).map(|p| json!(p)),
        Some(Kind::Pdf) => pdf_info(path).map(|p| json!(p)),
        Some(Kind::Data) if matches!(ext_of(path).as_str(), "csv" | "tsv" | "json") => {
            describe_table(path).map(|t| json!(t))
        }
        Some(Kind::Audio | Kind::Video) => navaja_media::ffprobe(path)
            .map(|value| value.unwrap_or_else(|| json!({"aviso":"FFprobe no está disponible."}))),
        _ => Ok(json!({})),
    }
    .unwrap_or_else(|e| json!({"error":e.to_string()}));
    Ok(json!({"path":path,"kind":kind,"size":fs::metadata(path)?.len(),"meta":meta}))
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
                let targets = match f.kind {
                    Kind::Image => TARGETS,
                    Kind::Data => DATA_TARGETS,
                    Kind::Document => DOC_TARGETS,
                    _ => &[],
                };
                if json {
                    rows.push(
                        json!({"kind":f.kind,"label":f.label,"exts":f.exts,"targets":targets}),
                    );
                } else {
                    println!("{}  ({})  {}", f.id, f.label, f.exts.join(" "));
                    if !targets.is_empty() {
                        println!("  image.convert → {}", targets.join(" "))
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
        Action::Info { rutas } => {
            let mut rows = Vec::new();
            for p in expand(rutas)? {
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
        Action::Convertir {
            rutas,
            formato,
            carpeta,
            calidad,
            max_lado,
            fondo,
            reemplazar,
        } => {
            let start = Instant::now();
            let paths = expand(rutas)?;
            let opts = Options {
                quality: calidad,
                max_side: max_lado,
                background: fondo,
                output_dir: carpeta,
                overwrite: reemplazar,
            };
            let results = convert_batch(&paths, &formato, &opts)?;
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
        Action::Encoger {
            rutas,
            preset,
            mb,
            formato,
            sin_gpu,
            mantener_fps,
            copiar,
            carpeta,
            reemplazar,
        } => {
            let start = Instant::now();
            let paths = expand(rutas)?;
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
        Action::Ls { carpeta, orden } => {
            let mut entries = list_dir(&carpeta)?;
            sort_entries(
                &mut entries,
                match orden {
                    Order::Nombre => Sort::Name,
                    Order::Tamano => Sort::Size,
                    Order::Fecha => Sort::Date,
                },
            );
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
        Action::Buscar {
            carpeta,
            patron,
            limite,
        } => {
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
        Action::Hash { archivo } => {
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
        Action::Pdf { accion } => match accion {
            PdfAction::Info { rutas } => {
                let paths = expand(rutas)?;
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
            PdfAction::Unir { rutas, salida } => {
                let paths = expand(rutas)?;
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
        },
        Action::Datos {
            rutas,
            formato,
            salida,
            reemplazar,
        } => {
            let start = Instant::now();
            let paths = expand(rutas)?;
            let multi = paths.len() > 1;
            if multi && let Some(dir) = &salida {
                fs::create_dir_all(dir)?;
            }
            let mut ok = true;
            let mut jobs = Vec::with_capacity(paths.len());
            for p in &paths {
                let target_out = if multi {
                    salida.as_deref()
                } else {
                    salida.as_deref()
                };
                match convert_data_file(p, &formato, target_out, reemplazar) {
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
        Action::Doc {
            rutas,
            formato,
            salida,
            reemplazar,
        } => {
            let start = Instant::now();
            let paths = expand(rutas)?;
            let multi = paths.len() > 1;
            if multi && let Some(dir) = &salida {
                fs::create_dir_all(dir)?;
            }
            let mut ok = true;
            let mut jobs = Vec::with_capacity(paths.len());
            for p in &paths {
                match convert_doc_file(p, &formato, salida.as_deref(), reemplazar) {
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
        Action::Zip { accion } => match accion {
            ZipAction::Crear { rutas, salida } => {
                let res = zip_create(&rutas, &salida)?;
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
        Action::Papelera { rutas, simular } => {
            let plan = safe_trash(&rutas, simular)?;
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
        } => {
            let steps = move_entries(&rutas, &destino, reemplazar, simular)?;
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
    }
    Ok(true)
}
fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    match run(cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            if json {
                let _ = print_json(&json!({"ok":false,"error":e.to_string()}));
            } else {
                eprintln!("Error · {e}")
            }
            ExitCode::FAILURE
        }
    }
}
