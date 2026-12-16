use super::*;
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
};

#[test]
fn sticker_and_thumbnail() -> R<()> {
    let server = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}", server.local_addr()?);
    let dir = std::env::temp_dir().join(format!("telegram-test-{}-{}", std::process::id(), now()));
    fs::create_dir_all(&dir)?;
    let thread = std::thread::spawn(move || {
        for (i, s) in server.incoming().flatten().take(5).enumerate() {
            let mut r = BufReader::new(s);
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let mut size = 0;
            loop {
                let mut header = String::new();
                if r.read_line(&mut header).unwrap() == 0 || header.trim().is_empty() {
                    break;
                }
                if let Some(s) = header.to_lowercase().strip_prefix("content-length:") {
                    size = s.trim().parse().unwrap()
                }
            }
            let mut bytes = vec![0; size];
            r.read_exact(&mut bytes).unwrap();
            let reply = match i {
                0 => {
                    assert!(first.contains("/bot1:test/getStickerSet "));
                    assert_eq!(bytes, b"name=demo");
                    br#"{"ok":true,"result":{"stickers":[{"file_id":"one"},{"is_animated":true,"thumbnail":{"file_id":"two"}},{"is_video":true}]}}"#.to_vec()
                }
                1 | 3 => {
                    assert!(first.contains("/bot1:test/getFile "));
                    assert_eq!(
                        bytes,
                        if i == 1 {
                            b"file_id=one"
                        } else {
                            b"file_id=two"
                        }
                    );
                    br#"{"ok":true,"result":{"file_path":"stickers/test.png"}}"#.to_vec()
                }
                _ => {
                    assert!(first.contains("GET /file/bot1:test/stickers/test.png "));
                    include_bytes!("../icons/icon.png").to_vec()
                }
            };
            let mut conn = r.into_inner();
            write!(
                conn,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                reply.len()
            )
            .unwrap();
            conn.write_all(&reply).unwrap();
        }
    });
    let a = Input {
        link: "https://t.me/addstickers/demo".into(),
        secret: "1:test".into(),
        ..Default::default()
    };
    let result = fetch_stickers(&dir, &a, &url, |_| {})?;
    thread.join().unwrap();
    assert_eq!((result.added, result.skipped, result.failed), (1, 1, 1));
    assert!(result.info.contains("静态预览"));
    Ok(())
}
