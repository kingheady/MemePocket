//! WebDAV v1: an ETag-guarded manifest and immutable SHA-256 image objects.
//! Additive image sync. Only tags and favorite status have deletion semantics.
use super::*;
use crate::transfer::{
    bounded, client, component, digest, kind, progress, save, Input, Report, LIMIT,
};
use reqwest::{
    blocking::{Client, RequestBuilder, Response},
    header::{ETAG, IF_MATCH, IF_NONE_MATCH},
    Method, Url,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct Entry {
    paths: BTreeSet<String>,
    tags: String,
    fav: bool,
}
type Entries = BTreeMap<String, Entry>;
#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u32,
    items: Entries,
}
struct Dav<'a> {
    http: Client,
    url: Url,
    user: &'a str,
    password: &'a str,
}
impl<'a> Dav<'a> {
    fn new(a: &'a Input) -> R<Self> {
        let mut u = Url::parse(a.link.trim()).map_err(|_| "请填写 WebDAV 目录的完整 HTTPS 地址")?;
        if !(u.scheme() == "https"
            || u.scheme() == "http"
                && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
            || !u.username().is_empty()
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
        {
            return Err("请使用 HTTPS 目录，地址中不能带账号、密码或查询参数".into());
        }
        u.path_segments_mut()
            .map_err(|_| "地址无效")?
            .pop_if_empty()
            .push("MemePocket-v1")
            .push("");
        Ok(Self {
            http: client()?,
            url: u,
            user: &a.user,
            password: &a.secret,
        })
    }
    fn req(&self, method: &str, path: &str) -> R<RequestBuilder> {
        let mut r = self
            .http
            .request(Method::from_bytes(method.as_bytes())?, self.url.join(path)?);
        if !self.user.is_empty() {
            r = r.basic_auth(self.user, Some(self.password))
        }
        Ok(r)
    }
    fn open(&self) -> R<()> {
        let r = send(self.req("MKCOL", "")?)?;
        if !r.status().is_success() && r.status().as_u16() != 405 {
            return Err(status(&r));
        }
        Ok(())
    }
    fn read(&self) -> R<(Entries, Option<String>)> {
        let r = send(self.req("GET", "index.json")?)?;
        if r.status().as_u16() == 404 {
            return Ok((Entries::new(), None));
        }
        if r.status().as_u16() != 200 {
            return Err(status(&r));
        }
        let tag = r
            .headers()
            .get(ETAG)
            .and_then(|s| s.to_str().ok())
            .filter(|s| s.starts_with('"') && s.ends_with('"'))
            .ok_or("服务端未提供强 ETag，为避免覆盖已停止")?
            .to_owned();
        let m: Manifest = serde_json::from_slice(&bounded(r, 8 * 1024 * 1024)?)
            .map_err(|_| "云端清单无法解析，未覆盖云端")?;
        if m.version != 1 {
            return Err("云端清单版本不兼容".into());
        }
        validate(&m.items)?;
        Ok((m.items, Some(tag)))
    }
    fn put_index(&self, items: &Entries, etag: Option<&str>) -> R<()> {
        validate(items)?;
        let body = serde_json::to_vec(&Manifest {
            version: 1,
            items: items.clone(),
        })?;
        if body.len() > 8 * 1024 * 1024 {
            return Err("清单超过 8 MiB".into());
        }
        let r = self
            .req("PUT", "index.json")?
            .header("Content-Type", "application/json")
            .body(body);
        let r = send(match etag {
            Some(t) => r.header(IF_MATCH, t),
            None => r.header(IF_NONE_MATCH, "*"),
        })?;
        if !r.status().is_success() {
            return Err(status(&r));
        }
        Ok(())
    }
    fn download(&self, h: &str) -> R<Vec<u8>> {
        let r = send(self.req("GET", h)?)?;
        if !r.status().is_success() {
            return Err(status(&r));
        }
        let b = bounded(r, LIMIT)?;
        if digest(&b) != h {
            return Err("下载校验失败，未写入图片".into());
        }
        kind(&b)?;
        Ok(b)
    }
    fn upload(&self, h: &str, data: Vec<u8>) -> R<()> {
        if digest(&data) != h {
            return Err("同步期间原图变化，请刷新后重试".into());
        }
        kind(&data)?;
        let r = send(self.req("PUT", h)?.header(IF_NONE_MATCH, "*").body(data))?;
        if r.status().as_u16() == 412 {
            self.download(h)?;
        } else if !r.status().is_success() {
            return Err(status(&r));
        }
        Ok(())
    }
}
fn status(r: &Response) -> Box<dyn std::error::Error> {
    match r.status().as_u16() {
        401 | 403 => "WebDAV 认证失败或没有目录读写权限".into(),
        412 => "其他设备已更新云端清单，请重新同步".into(),
        409 => "父目录不存在，请先在 WebDAV 上创建专用目录".into(),
        _ => format!("WebDAV 返回 {}，请检查目录地址和权限", r.status()).into(),
    }
}
fn send(req: RequestBuilder) -> R<Response> {
    for n in 0..3 {
        let res = req.try_clone().ok_or("无法重试请求")?.send();
        match res {
            Ok(r) if !r.status().is_server_error() || n == 2 => return Ok(r),
            Err(_) if n == 2 => return Err("网络连接失败，请检查地址、证书或网络后再试".into()),
            _ => std::thread::sleep(std::time::Duration::from_millis(250 << n)),
        }
    }
    unreachable!()
}
fn validate(all: &Entries) -> R<()> {
    let mut paths = BTreeSet::new();
    for (h, v) in all {
        if h.len() != 64
            || !h
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'A'..=b'F'))
            || v.tags.len() > 16384
            || v.paths.is_empty()
        {
            return Err("清单记录无效".into());
        }
        for p in &v.paths {
            if p.len() > 1024
                || p.split('/').count() > 24
                || !p.split('/').all(component)
                || !supported(Path::new(p))
                || !paths.insert(p.to_lowercase())
            {
                return Err("清单中存在无效、重名或不安全的路径".into());
            }
        }
        if paths.len() > 30000 {
            return Err("清单超过 3 万项".into());
        }
    }
    Ok(())
}
fn combine(local: &Entries, remote: &Entries, base: &Entries) -> Entries {
    let mut result = remote.clone();
    let mut names: BTreeMap<String, String> = remote
        .iter()
        .flat_map(|(h, v)| v.paths.iter().map(move |p| (p.to_lowercase(), h.clone())))
        .collect();
    for (h, l) in local {
        let r = result.entry(h.clone()).or_insert_with(|| Entry {
            tags: l.tags.clone(),
            fav: l.fav,
            ..Default::default()
        });
        if let Some(old) = base.get(h) {
            if l.tags != old.tags {
                if r.tags == old.tags {
                    r.tags = l.tags.clone()
                } else if l.tags != r.tags {
                    r.tags = merge::merge(&old.tags, &l.tags, &r.tags)
                }
            }
            if l.fav != old.fav {
                r.fav = l.fav
            }
        } else {
            if l.tags != r.tags {
                r.tags = merge::merge("", &l.tags, &r.tags)
            }
            r.fav |= l.fav;
        }
        for p in &l.paths {
            // Do not publish the local conflict copy as a second remote path.
            if let Some((stem, ext)) = p.rsplit_once('.') {
                if let Some((orig, num)) = stem.rsplit_once(&format!("~{}-", &h[..8])) {
                    if num.parse::<usize>().is_ok() && r.paths.contains(&format!("{orig}.{ext}")) {
                        continue;
                    }
                }
            }
            let mut name = p.clone();
            let mut n = 0;
            loop {
                let k = name.to_lowercase();
                match names.get(&k) {
                    None => {
                        names.insert(k, h.clone());
                        r.paths.insert(name);
                        break;
                    }
                    Some(other) if other == h => break,
                    _ => {
                        let (stem, ext) = p.rsplit_once('.').unwrap();
                        n += 1;
                        name = format!("{}~{}-{}.{}", stem, &h[..8], n, ext)
                    }
                }
            }
        }
    }
    result
}
fn write_tags(root: &Path, h: &str, value: &str) -> R<()> {
    let target = tags_path(root, h);
    let d = target.parent().unwrap();
    fs::create_dir_all(d)?;
    inside(root, d)?;
    let tmp = d.join(format!(".sync-{h}-{}.tmp", now()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    f.write_all(value.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, target)?;
    Ok(())
}
pub fn run(app: &AppHandle, a: &Input) -> R<Report> {
    progress(app, "正在检查 WebDAV 目录".into());
    let dav = Dav::new(a)?;
    dav.open()?;
    let (remote, etag) = dav.read()?;
    let mut report = Report::default();
    if a.mode == "probe" {
        report.info = format!("已连接，云端有 {} 张不同图片", remote.len());
        return Ok(report);
    }
    let lib = scan_locked(app, true)?;
    sync(&dav, lib, db(app)?, remote, etag, |s| progress(app, s))
}
fn sync(
    dav: &Dav,
    lib: Library,
    mut c: Connection,
    remote: Entries,
    etag: Option<String>,
    notify: impl Fn(String),
) -> R<Report> {
    let mut report = Report::default();
    let root = PathBuf::from(lib.root);
    if lib.failed > 0 {
        return Err("图库有无法读取的文件，请先检查本地目录".into());
    }

    c.execute(
        "CREATE TABLE IF NOT EXISTS sync_base(id TEXT PRIMARY KEY, data TEXT)",
        [],
    )?;
    let key = digest(format!("{}\n{}\n{}", dav.url, dav.user, text(&root)).as_bytes());
    let base: Entries = c
        .query_row("SELECT data FROM sync_base WHERE id=?", [&key], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
        .map(|s| serde_json::from_str(&s))
        .transpose()?
        .unwrap_or_default();
    let mut local = Entries::new();
    let mut files = BTreeMap::new();
    for i in lib.items {
        let p = PathBuf::from(&i.path);
        inside(&root, &p)?;
        if p.metadata()?.len() > LIMIT {
            return Err(format!("{} 超过 32 MiB，请先移出同步目录", i.name).into());
        }
        let rel = text(p.strip_prefix(&root)?).replace('\\', "/");
        files.insert(rel.to_lowercase(), (i.hash.clone(), p));
        let e = local.entry(i.hash).or_insert(Entry {
            fav: i.fav,
            tags: i.tags,
            paths: Default::default(),
        });
        e.paths.insert(rel);
    }
    validate(&local)?;
    crate::trash::init_skips(&c)?;
    let exclusions = crate::trash::exclusions(&root)?;
    let outgoing = combine(&local, &remote, &base);
    validate(&outgoing)?;
    for (n, (h, _)) in outgoing.iter().enumerate() {
        notify(format!("核对图片 {} / {}", n + 1, outgoing.len()));
        let src = local
            .get(h)
            .and_then(|e| e.paths.first())
            .and_then(|p| files.get(&p.to_lowercase()));
        if !remote.contains_key(h) {
            let bytes = bounded(fs::File::open(&src.ok_or("找不到原图")?.1)?, LIMIT)?;
            dav.upload(h, bytes)?;
            report.uploaded += 1;
            continue;
        }
        let mut blob = None;
        for remote_path in &remote[h].paths {
            if exclusions.contains(&(remote_path.to_lowercase(), h.clone()))
                || crate::trash::skipped(&c, &root, remote_path, h)?
            {
                continue;
            }
            let mut p = remote_path.clone();
            if let Some((stem, ext)) = p.rsplit_once('.') {
                if let Some((orig, num)) = stem.rsplit_once(&format!("~{}-", &h[..8])) {
                    if num.parse::<usize>().is_ok()
                        && files
                            .get(&format!("{orig}.{ext}").to_lowercase())
                            .is_some_and(|(x, _)| x == h)
                    {
                        continue;
                    }
                }
            }
            let mut num = 0;
            while let Some((other, _)) = files.get(&p.to_lowercase()) {
                if other == h {
                    break;
                }
                let (stem, ext) = remote_path.rsplit_once('.').unwrap();
                num += 1;
                p = format!("{stem}~{}-{num}.{ext}", &h[..8]);
            }
            if files.contains_key(&p.to_lowercase()) {
                continue;
            }
            if blob.is_none() {
                blob = Some(if let Some((_, file)) = src {
                    bounded(fs::File::open(file)?, LIMIT)?
                } else {
                    dav.download(h)?
                })
            }
            let b = blob.as_ref().unwrap();
            if digest(b) != *h {
                return Err("校验失败".into());
            }
            let (folder, name) = p.rsplit_once('/').unwrap_or(("", &p));
            if save(&root, folder, name, b)? {
                report.added += 1
            }
        }
    }
    if outgoing != remote {
        notify("正在提交清单".into());
        dav.put_index(&outgoing, etag.as_deref())?;
    }
    let tx = c.transaction()?;
    for (h, v) in &outgoing {
        let disk = read_tags(&root, h)?;
        if disk != v.tags {
            if local.get(h).is_some_and(|e| e.tags != disk) {
                return Err("同步时标签发生变化，请重新同步".into());
            }
            write_tags(&root, h, &v.tags)?;
        }
        tx.execute("INSERT INTO stats(hash,fav) VALUES(?,?) ON CONFLICT(hash) DO UPDATE SET fav=excluded.fav",params![h,v.fav])?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO sync_base VALUES(?,?)",
        params![key, serde_json::to_string(&outgoing)?],
    )?;
    tx.commit()?;
    report.info = format!("已核对 {} 张不同图片", outgoing.len());
    Ok(report)
}

#[cfg(test)]
#[path = "dav_tests.rs"]
mod tests;
