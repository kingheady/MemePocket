"use strict";
const http = require("http"),
  crypto = require("crypto"),
  fsp = require("fs/promises"),
  path = require("path"),
  net = require("net");
const MAX_FILE = 8 * 1024 * 1024,
  MAX_BODY = 12 * 1024 * 1024,
  MAX_CONC = 4,
  TTL = 10 * 60 * 1000;
const TYPES = new Set(["png", "gif", "jpg", "jpeg", "webp"]),
  PNG = Buffer.from("89504e470d0a1a0a", "hex");
const sha = (b) =>
  crypto.createHash("sha256").update(b).digest("hex").toUpperCase();
const fail = (status, message) => Object.assign(new Error(message), { status });
const isHash = (h) => typeof h === "string" && /^[0-9a-f]{64}$/i.test(h);
function imageKind(b) {
  if (b.length >= 8 && b.subarray(0, 8).equals(PNG)) return "png";
  if (b.length >= 6 && /^GIF8[79]a$/.test(b.subarray(0, 6).toString("latin1")))
    return "gif";
  if (b.length >= 3 && b[0] === 255 && b[1] === 216 && b[2] === 255)
    return "jpg";
  if (
    b.length >= 12 &&
    b.subarray(0, 4).toString("latin1") === "RIFF" &&
    b.subarray(8, 12).toString("latin1") === "WEBP"
  )
    return "webp";
  return null;
}
const extOk = (n) => {
  const m = /\.([^.]+)$/.exec(n);
  return !!m && TYPES.has(m[1].toLowerCase());
};
function parseRel(p) {
  if (
    typeof p !== "string" ||
    !p ||
    p.length > 1024 ||
    p.includes("\0") ||
    p.includes("\\")
  )
    return null;
  const parts = p.split("/");
  if (
    parts.some(
      (s) =>
        !s ||
        s === "." ||
        s === ".." ||
        s[0] === "." ||
        /[\x00-\x1f<>:"|?*]/.test(s) ||
        s.length > 180 ||
        /[ .]$/.test(s) ||
        /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(s),
    )
  )
    return null;
  return extOk(parts[parts.length - 1])
    ? { rel: parts.join("/"), parts }
    : null;
}
function readBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let size = 0,
      done = false;
    req.on("data", (c) => {
      if (done) return;
      size += c.length;
      if (size > MAX_BODY) {
        done = true;
        chunks.length = 0;
        reject(fail(413, "request body too large"));
      } else chunks.push(c);
    });
    req.on("end", () => {
      if (!done) {
        done = true;
        resolve(Buffer.concat(chunks, size));
      }
    });
    req.on("error", (e) => {
      if (!done) {
        done = true;
        reject(e);
      }
    });
  });
}
exports.start = async function (root, ip) {
  if (!net.isIPv4(ip)) throw new Error("ip must be IPv4");
  root = await fsp.realpath(path.resolve(root));
  if (!(await fsp.stat(root)).isDirectory())
    throw new Error("root must be a directory");
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
  let code = "";
  for (let i = 0; i < 16; i++)
    code += alphabet[crypto.randomInt(alphabet.length)];
  const key = crypto.createHash("sha256").update(code, "ascii").digest();
  const seen = new Set(),
    writing = new Set(),
    sockets = new Set();
  let active = 0,
    putLock = Promise.resolve(),
    timer,
    closing = null;
  const encrypt = (obj) => {
    const iv = crypto.randomBytes(12),
      c = crypto.createCipheriv("aes-256-gcm", key, iv);
    return Buffer.concat([
      iv,
      c.update(JSON.stringify(obj), "utf8"),
      c.final(),
      c.getAuthTag(),
    ]);
  };
  const decrypt = (body) => {
    if (body.length < 28) throw fail(400, "bad ciphertext");
    const d = crypto.createDecipheriv("aes-256-gcm", key, body.subarray(0, 12));
    d.setAuthTag(body.subarray(-16));
    return Buffer.concat([d.update(body.subarray(12, -16)), d.final()]);
  };
  const send = (res, obj, status = 200) => {
    const out = encrypt(obj);
    res.writeHead(status, {
      "Content-Type": "application/octet-stream",
      "Content-Length": out.length,
      "Cache-Control": "no-store",
    });
    res.end(out);
  };
  let index = new Map();
  async function scan() {
    const out = [];
    const walk = async (dir, rel) => {
      let es;
      try {
        es = await fsp.readdir(dir, { withFileTypes: true });
      } catch {
        return;
      }
      for (const e of es) {
        const name = e.name,
          full = path.join(dir, name),
          r = rel ? rel + "/" + name : name;
        if (!name || name[0] === ".") continue;
        let st;
        try {
          st = await fsp.lstat(full);
        } catch {
          continue;
        }
        if (st.isSymbolicLink()) continue;
        if (st.isDirectory()) {
          await walk(full, r);
          continue;
        }
        if (
          !st.isFile() ||
          st.size < 1 ||
          st.size > MAX_FILE ||
          writing.has(full)
        )
          continue;
        if (!extOk(name)) continue;
        let buf;
        try {
          buf = await fsp.readFile(full);
        } catch {
          continue;
        }
        if (buf.length < 1 || buf.length > MAX_FILE || !imageKind(buf))
          continue;
        out.push({ path: r, hash: sha(buf), full });
      }
    };
    await walk(root, "");
    out.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
    index = new Map(out.map((f) => [f.hash, f]));
    return out;
  }
  async function ensureDirs(parts) {
    let cur = root;
    for (const p of parts) {
      cur = path.join(cur, p);
      let st = null;
      try {
        st = await fsp.lstat(cur);
      } catch (e) {
        if (e.code !== "ENOENT") throw e;
      }
      if (!st) {
        try {
          await fsp.mkdir(cur);
        } catch (e) {
          if (e.code !== "EEXIST") throw e;
        }
        st = await fsp.lstat(cur);
      }
      if (st.isSymbolicLink() || !st.isDirectory())
        throw fail(400, "bad directory");
    }
  }
  async function doPut(info, hash, data) {
    if (typeof data !== "string") throw fail(400, "bad data");
    const buf = Buffer.from(data, "base64");
    if (!buf.length || buf.toString("base64") !== data)
      throw fail(400, "bad data");
    if (buf.length > MAX_FILE) throw fail(413, "file too large");
    const h = sha(buf);
    if (hash.toUpperCase() !== h || !imageKind(buf))
      throw fail(400, "bad image");
    if (
      imageKind(buf) !==
      path.extname(info.rel).slice(1).toLowerCase().replace("jpeg", "jpg")
    )
      throw fail(400, "extension mismatch");
    if (index.has(h)) return;
    await ensureDirs(info.parts.slice(0, -1));
    const base = path.posix.parse(info.rel);
    for (let i = 0; i < 10000; i++) {
      const rel = i
        ? (base.dir ? base.dir + "/" : "") +
          base.name +
          " (" +
          i +
          ")" +
          base.ext
        : info.rel;
      const full = path.join(root, ...rel.split("/"));
      try {
        await fsp.lstat(full);
        continue;
      } catch (e) {
        if (e.code !== "ENOENT") throw e;
      }
      writing.add(full);
      let created = false;
      try {
        const fh = await fsp.open(full, "wx");
        created = true;
        try {
          await fh.writeFile(buf);
        } finally {
          await fh.close();
        }
        index.set(h, { full, path: rel, hash: h });
        return;
      } catch (e) {
        if (e.code !== "EEXIST") {
          if (created) await fsp.unlink(full).catch(() => {});
          throw e;
        }
      } finally {
        writing.delete(full);
      }
    }
    throw fail(409, "too many conflicts");
  }
  const put = (info, hash, data) => {
    const run = () => doPut(info, hash, data),
      p = putLock.then(run, run);
    putLock = p.catch(() => {});
    return p;
  };
  const list = async () =>
    (await scan()).map((f) => ({ path: f.path, hash: f.hash }));
  async function doGet(hash) {
    const want = hash.toUpperCase(),
      f = index.get(want);
    if (
      !f ||
      (await fsp.realpath(f.full)) !== f.full ||
      (await fsp.stat(f.full)).size > MAX_FILE
    )
      throw fail(404, "not found");
    let buf;
    try {
      buf = await fsp.readFile(f.full);
    } catch {
      throw fail(404, "not found");
    }
    if (
      buf.length < 1 ||
      buf.length > MAX_FILE ||
      sha(buf) !== want ||
      !imageKind(buf)
    )
      throw fail(404, "not found");
    return buf.toString("base64");
  }
  const server = http.createServer(async (req, res) => {
    if (active >= MAX_CONC) {
      res.writeHead(429, {
        "Content-Type": "application/json",
        Connection: "close",
      });
      res.end('{"error":"busy"}');
      return;
    }
    active++;
    let nonce = null;
    try {
      if (req.method !== "POST" || req.url !== "/v1")
        throw fail(404, "not found");
      if (Number(req.headers["content-length"]) > MAX_BODY)
        throw fail(413, "request body too large");
      let msg;
      try {
        msg = JSON.parse(decrypt(await readBody(req)).toString("utf8"));
      } catch (e) {
        throw e.status ? e : fail(400, "bad request");
      }
      if (!msg || typeof msg !== "object" || Array.isArray(msg))
        throw fail(400, "bad request");
      if (typeof msg.nonce === "string") nonce = msg.nonce;
      if (typeof msg.nonce !== "string" || !/^[0-9a-f]{32}$/i.test(msg.nonce))
        throw fail(400, "bad nonce");
      const nk = msg.nonce.toLowerCase();
      if (seen.has(nk)) throw fail(409, "duplicate nonce");
      seen.add(nk);
      let out;
      if (msg.op === "list") out = { nonce, files: await list() };
      else if (msg.op === "get") {
        if (!isHash(msg.hash)) throw fail(400, "bad hash");
        out = { nonce, data: await doGet(msg.hash) };
      } else if (msg.op === "put") {
        const info = parseRel(msg.path);
        if (!info || !isHash(msg.hash) || typeof msg.data !== "string")
          throw fail(400, "bad put");
        await put(info, msg.hash, msg.data);
        out = { nonce, ok: true };
      } else throw fail(400, "bad op");
      send(res, out);
    } catch (e) {
      const status = e.status || 500,
        message = status === 500 ? "internal error" : e.message;
      if (status === 413) res.setHeader("Connection", "close");
      if (nonce !== null) send(res, { nonce, error: message }, status);
      else {
        res.writeHead(status, {
          "Content-Type": "application/json",
          Connection: "close",
        });
        res.end(JSON.stringify({ error: message }));
      }
    } finally {
      active--;
    }
  });
  server.on("connection", (s) => {
    sockets.add(s);
    s.on("close", () => sockets.delete(s));
  });
  await new Promise((resolve, reject) => {
    const onErr = (e) => reject(e);
    server.once("error", onErr);
    server.listen(0, ip, () => {
      server.removeListener("error", onErr);
      resolve();
    });
  });
  server.on("error", () => {});
  const close = () =>
    closing ||
    (closing = new Promise((resolve) => {
      clearTimeout(timer);
      server.close(() => resolve());
      for (const s of sockets) s.destroy();
    }));
  timer = setTimeout(close, TTL);
  return { address: ip + ":" + server.address().port, code, close };
};
