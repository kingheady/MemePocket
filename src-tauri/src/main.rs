#![cfg_attr(
    not(any(debug_assertions, feature = "smoke")),
    windows_subsystem = "windows"
)]
mod dav;
mod merge;
mod signature;
#[cfg(feature = "smoke")]
mod smoke;
mod transfer;
mod trash;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
type R<T> = Result<T, Box<dyn std::error::Error>>;
static LOCK: Mutex<()> = Mutex::new(());
#[derive(Serialize)]
struct Item {
    path: String,
    name: String,
    folder: String,
    hash: String,
    tags: String,
    fav: bool,
    used: i64,
    time: i64,
}
#[derive(Serialize)]
struct Library {
    root: String,
    folders: Vec<String>,
    items: Vec<Item>,
    failed: usize,
}
fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
fn hash(p: &Path) -> R<String> {
    let mut h = Sha256::new();
    io::copy(&mut fs::File::open(p)?, &mut h)?;
    Ok(format!("{:X}", h.finalize()))
}
fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
fn supported(p: &Path) -> bool {
    matches!(
        ext(p).as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp"
    )
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn tags_path(root: &Path, h: &str) -> PathBuf {
    root.join(".memepocket").join(format!("{h}.txt"))
}
fn read_tags(root: &Path, h: &str) -> R<String> {
    let p = tags_path(root, h);
    if !p.try_exists()? {
        return Ok(String::new());
    }
    inside(root, &p)?;
    if p.metadata()?.len() > 65536 {
        return Err("标签文件过大".into());
    }
    Ok(fs::read_to_string(p)?
        .trim_start_matches('\u{feff}')
        .to_owned())
}
fn inside(root: &Path, p: &Path) -> R<()> {
    if !p.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err("路径超出图库".into());
    }
    Ok(())
}
fn db(app: &AppHandle) -> R<Connection> {
    #[cfg(feature = "smoke")]
    let _ = app;
    #[cfg(not(feature = "smoke"))]
    let dir = app.path().app_local_data_dir()?;
    #[cfg(feature = "smoke")]
    let dir = smoke::root();
    fs::create_dir_all(&dir)?;
    let c = Connection::open(dir.join("index.sqlite"))?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS config(root TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY,stamp TEXT,hash TEXT);
 CREATE TABLE IF NOT EXISTS stats(hash TEXT PRIMARY KEY,fav INTEGER DEFAULT 0,used INTEGER DEFAULT 0);")?;
    Ok(c)
}
fn current(c: &Connection, app: &AppHandle) -> R<PathBuf> {
    if let Some(s) = c
        .query_row("SELECT root FROM config LIMIT 1", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
    {
        return Ok(s.into());
    }
    if cfg!(feature = "smoke") {
        #[cfg(feature = "smoke")]
        return Ok(smoke::root().join("图库"));
    }
    let config = app.path().local_data_dir()?.join("MemePocket/library.txt");
    if let Ok(s) = fs::read_to_string(config) {
        return Ok(s.trim_start_matches('\u{feff}').trim().into());
    }
    let p = app.path().picture_dir()?.join("MemePocket");
    fs::create_dir_all(&p)?;
    Ok(p)
}
fn scan(app: &AppHandle, refresh: bool) -> R<Library> {
    let _lock = LOCK.lock().map_err(|_| "图库繁忙")?;
    scan_locked(app, refresh)
}
fn scan_locked(app: &AppHandle, refresh: bool) -> R<Library> {
    let mut c = db(app)?;
    let root = current(&c, app)?;
    if !root.is_dir() {
        return Err("图库不在线，请检查云盘或切换图库".into());
    }
    let mut lib = Library {
        root: text(&root),
        folders: vec![],
        items: vec![],
        failed: 0,
    };
    let tx = c.transaction()?;
    for entry in walkdir::WalkDir::new(&root)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
    {
        let Ok(e) = entry else {
            lib.failed += 1;
            continue;
        };
        let p = e.path();
        let rel = p.strip_prefix(&root)?;
        if e.file_type().is_dir() {
            lib.folders.push(text(rel));
            continue;
        }
        if !e.file_type().is_file() || !supported(p) {
            continue;
        }
        let item = (|| -> R<Item> {
            let m = p.metadata()?;
            let t = m.modified()?.duration_since(UNIX_EPOCH)?;
            let stamp = format!("{}-{}", m.len(), t.as_nanos());
            let path = text(p);
            let cached: Option<String> = tx
                .query_row(
                    "SELECT hash FROM files WHERE path=? AND stamp=?",
                    params![path, stamp],
                    |r| r.get(0),
                )
                .optional()?;
            let h = match cached {
                Some(h) if !refresh => h,
                _ => {
                    let h = hash(p)?;
                    tx.execute(
                        "INSERT OR REPLACE INTO files VALUES(?,?,?)",
                        params![path, stamp, h],
                    )?;
                    h
                }
            };
            let (fav, used) = tx
                .query_row("SELECT fav,used FROM stats WHERE hash=?", [&h], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?
                .unwrap_or((false, 0));
            let tags = read_tags(&root, &h)?;
            app.asset_protocol_scope().allow_file(p)?;
            Ok(Item {
                path,
                folder: text(rel.parent().unwrap()),
                name: p
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                hash: h,
                tags,
                fav,
                used,
                time: t.as_millis() as i64,
            })
        })();
        match item {
            Ok(i) => lib.items.push(i),
            Err(_) => lib.failed += 1,
        }
    }
    tx.commit()?;
    lib.folders.sort();
    lib.items.sort_by_key(|i| std::cmp::Reverse(i.time));
    Ok(lib)
}
fn import(src: &Path, dst: &Path) -> R<()> {
    if !supported(src) || !src.is_file() {
        return Err("请选择 PNG、JPEG、WebP、GIF 或 BMP 图片".into());
    }
    let h = hash(src)?;
    let mut target = dst.join(src.file_name().ok_or("无文件名")?);
    let mut i = 2;
    while target.try_exists()? {
        if target.is_file() && hash(&target)? == h {
            return Ok(());
        }
        target = dst.join(format!(
            "{} ({i}).{}",
            src.file_stem().unwrap().to_string_lossy(),
            ext(src)
        ));
        i += 1;
    }
    let mut source = fs::File::open(src)?;
    let mut output = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&target)?;
    if let Err(e) = io::copy(&mut source, &mut output) {
        drop(output);
        let _ = fs::remove_file(target);
        return Err(e.into());
    }
    Ok(())
}
#[derive(Deserialize)]
struct Request {
    op: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    base: String,
    #[serde(default)]
    hash: String,
    #[serde(default)]
    paths: Vec<String>,
}
fn perform(app: &AppHandle, a: Request) -> R<String> {
    let _lock = LOCK.lock().map_err(|_| "图库繁忙")?;
    let mut c = db(app)?;
    if a.op == "choose" {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("选择图库或云盘同步目录")
            .pick_folder()
        {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM config", [])?;
            tx.execute("INSERT INTO config VALUES(?)", [text(&p)])?;
            tx.commit()?;
            return Ok("changed".into());
        }
        return Ok(String::new());
    }
    let root = current(&c, app)?;
    if a.op == "renameFolder" {
        if text(&root) != a.base {
            return Err("图库已切换，请刷新".into());
        }
        return trash::rename_folder(&mut c, &root, &a.path, &a.value);
    }
    if a.op == "folder" || a.op == "import" {
        let d = root.join(&a.path);
        inside(&root, &d)?;
        if a.op == "folder" {
            let s = a.value.trim();
            if s.is_empty()
                || s.starts_with('.')
                || s.ends_with('.')
                || s.contains(['\\', '/', ':', '?', '*', '"', '<', '>', '|'])
            {
                return Err("请输入有效的文件夹名".into());
            }
            fs::create_dir(d.join(s))?;
            return Ok(text(d.join(s).strip_prefix(&root)?));
        }
        let list: Vec<PathBuf> = if a.paths.is_empty() {
            rfd::FileDialog::new()
                .add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                .pick_files()
                .unwrap_or_default()
        } else {
            a.paths.into_iter().map(PathBuf::from).collect()
        };
        for p in list {
            import(&p, &d)?
        }
        return Ok(String::new());
    }
    let p = PathBuf::from(&a.path);
    inside(&root, &p)?;
    if !supported(&p) || !p.is_file() {
        return Err("图片已移动，请刷新".into());
    }
    let h = hash(&p)?;
    if h != a.hash {
        return Err("文件已更改，请刷新".into());
    }
    match a.op.as_str() {
        "tags" => {
            let target = tags_path(&root, &h);
            let dir = target.parent().unwrap();
            fs::create_dir_all(dir)?;
            inside(&root, dir)?;
            let current = read_tags(&root, &h)?;
            let v = if current == a.base {
                a.value.trim().to_owned()
            } else {
                merge::merge(&a.base, &a.value, &current)
            };
            let tmp = dir.join(format!(".{h}-{}.tmp", now()));
            let mut out = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            io::Write::write_all(&mut out, v.as_bytes())?;
            out.sync_all()?;
            drop(out);
            fs::rename(tmp, target)?;
            return Ok(v);
        }
        "star" => {
            c.execute(
                "INSERT INTO stats(hash,fav) VALUES(?,1) ON CONFLICT(hash) DO UPDATE SET fav=1-fav",
                [h],
            )?;
        }
        "copy" | "file" => {
            if ext(&p) == "gif" || a.op == "file" {
                let _clip =
                    clipboard_win::Clipboard::new_attempts(10).map_err(|_| "剪贴板被占用")?;
                clipboard_win::raw::set_file_list(&[a.path]).map_err(|_| "复制文件失败")?;
            } else {
                let img = image::open(p)?.into_rgba8();
                arboard::Clipboard::new()?.set_image(arboard::ImageData {
                    width: img.width() as usize,
                    height: img.height() as usize,
                    bytes: img.into_raw().into(),
                })?;
            }
            c.execute("INSERT INTO stats(hash,used) VALUES(?,?) ON CONFLICT(hash) DO UPDATE SET used=excluded.used",params![h,now()])?;
        }
        _ => return Err("未知操作".into()),
    }
    Ok(String::new())
}
#[tauri::command]
async fn library(app: AppHandle, refresh: bool) -> Result<Library, String> {
    tauri::async_runtime::spawn_blocking(move || scan(&app, refresh).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn action(app: AppHandle, a: Request) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || perform(&app, a).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}
fn wake(app: &AppHandle, toggle: bool) {
    if let Some(w) = app.get_webview_window("main") {
        if toggle && w.is_focused().unwrap_or(false) {
            let _ = w.hide();
            return;
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("wake", ());
    }
}
#[tauri::command]
fn hotkey(app: AppHandle) -> String {
    KEYS.iter()
        .find(|&&k| app.global_shortcut().is_registered(k))
        .unwrap_or(&"")
        .to_string()
}
const KEYS: [&str; 3] = ["Ctrl+Alt+M", "Ctrl+Shift+M", "Alt+Shift+M"];
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            wake(app, false)
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            library,
            action,
            hotkey,
            mobile_link,
            trash::trash,
            transfer::transfer,
            transfer::sources,
            transfer::favorites::accounts,
            transfer::favorites::panel_image,
            transfer::favorites::discover_favorites,
            transfer::favorites::favorite_thumb,
            transfer::favorites::commit_favorites,
            transfer::favorites::clear_favorites
        ])
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .setup(|app| {
            for key in KEYS {
                let result = app.global_shortcut().on_shortcut(key, |app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        wake(app, true)
                    }
                });
                match result {
                    Ok(()) => break,
                    Err(e) => eprintln!("{key} {e}"),
                }
            }
            #[cfg(feature = "smoke")]
            smoke::run(app.handle()).unwrap();
            let open = MenuItem::with_id(app, "open", "打开表情口袋", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出表情口袋", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("表情口袋")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| {
                    if e.id.as_ref() == "quit" {
                        app.exit(0)
                    } else {
                        wake(app, false)
                    }
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = e
                    {
                        wake(tray.app_handle(), false)
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("无法启动表情口袋");
}

static PHONE: Mutex<Option<std::process::Child>> = Mutex::new(None);
#[tauri::command]
async fn mobile_link(
    app: AppHandle,
    op: String,
    ip: String,
    library: String,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let run = || -> R<serde_json::Value> {
            use std::{
                io::BufRead,
                os::windows::process::CommandExt,
                process::{Command, Stdio},
            };
            let mut child = PHONE.lock().map_err(|_| "互连忙碌")?;
            if op == "stop" {
                if let Some(mut p) = child.take() {
                    drop(p.stdin.take());
                    p.wait()?;
                }
                return Ok(serde_json::Value::Null);
            }
            let root = current(&db(&app)?, &app)?;
            if text(&root) != library {
                return Err("图库已切换，请刷新".into());
            }
            let dir = std::env::current_exe()?.parent().unwrap().join("Link");
            let exe = dir.join("PocketLink.exe");
            if !exe.is_file() {
                return Err("请完整解压 Windows 版，保留 Link 文件夹".into());
            }
            let mut bridge = Command::new(&exe);
            bridge
                .creation_flags(0x08000000)
                .env("ELECTRON_RUN_AS_NODE", "1")
                .arg(dir.join("resources/app/bridge.cjs"))
                .arg(&root);
            if op == "open" {
                #[cfg(not(feature = "smoke"))]
                if Command::new(&exe)
                    .arg("--library")
                    .arg(&root)
                    .status()
                    .is_ok_and(|s| s.success())
                {
                    return Ok(serde_json::Value::Null);
                }
                let result = bridge.output()?;
                return Ok(serde_json::from_slice(&result.stdout)?);
            }
            if op != "pair" || ip.parse::<std::net::Ipv4Addr>().is_err() || child.is_some() {
                return Err("请重新连接".into());
            }
            let mut p = bridge
                .arg(ip)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;
            let mut line = String::new();
            io::BufReader::new(p.stdout.take().unwrap()).read_line(&mut line)?;
            if line.is_empty() {
                return Err("无法连接，请检查局域网地址和图库路径".into());
            }
            let result = serde_json::from_str(&line)?;
            *child = Some(p);
            Ok(result)
        };
        run().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
