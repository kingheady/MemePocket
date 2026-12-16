//! Local-only client import. The app never sends anything back to the source.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::BTreeMap;
use std::sync::LazyLock;
#[derive(Serialize)]
pub struct Account {
    key: String,
    label: String,
    scope: String,
}
#[derive(Serialize)]
pub struct Candidate {
    id: String,
    format: String,
    known: bool,
}
#[derive(Serialize, Default)]
pub struct List {
    items: Vec<Candidate>,
    unreadable: usize,
    repeated: usize,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Job {
    mode: String,
    source: String,
    key: String,
    files: Vec<String>,
    images: Vec<String>,
    ids: Vec<String>,
}
enum Origin {
    Disk(PathBuf),
    Memory(Vec<u8>),
}
struct Session {
    source: String,
    root: PathBuf,
    items: BTreeMap<String, Origin>,
}
static SESSION: LazyLock<Mutex<Option<Session>>> = LazyLock::new(|| Mutex::new(None));
fn check(s: &str) -> R<()> {
    if !matches!(s, "QQ" | "微信") {
        return Err("未知客户端".into());
    }
    Ok(())
}
fn masks(s: &str) -> String {
    let chars: Vec<_> = s.chars().collect();
    if chars.len() < 6 {
        return format!(
            "***{}",
            chars.iter().rev().take(2).rev().collect::<String>()
        );
    }
    format!(
        "{}***{}",
        chars.iter().take(2).collect::<String>(),
        chars.iter().rev().take(3).rev().collect::<String>()
    )
}
// Limit discovery to the usual account parent directories on fixed local drives.
#[cfg(not(feature = "smoke"))]
fn fixed_drives() -> Vec<PathBuf> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(path: *const u16) -> u32;
    }
    (b'A'..=b'Z')
        .filter_map(|d| {
            let name = format!("{}:\\", d as char);
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            if unsafe { GetDriveTypeW(wide.as_ptr()) } == 3 {
                Some(PathBuf::from(name))
            } else {
                None
            }
        })
        .collect()
}
fn qq_roots(drives: &[PathBuf]) -> Vec<PathBuf> {
    let mut parents = vec![];
    for drive in drives {
        parents.push(drive.join("Tencent Files"));
        if let Ok(entries) = fs::read_dir(drive) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if !(name.contains("qq") || name.contains("tencent") || name.contains("腾讯"))
                    || name == "tencent files"
                {
                    continue;
                }
                if !e.file_type().is_ok_and(|v| v.is_dir()) {
                    continue;
                }
                parents.push(e.path().join("Tencent Files"));
            }
        }
    }
    parents.into_iter().filter(|p| p.is_dir()).collect()
}
fn roots(app: &AppHandle, source: &str) -> R<Vec<(Account, Vec<PathBuf>)>> {
    check(source)?;
    #[cfg(feature = "smoke")]
    let docs = smoke::root().join("docs");
    #[cfg(not(feature = "smoke"))]
    let docs = app.path().document_dir()?;
    let mut out = vec![];
    let mut parents = if source == "QQ" {
        vec![docs.join("Tencent Files")]
    } else {
        vec![docs.join("WeChat Files"), docs.join("xwechat_files")]
    };
    #[cfg(not(feature = "smoke"))]
    if source == "QQ" {
        parents.extend(qq_roots(&fixed_drives()));
    }
    #[cfg(feature = "smoke")]
    if source == "QQ" {
        parents.extend(qq_roots(&[smoke::root().join("drive")]));
    }
    let mut seen = HashSet::new();
    for parent in parents {
        if let Ok(entries) = fs::read_dir(&parent) {
            for d in entries.flatten() {
                let id = d.file_name().to_string_lossy().into_owned();
                if !d.path().is_dir()
                    || d.file_type()?.is_symlink()
                    || id.starts_with('.')
                    || id == "all_users"
                    || (source == "QQ" && !id.bytes().all(|b| b.is_ascii_digit()))
                {
                    continue;
                }
                let Ok(canonical) = d.path().canonicalize() else {
                    continue;
                };
                if !seen.insert(canonical) {
                    continue;
                }
                let paths = account_paths(&d.path(), source);
                if paths.is_empty() && source == "微信" && !id.starts_with("wxid_") {
                    continue;
                }
                let scope = if paths.is_empty() {
                    "未找到表情目录"
                } else if source == "QQ" && paths.iter().any(|p| p.ends_with("personal_emoji/Ori"))
                {
                    "QQ 个人表情原图"
                } else if parent.ends_with("xwechat_files") {
                    "本地表情缓存"
                } else {
                    "自定义表情"
                };
                out.push((
                    Account {
                        key: digest(text(&d.path()).as_bytes()),
                        label: format!("{source} · {}", masks(&id)),
                        scope: scope.into(),
                    },
                    paths,
                ))
            }
        }
    }
    let c = db(app)?;
    c.execute(
        "CREATE TABLE IF NOT EXISTS client_locations(source TEXT PRIMARY KEY,path TEXT)",
        [],
    )?;
    if let Some(s) = c
        .query_row(
            "SELECT path FROM client_locations WHERE source=?",
            [source],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        let p = PathBuf::from(&s);
        let key = digest(s.as_bytes());
        if p.is_dir() && !out.iter().any(|(a, _)| a.key == key) {
            let paths = account_paths(&p, source);
            if !paths.is_empty() {
                out.push((
                    Account {
                        key,
                        label: format!("{source} · 自选账号"),
                        scope: "自选表情目录".into(),
                    },
                    paths,
                ))
            }
        }
    }
    out.sort_by_key(|(a, p)| (p.is_empty(), !a.scope.contains("原图"), a.label.clone()));
    Ok(out)
}
fn account_paths(p: &Path, source: &str) -> Vec<PathBuf> {
    if source == "QQ"
        && p.ends_with("personal_emoji")
        && p.join("Ori").is_dir()
        && inside(p, &p.join("Ori")).is_ok()
    {
        return vec![p.join("Ori")];
    }
    let subs: &[&str] = if source == "QQ" {
        &[
            "nt_qq/nt_data/Emoji/personal_emoji/Ori",
            "CustomFace",
            "Image/CustomFace",
            "nt_qq/nt_data/Emoji/emoji-custom",
            "nt_qq/nt_data/Emoji/CustomFace",
            "nt_qq/nt_data/Emoji/emoji-fav",
        ]
    } else {
        &[
            "FileStorage/CustomEmotion",
            "FileStorage/CustomEmotions",
            "CustomEmotions",
            "business/emoticon/Persist",
            "business/emoticon/CustomEmotion",
            "business/emoji/CustomEmotion",
        ]
    };
    let mut paths: Vec<_> = subs
        .iter()
        .map(|d| p.join(d))
        .filter(|d| d.is_dir() && inside(p, d).is_ok())
        .collect();
    if paths.is_empty()
        && (!p.ends_with("Ori") || p.ends_with("personal_emoji/Ori"))
        && p.file_name()
            .is_some_and(|s| subs.iter().any(|sub| Path::new(sub).file_name() == Some(s)))
    {
        paths.push(p.to_owned())
    }
    paths
}
#[tauri::command]
pub async fn accounts(
    app: AppHandle,
    source: String,
    locate: bool,
) -> Result<Vec<Account>, String> {
    tauri::async_runtime::spawn_blocking(move||{
 let f=||->R<Vec<Account>>{
 check(&source)?;
 if locate{
 if let Some(p)=rfd::FileDialog::new().set_title(format!("选择 {source} 账号目录或自定义表情目录")).pick_folder(){
 if account_paths(&p,&source).is_empty(){return Err("这里没有识别到自定义表情目录。已导出的原图请用下方「选择文件夹」。".into())}
 let c=db(&app)?;c.execute("CREATE TABLE IF NOT EXISTS client_locations(source TEXT PRIMARY KEY,path TEXT)",[])?;
 c.execute("INSERT OR REPLACE INTO client_locations VALUES(?,?)",params![source,text(&p)])?;
 }}
 Ok(roots(&app,&source)?.into_iter().map(|(a,_)|a).collect())};
 f().map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
fn read(origin: &Origin) -> R<Vec<u8>> {
    match origin {
        Origin::Memory(b) => Ok(b.clone()),
        Origin::Disk(p) => {
            let meta = fs::symlink_metadata(p)?;
            if !meta.is_file() || meta.len() > LIMIT {
                return Err("文件无效或超过 32 MiB".into());
            }
            let mut f = fs::File::open(p)?;
            let mut header = [0u8; 32];
            let n = f.read(&mut header)?;
            if signature::detect(&header[..n]).is_none() {
                return Err("非原图".into());
            }
            std::io::Seek::rewind(&mut f)?;
            bounded(f, LIMIT)
        }
    }
}
fn png(img: &image::DynamicImage) -> R<Vec<u8>> {
    let mut b = io::Cursor::new(vec![]);
    img.write_to(&mut b, image::ImageFormat::Png)?;
    Ok(b.into_inner())
}
fn clipboard_png() -> R<Vec<u8>> {
    let i = arboard::Clipboard::new()?
        .get_image()
        .map_err(|_| "剪贴板没有图片，请先从客户端复制表情或截取表情面板")?;
    if i.width * i.height > 16_000_000 {
        return Err("请缩小截图范围".into());
    }
    let img = image::RgbaImage::from_raw(i.width as u32, i.height as u32, i.bytes.into_owned())
        .ok_or("无法读取图片")?;
    png(&img.into())
}
#[tauri::command]
pub fn panel_image() -> Result<String, String> {
    clipboard_png()
        .map(|b| format!("data:image/png;base64,{}", STANDARD.encode(b)))
        .map_err(|e| e.to_string())
}
fn discover(app: &AppHandle, job: Job) -> R<List> {
    check(&job.source)?;
    let _guard = LOCK.lock().map_err(|_| "图库繁忙")?;
    let mut paths = vec![];
    let mut list = List::default();
    let mut data = vec![];
    match job.mode.as_str() {
        "account" => {
            let (_, dirs) = roots(app, &job.source)?
                .into_iter()
                .find(|(a, _)| a.key == job.key)
                .ok_or("账号目录已变化，请刷新")?;
            for dir in dirs {
                for e in walkdir::WalkDir::new(&dir)
                    .max_depth(9)
                    .into_iter()
                    .filter_entry(|e| {
                        !matches!(
                            e.file_name().to_string_lossy().to_lowercase().as_str(),
                            "thumb" | "temp" | "thumbnail" | "thumbnails"
                        )
                    })
                {
                    let Ok(e) = e else {
                        list.unreadable += 1;
                        continue;
                    };
                    if !e.file_type().is_file()
                        || matches!(
                            ext(e.path()).as_str(),
                            "db" | "sqlite"
                                | "sqlite3"
                                | "db-shm"
                                | "db-wal"
                                | "log"
                                | "thumb"
                                | "ini"
                                | "json"
                        )
                    {
                        continue;
                    }
                    if inside(&dir, e.path()).is_ok() {
                        paths.push(e.into_path())
                    }
                    if paths.len() > 10000 {
                        return Err("目录过大，请选择更小的表情目录".into());
                    }
                }
            }
        }
        "drop" => paths = job.files.into_iter().map(PathBuf::from).collect(),
        "paste" => {
            let files: Vec<String> =
                clipboard_win::get_clipboard(clipboard_win::formats::FileList).unwrap_or_default();
            if files.is_empty() {
                data.push(clipboard_png()?)
            } else {
                paths = files.into_iter().map(PathBuf::from).collect()
            }
        }
        "grid" => {
            if job.images.len() > 144
                || job.images.iter().map(String::len).sum::<usize>() > 48 * 1024 * 1024
            {
                return Err("截图太大，请分批截取".into());
            }
            for s in job.images {
                data.push(
                    STANDARD.decode(
                        s.strip_prefix("data:image/png;base64,")
                            .ok_or("图片数据错误")?,
                    )?,
                )
            }
        }
        _ => return Err("未知导入方式".into()),
    }
    let c = db(app)?;
    let root = current(&c, app)?;
    let mut session = Session {
        source: job.source,
        root: root.clone(),
        items: Default::default(),
    };
    let known: HashSet<String> = scan_locked(app, false)?
        .items
        .into_iter()
        .map(|i| i.hash)
        .collect();
    let mut total = 0u64;
    for origin in paths
        .into_iter()
        .map(Origin::Disk)
        .chain(data.into_iter().map(Origin::Memory))
    {
        let Ok(bytes) = read(&origin) else {
            list.unreadable += 1;
            continue;
        };
        total += bytes.len() as u64;
        if total > BATCH {
            return Err("本批超过 1 GiB，请分批导入".into());
        }
        let Ok(format) = kind(&bytes) else {
            list.unreadable += 1;
            continue;
        };
        let id = digest(&bytes);
        if session.items.contains_key(&id) {
            list.repeated += 1;
            continue;
        }
        list.items.push(Candidate {
            known: known.contains(&id),
            id: id.clone(),
            format: format.into(),
        });
        session.items.insert(id, origin);
    }
    *SESSION.lock().map_err(|_| "预览已失效")? = Some(session);
    Ok(list)
}
#[tauri::command]
pub async fn discover_favorites(app: AppHandle, job: Job) -> Result<List, String> {
    tauri::async_runtime::spawn_blocking(move || discover(&app, job).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}
fn bytes(id: &str, source: &str) -> R<Vec<u8>> {
    let lock = SESSION.lock().map_err(|_| "预览已失效")?;
    let s = lock
        .as_ref()
        .filter(|s| s.source == source)
        .ok_or("请重新读取收藏")?;
    let data = read(s.items.get(id).ok_or("图片已失效")?)?;
    if digest(&data) != id {
        return Err("原文件已变化，请刷新".into());
    }
    Ok(data)
}
#[tauri::command]
pub async fn favorite_thumb(id: String, source: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let f = || -> R<String> {
            let b = bytes(&id, &source)?;
            let img = image::load_from_memory(&b)?.thumbnail(148, 148);
            Ok(format!(
                "data:image/png;base64,{}",
                STANDARD.encode(png(&img)?)
            ))
        };
        f().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn clear_favorites() {
    if let Ok(mut s) = SESSION.lock() {
        *s = None
    }
}
fn commit(app: &AppHandle, job: Job) -> R<Report> {
    check(&job.source)?;
    let _guard = LOCK.lock().map_err(|_| "图库繁忙")?;
    let root = current(&db(app)?, app)?;
    if !SESSION
        .lock()
        .map_err(|_| "预览已失效")?
        .as_ref()
        .is_some_and(|s| s.root == root && s.source == job.source)
    {
        return Err("来源或图库变更，请重新预览".into());
    }
    let mut batch = Batch::new(&root, job.source.clone())?;
    batch
        .seen
        .extend(scan_locked(app, false)?.items.into_iter().map(|i| i.hash));
    for id in job.ids {
        match bytes(&id, &job.source) {
            Ok(b) => batch.add(&format!("{}收藏", job.source), b)?,
            Err(_) => batch.report.failed += 1,
        }
    }
    Ok(batch.report)
}
#[tauri::command]
pub async fn commit_favorites(app: AppHandle, job: Job) -> Result<Report, String> {
    tauri::async_runtime::spawn_blocking(move || commit(&app, job).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn received_files_are_not_collections() -> R<()> {
        let d =
            std::env::temp_dir().join(format!("pocket-source-{}-{}", std::process::id(), now()));
        for entry in [
            "nt_qq/nt_data/Emoji/emoji-recv",
            "nt_qq/nt_data/Emoji/marketface",
            "business/emoticon/Thumb",
            "FileStorage/Image",
        ] {
            fs::create_dir_all(d.join(entry))?;
        }
        assert!(account_paths(&d, "QQ").is_empty() && account_paths(&d, "微信").is_empty());
        for entry in ["CustomFace", "business/emoticon/Persist"] {
            fs::create_dir_all(d.join(entry))?
        }
        assert_eq!(account_paths(&d, "QQ"), vec![d.join("CustomFace")]);
        assert_eq!(
            account_paths(&d, "微信"),
            vec![d.join("business/emoticon/Persist")]
        );
        Ok(())
    }
    #[test]
    fn masks_identity() {
        assert_eq!(masks("123456789"), "12***789");
        assert!(!masks("wxid_demouser").contains("demouser"));
    }
    #[test]
    fn gif_preserved() -> R<()> {
        let d = std::env::temp_dir().join(format!("pocket-gif-{}-{}", std::process::id(), now()));
        fs::create_dir_all(&d)?;
        let mut bytes = Vec::new();
        {
            let mut enc = image::codecs::gif::GifEncoder::new(&mut bytes);
            for v in [0, 255] {
                enc.encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                    8,
                    8,
                    image::Rgba([v, 0, 0, 255]),
                )))?;
            }
        }
        let mut batch = Batch::new(&d, "QQ".into())?;
        batch.add("QQ收藏", bytes.clone())?;
        let path = fs::read_dir(d.join("QQ"))?.next().unwrap()?.path();
        assert_eq!(ext(&path), "gif");
        assert_eq!(fs::read(path)?, bytes);
        Ok(())
    }
}

#[cfg(all(test, not(feature = "smoke")))]
#[test]
#[ignore = "Read-only check of accessible QQ personal originals, outputs counts only"]
fn local_qq_check() -> R<()> {
    let mut count = 0;
    let mut unique = HashSet::new();
    let mut gifs = 0;
    let mut skipped = 0;
    for parent in qq_roots(&fixed_drives()) {
        for d in fs::read_dir(parent)?.flatten() {
            if !d
                .file_name()
                .to_string_lossy()
                .bytes()
                .all(|c| c.is_ascii_digit())
            {
                continue;
            }
            for folder in account_paths(&d.path(), "QQ") {
                if !folder.ends_with("personal_emoji/Ori") {
                    continue;
                }
                for f in walkdir::WalkDir::new(folder)
                    .into_iter()
                    .flatten()
                    .filter(|e| e.file_type().is_file())
                {
                    let Ok(b) = read(&Origin::Disk(f.into_path())) else {
                        skipped += 1;
                        continue;
                    };
                    let Ok(k) = kind(&b) else {
                        skipped += 1;
                        continue;
                    };
                    count += 1;
                    if unique.insert(digest(&b)) && k == "gif" {
                        gifs += 1
                    }
                }
            }
        }
    }
    println!(
        "Originals {count} unique {} GIF {gifs} unreadable {skipped}",
        unique.len()
    );
    assert!(count > 0);
    Ok(())
}
