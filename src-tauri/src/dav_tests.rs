use super::*;
use std::{
    io::{BufRead, BufReader, Read},
    net::TcpListener,
};

#[test]
fn rejects_bad_paths_and_public_http() {
    for p in [
        "../x.png",
        "/x.png",
        "a/COM1.jpg",
        "a/a:b.gif",
        "x\\a.png",
        "x.js",
    ] {
        let mut m = Entries::new();
        m.insert(
            "A".repeat(64),
            Entry {
                paths: [p.into()].into(),
                ..Default::default()
            },
        );
        assert!(validate(&m).is_err());
    }
    for url in [
        "http://example.com/path",
        "https://user:pw@example.com",
        "https://example.com/?key=123",
    ] {
        assert!(Dav::new(&Input {
            link: url.into(),
            ..Default::default()
        })
        .is_err());
    }
}
#[test]
fn retains_both_under_case_conflict() {
    let entry = |p: &str| Entry {
        paths: [p.into()].into(),
        ..Default::default()
    };
    let a = Entries::from([("A".repeat(64), entry("cat.png"))]);
    let b = Entries::from([("B".repeat(64), entry("CAT.png"))]);
    let u = combine(&a, &b, &Entries::new());
    validate(&u).unwrap();
    assert!(u[&"A".repeat(64)].paths.contains("cat~AAAAAAAA-1.png"));
    assert_eq!(combine(&a, &u, &u), u);
}
#[test]
fn metadata_three_way() {
    let m = |s: &str, fav| {
        Entries::from([(
            "C".repeat(64),
            Entry {
                paths: ["x.png".into()].into(),
                tags: s.into(),
                fav,
            },
        )])
    };
    let u = combine(
        &m("cat new", false),
        &m("cat old cloud", true),
        &m("cat old", true),
    );
    assert_eq!(u, m("cat cloud new", false));
}

// Loopback fixture implements conditional GET/PUT semantics and a transient outage.
fn server() -> String {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/test", socket.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut store = BTreeMap::<String, Vec<u8>>::new();
        let mut rev = 0;
        let mut fail_once = true;
        for conn in socket.incoming().flatten() {
            let mut r = BufReader::new(conn);
            let mut line = String::new();
            if r.read_line(&mut line).is_err() {
                continue;
            }
            let mut fields = line.split_whitespace();
            let method = fields.next().unwrap_or("");
            let path = fields.next().unwrap_or("");
            let mut headers = BTreeMap::new();
            loop {
                let mut s = String::new();
                if r.read_line(&mut s).unwrap_or(0) == 0 || s.trim().is_empty() {
                    break;
                }
                if let Some((k, v)) = s.split_once(':') {
                    headers.insert(k.to_ascii_lowercase(), v.trim().to_owned());
                }
            }
            let mut data = vec![
                0;
                headers
                    .get("content-length")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0)
            ];
            r.read_exact(&mut data).unwrap();
            let etag = format!("\"{rev}\"");
            let mut body = vec![];
            let code = if fail_once {
                fail_once = false;
                503
            } else if !path.starts_with("/test/MemePocket-v1/") {
                400
            } else if method == "MKCOL" {
                201
            } else if method == "GET" {
                if let Some(v) = store.get(path) {
                    body = v.clone();
                    200
                } else {
                    404
                }
            } else if method == "PUT" {
                if headers.get("if-match").is_some_and(|s| s != &etag)
                    || headers.contains_key("if-none-match") && store.contains_key(path)
                {
                    412
                } else {
                    if path.ends_with("/index.json") {
                        rev += 1
                    }
                    store.insert(path.into(), data);
                    201
                }
            } else {
                400
            };
            let mut s = r.into_inner();
            let _=write!(s,"HTTP/1.1 {code} Status\r\nConnection: close\r\nContent-Length: {}\r\nETag: {etag}\r\n\r\n",body.len());
            let _ = s.write_all(&body);
        }
    });
    url
}
#[test]
fn two_libraries_over_http() -> R<()> {
    let a = Input {
        link: server(),
        ..Default::default()
    };
    let dav = Dav::new(&a)?;
    dav.open()?;
    let base = std::env::temp_dir().join(format!("pocket_dav_{}_{}", std::process::id(), now()));
    let run = |id: &str| -> R<Report> {
        let d = base.join(id);
        fs::create_dir_all(&d)?;
        let c = Connection::open(d.join("test.sqlite"))?;
        c.execute_batch("CREATE TABLE IF NOT EXISTS stats(hash TEXT PRIMARY KEY,fav INTEGER,used INTEGER DEFAULT 0);")?;
        let mut items = vec![];
        for e in walkdir::WalkDir::new(&d)
            .into_iter()
            .flatten()
            .filter(|e| supported(e.path()))
        {
            let h = hash(e.path())?;
            let fav = c
                .query_row("SELECT fav FROM stats WHERE hash=?", [&h], |r| r.get(0))
                .optional()?
                .unwrap_or(id == "a");
            items.push(Item {
                path: text(e.path()),
                name: "x".into(),
                tags: read_tags(&d, &h)?,
                hash: h,
                folder: String::new(),
                fav,
                used: 0,
                time: 0,
            })
        }
        let (remote, etag) = dav.read()?;
        sync(
            &dav,
            Library {
                root: text(&d),
                items,
                folders: vec![],
                failed: 0,
            },
            c,
            remote,
            etag,
            |_| {},
        )
    };
    let img = include_bytes!("../icons/icon.png");
    let h = digest(img);
    let folder = base.join("a/心情");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("猫.png"), img)?;
    write_tags(&base.join("a"), &h, "猫 开心")?;
    assert_eq!(run("a")?.uploaded, 1);
    assert_eq!(run("b")?.added, 1);
    assert_eq!(fs::read(base.join("b/心情/猫.png"))?, img);
    assert_eq!(read_tags(&base.join("b"), &h)?, "猫 开心");
    let (old, rev) = dav.read()?;
    assert!(old[&h].fav);
    write_tags(&base.join("b"), &h, "猫 干饭")?;
    assert_eq!(run("b")?.uploaded, 0);
    assert!(dav.put_index(&old, rev.as_deref()).is_err());
    write_tags(&base.join("a"), &h, "猫 开心 贴贴")?;
    run("a")?;
    run("b")?;
    assert_eq!(read_tags(&base.join("b"), &h)?, "干饭 猫 贴贴");
    assert_eq!(run("a")?.added, 0);
    let mut other = img.to_vec();
    other.push(0);
    fs::write(base.join("b/心情/猫.png"), &other)?;
    let r = run("b")?;
    assert_eq!((r.uploaded, r.added), (1, 1));
    assert_eq!(fs::read(base.join("b/心情/猫.png"))?, other);
    assert_eq!(run("a")?.added, 1);
    for id in ["a", "b"] {
        assert_eq!(run(id)?.added, 0);
        assert_eq!(fs::read_dir(base.join(id).join("心情"))?.count(), 2)
    }
    Ok(())
}
