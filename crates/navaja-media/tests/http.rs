use navaja_media::{MediaServer, ffprobe_async};
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

fn request(url: &str, method: &str, extra: &str) -> String {
    String::from_utf8(request_bytes(url, method, extra)).unwrap()
}

fn request_bytes(url: &str, method: &str, extra: &str) -> Vec<u8> {
    let (addr, path) = url
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "{method} /{path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n{extra}\r\n"
    )
    .unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    response
}

#[test]
fn heif_previews_are_png_and_follow_file_versions() {
    let dir = tempfile::tempdir().unwrap();
    let server = MediaServer::start().unwrap();
    // BMP de 1x1 para comprobar la ruta HTTP incluso sin códecs HEVC instalados.
    let bmp = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x01\0\0\0\
        \x01\0\x18\0\0\0\0\0\x04\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xff\0";
    for ext in ["heic", "HEIF"] {
        let path = dir.path().join(format!("foto.{ext}"));
        fs::write(&path, bmp).unwrap();
        let url = server.register(&path).unwrap();
        let bytes = request_bytes(&url, "GET", "");
        let split = bytes.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let headers = String::from_utf8_lossy(&bytes[..split]);
        assert!(headers.starts_with("HTTP/1.1 200"), "{headers}");
        assert!(headers.contains("Content-Type: image/png"));
        assert!(headers.contains("Access-Control-Allow-Origin: *"));
        assert!(bytes[split + 4..].starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(request(&url, "HEAD", "").ends_with("\r\n\r\n"));
        let partial = request_bytes(&url, "GET", "Range: bytes=0-3\r\n");
        assert!(partial.starts_with(b"HTTP/1.1 206"));
        assert!(partial.ends_with(b"\x89PNG"));

        fs::write(&path, b"invalid").unwrap();
        assert!(request(&url, "GET", "").starts_with("HTTP/1.1 422"));
    }
}

#[cfg(windows)]
#[test]
fn real_heic_uses_the_installed_wic_codec() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("muestra.heic");
    fs::write(
        &path,
        include_bytes!("../../navaja-image/tests/fixtures/red.heic"),
    )
    .unwrap();
    let server = MediaServer::start().unwrap();
    let url = server.register(&path).unwrap();
    let bytes = request_bytes(&url, "GET", "");
    match navaja_image::decode_to_png_bytes(&path, 0) {
        Ok(expected) => {
            assert!(bytes.starts_with(b"HTTP/1.1 200"));
            assert!(bytes.ends_with(&expected));
            eprintln!("WIC ha decodificado la muestra HEIC a PNG.");
        }
        Err(e) => {
            eprintln!("Muestra HEIC no disponible en WIC: {e}");
            assert!(e.to_string().contains("HEIF"));
            assert!(bytes.starts_with(b"HTTP/1.1 422"));
        }
    }
}

#[test]
fn http_ranges_and_registration() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("sample.mp4");
    fs::write(&p, b"0123456789").unwrap();
    let server = MediaServer::start().unwrap();
    let url = server.register(&p).unwrap();
    assert!(url.starts_with("http://127.0.0.1:"));
    let r = request(&url, "GET", "Range: bytes=2-5\r\n");
    assert!(r.starts_with("HTTP/1.1 206 Partial Content"));
    assert!(r.contains("Content-Range: bytes 2-5/10"));
    assert!(r.contains("Content-Type: video/mp4"));
    assert!(r.ends_with("\r\n\r\n2345"));
    assert!(request(&url, "GET", "Range: bytes=11-\r\n").contains("416"));
    assert!(request(&url, "GET", "").ends_with("0123456789"));
    assert!(request(&url, "HEAD", "").ends_with("\r\n\r\n"));
    assert!(request(&format!("{url}/../sample.mp4"), "GET", "").contains("404"));
    let mut parts: Vec<_> = url.split('/').collect();
    parts[3] = "incorrecto";
    assert!(request(&parts.join("/"), "GET", "").contains("404"));
}

#[test]
fn local_wav() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("audio.wav");
    let mut wav=b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x04\0\0\0".to_vec();
    wav.extend([128; 4]);
    fs::write(&p, wav).unwrap();
    if let Some(data) = ffprobe_async(p).join().unwrap().unwrap() {
        assert_eq!(data["streams"][0]["sample_rate"], "8000");
    }
}
