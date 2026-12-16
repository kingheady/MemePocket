use super::*;
use reqwest::blocking::Client;
use serde_json::Value;
use std::{
    collections::HashSet,
    io::{Read, Write},
    time::Duration,
};
pub const LIMIT: u64 = 32 * 1024 * 1024;
const BATCH: u64 = 1024 * 1024 * 1024;
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Input {
    pub mode: String,
    pub source: String,
    pub link: String,
    pub user: String,
    pub secret: String,
    pub pick: String,
}
#[derive(Default, Serialize)]
pub struct Report {
    pub added: usize,
    pub skipped: usize,
    pub failed: usize,
    pub uploaded: usize,
    pub folder: String,
    pub info: String,
}
pub fn progress(app: &AppHandle, note: String) {
    let _ = app.emit("transfer-progress", note);
}
pub fn client() -> R<Client> {
    Ok(Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()?)
}
pub fn bounded(r: impl Read, max: u64) -> R<Vec<u8>> {
    let mut data = Vec::new();
    r.take(max + 1)
        .read_to_end(&mut data)
        .map_err(|_| "读取数据失败")?;
    if data.len() as u64 > max {
        return Err("超出单文件大小限制".into());
    }
    Ok(data)
}
pub fn digest(b: &[u8]) -> String {
    format!("{:X}", Sha256::digest(b))
}
pub fn kind(b: &[u8]) -> R<&'static str> {
    let k = signature::detect(b).ok_or("无法识别图片格式")?;
    let (w, h) = image::ImageReader::new(io::Cursor::new(b))
        .with_guessed_format()?
        .into_dimensions()?;
    if w == 0 || h == 0 || w as u64 * h as u64 > 48_000_000 {
        return Err("图片尺寸超限".into());
    }
    Ok(k)
}
pub fn component(s: &str) -> bool {
    let base = s.split('.').next().unwrap_or("").trim().to_uppercase();
    !s.is_empty()
        && s.encode_utf16().count() <= 180
        && !s.starts_with('.')
        && !s.ends_with(['.', ' '])
        && !s.contains(['\\', '/', ':', '?', '*', '"', '<', '>', '|'])
        && !s.chars().any(char::is_control)
        && !matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !((base.starts_with("COM") || base.starts_with("LPT"))
            && base.chars().count() == 4
            && base.ends_with([
                '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³',
            ]))
}
pub fn directory(root: &Path, relative: &str) -> R<PathBuf> {
    let mut dir = root.to_owned();
    if !relative.is_empty() {
        for s in relative.split('/') {
            if !component(s) {
                return Err("文件夹名称无效".into());
            }
            dir.push(s);
            if !dir.try_exists()? {
                fs::create_dir(&dir)?
            }
            inside(root, &dir)?;
            if !dir.is_dir() {
                return Err("文件夹与现有文件重名".into());
            }
        }
    }
    Ok(dir)
}
pub fn save(root: &Path, folder: &str, name: &str, b: &[u8]) -> R<bool> {
    if !component(name) || !supported(Path::new(name)) {
        return Err("图片名称无效".into());
    }
    let dir = directory(root, folder)?;
    let dest = dir.join(name);
    let mut f = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            inside(root, &dest)?;
            if hash(&dest)? == digest(b) {
                return Ok(false);
            }
            return Err("同名文件内容已变化，原图未覆盖".into());
        }
        Err(e) => return Err(e.into()),
    };
    if let Err(e) = f.write_all(b).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = fs::remove_file(&dest);
        return Err(e.into());
    }
    Ok(true)
}
struct Batch<'a> {
    root: &'a Path,
    seen: HashSet<String>,
    report: Report,
    bytes: u64,
}
impl<'a> Batch<'a> {
    fn new(root: &'a Path, folder: String) -> R<Self> {
        let target = directory(root, &folder)?;
        let seen = fs::read_dir(target)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| supported(p) && p.is_file() && inside(root, p).is_ok())
            .filter_map(|p| hash(&p).ok())
            .collect();
        Ok(Self {
            root,
            seen,
            report: Report {
                folder,
                ..Default::default()
            },
            bytes: 0,
        })
    }
    fn add(&mut self, name: &str, data: Vec<u8>) -> R<()> {
        self.bytes += data.len() as u64;
        if self.bytes > BATCH {
            return Err("单次处理上限 1 GiB".into());
        }
        let Ok(ext) = kind(&data) else {
            self.report.failed += 1;
            return Ok(());
        };
        let h = digest(&data);
        if self.seen.contains(&h) {
            self.report.skipped += 1;
            return Ok(());
        }
        let stem = Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("表情");
        let stem = if component(stem) {
            stem.chars().take(42).collect::<String>()
        } else {
            "表情".into()
        };
        let out = format!("{stem}-{}.{ext}", &h[..12]);
        if save(self.root, &self.report.folder, &out, &data)? {
            self.report.added += 1
        } else {
            self.report.skipped += 1
        }
        self.seen.insert(h);
        Ok(())
    }
    fn file(&mut self, name: &str, len: u64, r: impl Read) -> R<()> {
        if len > LIMIT {
            self.report.failed += 1;
            return Ok(());
        }
        match bounded(r, LIMIT) {
            Ok(b) => self.add(name, b),
            Err(_) => {
                self.report.failed += 1;
                Ok(())
            }
        }
    }
    fn archive(&mut self, r: impl Read + io::Seek) -> R<()> {
        let mut z = zip::ZipArchive::new(r)?;
        if z.len() > 10000 {
            return Err("压缩包条目过多，请分批导入".into());
        }
        let mut size = 0u64;
        for n in 0..z.len() {
            let Ok(f) = z.by_index(n) else {
                self.report.failed += 1;
                continue;
            };
            if f.is_dir() {
                continue;
            }
            let Some(p) = f.enclosed_name() else {
                self.report.failed += 1;
                continue;
            };
            if matches!(
                ext(&p).as_str(),
                "db" | "sqlite" | "sqlite3" | "wal" | "shm" | "log" | "db-wal" | "db-shm"
            ) {
                continue;
            }
            if f.is_symlink() || f.size() > LIMIT {
                self.report.failed += 1;
                continue;
            }
            size = size.saturating_add(f.size());
            if size > BATCH {
                return Err("解压量超过 1 GiB，已停止".into());
            }
            self.file(&text(&p), f.size(), f)?;
        }
        Ok(())
    }
    fn tree(&mut self, path: &Path, app: &AppHandle) -> R<()> {
        let source = path.canonicalize()?;
        let root = self.root.canonicalize()?;
        if root == source || root.starts_with(&source) {
            return Err("请单独选择表情导出文件夹，不能包含当前图库".into());
        }
        for (n, e) in walkdir::WalkDir::new(path)
            .max_depth(12)
            .into_iter()
            .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .enumerate()
        {
            if n > 10000 {
                return Err("条目超过 1 万，请缩小导入范围".into());
            }
            if n % 50 == 0 {
                progress(app, format!("已扫描 {n} 项，新增 {} 张", self.report.added))
            }
            let Ok(e) = e else {
                self.report.failed += 1;
                continue;
            };
            if !e.file_type().is_file() {
                continue;
            }
            let p = e.path();
            if matches!(
                ext(p).as_str(),
                "db" | "sqlite" | "sqlite3" | "wal" | "shm" | "log" | "db-wal" | "db-shm"
            ) {
                continue;
            }
            if inside(path, p).is_err() {
                self.report.failed += 1;
                continue;
            }
            let Ok(file) = fs::File::open(p) else {
                self.report.failed += 1;
                continue;
            };
            self.file(&text(p), file.metadata()?.len(), file)?;
        }
        Ok(())
    }
}
fn pack(s: &str) -> R<&str> {
    let s = s.trim().trim_end_matches('/');
    let s = s.strip_prefix("https://").unwrap_or(s);
    let s = s
        .strip_prefix("t.me/addstickers/")
        .or_else(|| s.strip_prefix("t.me/addemoji/"))
        .unwrap_or(s);
    if s.is_empty() || s.len() > 128 || !s.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'_') {
        return Err("请输入 t.me/addstickers/…、t.me/addemoji/… 或贴纸包短名".into());
    }
    Ok(s)
}
fn telegram(app: &AppHandle, root: &Path, a: &Input) -> R<Report> {
    fetch_stickers(root, a, "https://api.telegram.org", |s| progress(app, s))
}
fn fetch_stickers(root: &Path, a: &Input, host: &str, notify: impl Fn(String)) -> R<Report> {
    let name = pack(&a.link)?;
    let token = a.secret.trim();
    if !token.contains(':')
        || !token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b":_-".contains(&c))
    {
        return Err("请填写有效的 Telegram Bot Token".into());
    }
    let http = client()?;
    let call = |method: &str, key: &str, val: &str| -> R<Value> {
        let r = http
            .post(format!("{host}/bot{token}/{method}"))
            .form(&[(key, val)])
            .send()
            .map_err(|_| "Telegram 连接失败，请检查网络")?;
        if !r.status().is_success() {
            return Err(format!("Telegram 返回 {}，请检查令牌和包名", r.status()).into());
        }
        let mut j: Value = serde_json::from_slice(&bounded(r, 4 * 1024 * 1024)?)?;
        if j["ok"] != true {
            return Err("Telegram 未返回贴纸包".into());
        }
        Ok(j["result"].take())
    };
    let set = call("getStickerSet", "name", name)?;
    let stickers = set["stickers"].as_array().ok_or("没有贴纸")?;
    let mut batch = Batch::new(root, format!("Telegram/{name}"))?;
    let mut thumbs = 0;
    for (i, s) in stickers.iter().enumerate() {
        notify(format!("Telegram · {} / {}", i + 1, stickers.len()));
        let animated = s["is_animated"] == true || s["is_video"] == true;
        let item = if animated { &s["thumbnail"] } else { s };
        let Some(id) = item["file_id"].as_str() else {
            batch.report.failed += 1;
            continue;
        };
        let res = (|| -> R<Vec<u8>> {
            let obj = call("getFile", "file_id", id)?;
            let path = obj["file_path"].as_str().ok_or("文件不可用")?;
            if path.contains("..")
                || !path
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/_.-".contains(&c))
            {
                return Err("无效的 Telegram 文件路径".into());
            }
            let reply = http
                .get(format!("{host}/file/bot{token}/{path}"))
                .send()
                .map_err(|_| "下载中断")?;
            if !reply.status().is_success() {
                return Err("下载失败".into());
            }
            bounded(reply, LIMIT)
        })();
        match res {
            Ok(b) => {
                if animated {
                    thumbs += 1
                }
                batch.add(
                    &format!("{}-{}", s["emoji"].as_str().unwrap_or("贴纸"), i + 1),
                    b,
                )?
            }
            Err(_) => batch.report.failed += 1,
        }
    }
    if thumbs > 0 {
        batch.report.info = format!("其中 {thumbs} 张动态贴纸按静态预览图处理")
    }
    Ok(batch.report)
}

fn options(app: &AppHandle, source: &str) -> R<Vec<String>> {
    #[cfg(feature = "smoke")]
    let d = smoke::root().join("docs");
    #[cfg(not(feature = "smoke"))]
    let d = app.path().document_dir()?;
    let paths: &[(&str, &[&str])] = match source {
        "QQ" => &[(
            "Tencent Files",
            &[
                "CustomFace",
                "Image/CustomFace",
                "nt_qq/nt_data/Emoji/emoji-recv",
                "nt_qq/nt_data/Emoji/marketface",
                "nt_qq/nt_data/Emoji/emoji-custom",
            ],
        )],
        "微信" => &[
            (
                "WeChat Files",
                &[
                    "FileStorage/CustomEmotion",
                    "FileStorage/CustomEmotions",
                    "CustomEmotions",
                ],
            ),
            (
                "xwechat_files",
                &["cache/emoji", "msg/emoji", "business/emoticon"],
            ),
        ],
        "Telegram" => &[],
        _ => return Err("来源无效".into()),
    };
    let mut out = vec![];
    for (parent, names) in paths {
        if let Ok(entries) = fs::read_dir(d.join(parent)) {
            for entry in entries.flatten() {
                for name in *names {
                    let p = entry.path().join(name);
                    if p.is_dir() {
                        out.push(text(&p))
                    }
                }
            }
        }
    }
    let c = db(app)?;
    c.execute(
        "CREATE TABLE IF NOT EXISTS imports(source TEXT PRIMARY KEY,path TEXT)",
        [],
    )?;
    if let Some(p) = c
        .query_row("SELECT path FROM imports WHERE source=?", [source], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
    {
        if Path::new(&p).is_dir() {
            out.retain(|v| v != &p);
            out.insert(0, p)
        }
    }
    Ok(out)
}
#[tauri::command]
pub fn sources(app: AppHandle, source: String) -> Result<Vec<String>, String> {
    options(&app, &source).map_err(|e| e.to_string())
}
fn execute(app: &AppHandle, a: Input) -> R<Option<Report>> {
    let _lock = LOCK.lock().map_err(|_| "图库繁忙")?;
    let c = db(app)?;
    let root = current(&c, app)?;
    if !root.is_dir() {
        return Err("图库离线，请切换到可用目录".into());
    }
    if a.mode == "dav" || a.mode == "probe" {
        return dav::run(app, &a).map(Some);
    }
    if a.mode == "telegram" {
        return telegram(app, &root, &a).map(Some);
    }
    let paths = options(app, &a.source)?;
    let p = match a.mode.as_str() {
        "zip" => rfd::FileDialog::new()
            .add_filter("ZIP", &["zip"])
            .pick_file(),
        "folder" => rfd::FileDialog::new()
            .set_title("选择只包含表情的导出文件夹")
            .pick_folder(),
        "quick" if paths.contains(&a.pick) => Some(PathBuf::from(&a.pick)),
        _ => return Err("来源已失效，请重新选择".into()),
    };
    let Some(p) = p else { return Ok(None) };
    let mut batch = Batch::new(&root, a.source.clone())?;
    if a.mode == "zip" {
        batch.archive(fs::File::open(p)?)?
    } else {
        batch.tree(&p, app)?;
        if batch.report.added + batch.report.skipped > 0 {
            c.execute(
                "INSERT OR REPLACE INTO imports VALUES(?,?)",
                params![a.source, text(&p)],
            )?;
        }
    }
    if batch.report.added + batch.report.skipped == 0 {
        batch.report.info = "未找到可读图片。请选已导出的原图目录，加密缓存无法导入。".into()
    }
    Ok(Some(batch.report))
}
#[tauri::command]
pub async fn transfer(app: AppHandle, a: Input) -> Result<Option<Report>, String> {
    tauri::async_runtime::spawn_blocking(move || execute(&app, a).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links() {
        assert_eq!(pack("https://t.me/addstickers/Cat_99").unwrap(), "Cat_99");
        assert_eq!(pack("t.me/addemoji/Cat").unwrap(), "Cat");
        assert!(pack("https://example.org/addstickers/x").is_err());
        assert!(pack("../../x").is_err())
    }
    #[test]
    fn paths() {
        for s in [
            "..",
            "NUL.png",
            "COM2",
            "a\\b",
            "a/b",
            "file:stream",
            "bad. ",
            ".memepocket",
            "C:",
        ] {
            assert!(!component(s))
        }
        assert!(component("表情.png"))
    }
    #[test]
    fn export_zip() {
        let dir = std::env::temp_dir().join(format!("pocket_zip_{}_{}", std::process::id(), now()));
        fs::create_dir_all(&dir).unwrap();
        let mut w = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        for name in ["x/无后缀", "y.dat", "../escape.png"] {
            w.start_file(name, opts).unwrap();
            w.write_all(include_bytes!("../icons/icon.png")).unwrap();
        }
        w.start_file("密文", opts).unwrap();
        w.write_all(b"not image").unwrap();
        let mut b = Batch::new(&dir, "微信".into()).unwrap();
        b.archive(w.finish().unwrap()).unwrap();
        assert_eq!(
            (b.report.added, b.report.skipped, b.report.failed),
            (1, 1, 2)
        );
        assert!(!dir.join("escape.png").exists());
    }
}

#[path = "favorites.rs"]
pub mod favorites;
#[cfg(test)]
#[path = "telegram_tests.rs"]
mod telegram_tests;
