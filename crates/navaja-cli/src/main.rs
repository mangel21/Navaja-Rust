use clap::{Parser, Subcommand, ValueEnum};
use navaja_core::{KINDS, Kind, human_size, kind_of, parse_pages, size_change};
use navaja_fs::{F_DIR, Sort, list_dir, search_dir, sha256_file, sort_entries};
use navaja_image::{Options, TARGETS, convert_batch, parse_background, probe};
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
    Gif,
}
impl From<VideoFormatArg> for OutputFormat {
    fn from(value: VideoFormatArg) -> Self {
        match value {
            VideoFormatArg::Mp4 => OutputFormat::Mp4,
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
        Some(Kind::Audio | Kind::Video) => navaja_media::ffprobe(path)
            .map(|value| value.unwrap_or_else(|| json!({"aviso":"FFprobe no está disponible."}))),
        _ => Ok(json!({})),
    }
    .unwrap_or_else(|e| json!({"error":e.to_string()}));
    Ok(json!({"path":path,"kind":kind,"size":fs::metadata(path)?.len(),"meta":meta}))
}

fn print_json(data: &impl serde::Serialize) -> Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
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
                let targets = if f.kind == Kind::Image { TARGETS } else { &[] };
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
                for e in entries {
                    println!(
                        "{:>12}  {}",
                        if e.1 & F_DIR != 0 {
                            "<carpeta>".to_owned()
                        } else {
                            human_size(e.2)
                        },
                        e.0
                    )
                }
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
                for path in paths {
                    println!("{}", path.display())
                }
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
