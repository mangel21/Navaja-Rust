use navaja_media::{MediaServer, ffprobe_async};
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

fn request(url: &str, method: &str, extra: &str) -> String {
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
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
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
