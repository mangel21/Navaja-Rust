use navaja_video::{
    AudioConvertOptions, OutputFormat, Preset, ShrinkOptions, TargetLimit, convert_audio_file,
    ffmpeg_available, shrink_video,
};
use std::process::Command;

fn generate_synthetic_clip(out: &std::path::Path, codec: &str) {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let status = cmd
        .args([
            "-hide_banner",
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=60:duration=2",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-c:v",
            codec,
            "-b:v",
            "2500k",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-shortest",
        ])
        .arg(out)
        .status()
        .expect("ffmpeg invocation failed");
    assert!(status.success(), "failed generating synthetic clip");
}

#[test]
fn real_ffmpeg_shrink_mp4_and_gif() {
    if !ffmpeg_available() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("sintetico.mp4");
    generate_synthetic_clip(&src, "libx264");

    let audio_dir = dir.path().join("audio");
    let audio = convert_audio_file(
        &src,
        "flac",
        &AudioConvertOptions {
            output_dir: Some(audio_dir.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(audio.output, audio_dir.join("sintetico.flac"));
    assert!(std::fs::read(audio.output).unwrap().starts_with(b"fLaC"));

    // 1. Remux rápido: el clip sintético (< 1 MB) cabe de sobra en Discord (20 MB).
    let remux_opts = ShrinkOptions {
        target: TargetLimit::Preset(Preset::Discord),
        format: OutputFormat::Mp4,
        use_gpu: false,
        keep_fps: false,
        max_height: None,
        output_dir: Some(dir.path().join("remux")),
        overwrite: true,
    };
    let remux_res = shrink_video(&src, &remux_opts).unwrap();
    assert!(remux_res.fast_remux);
    assert_eq!(remux_res.encoder, "copy");
    assert!(remux_res.output.exists());
    assert!(remux_res.output_bytes <= remux_res.limit_bytes);

    // 2. Recodificación estricta a 0,3 MB (300 KB decimales) forzando ajuste + 60->30 fps.
    let tight_opts = ShrinkOptions {
        target: TargetLimit::CustomMb(0.3),
        format: OutputFormat::Mp4,
        use_gpu: false,
        keep_fps: false,
        max_height: None,
        output_dir: Some(dir.path().join("tight")),
        overwrite: true,
    };
    let tight_res = shrink_video(&src, &tight_opts).unwrap();
    assert!(!tight_res.fast_remux);
    assert_eq!(tight_res.target_fps, Some(30));
    assert!(tight_res.output.exists());
    assert!(
        tight_res.output_bytes <= tight_res.limit_bytes,
        "output {} exceeded limit {}",
        tight_res.output_bytes,
        tight_res.limit_bytes
    );

    // 3. GIF en 2 pasadas con paleta dentro de 2 MB.
    let gif_opts = ShrinkOptions {
        target: TargetLimit::CustomMb(2.0),
        format: OutputFormat::Gif,
        use_gpu: false,
        keep_fps: false,
        max_height: None,
        output_dir: Some(dir.path().join("gif")),
        overwrite: true,
    };
    let gif_res = shrink_video(&src, &gif_opts).unwrap();
    assert_eq!(gif_res.format, OutputFormat::Gif);
    assert_eq!(gif_res.encoder, "gif-2pass");
    assert!(gif_res.output.exists());
    assert!(gif_res.output_bytes <= gif_res.limit_bytes);
}
