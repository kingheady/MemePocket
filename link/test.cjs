const { start } = require("./server.cjs"),
  path = require("node:path"),
  os = require("node:os"),
  fs = require("node:fs"),
  assert = require("node:assert/strict"),
  crypto = require("node:crypto");
async function main() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "pocket-test-"));
  const b = fs.readFileSync(
    path.join(__dirname, "../src-tauri/icons/icon.png"),
  );
  fs.mkdirSync(path.join(root, ".memepocket"));
  fs.writeFileSync(path.join(root, ".memepocket", "hidden.png"), b);
  fs.writeFileSync(path.join(root, "测试.png"), b);
  const session = await start(root, "127.0.0.1");
  try {
    assert.match(session.code, /^[A-Z0-9]{16}$/);
    const key = crypto.createHash("sha256").update(session.code).digest();
    const post = (body) =>
      fetch("http://" + session.address + "/v1", {
        method: "POST",
        headers: { "Content-Type": "application/octet-stream" },
        body,
      });
    async function call(op, args = {}, bad = false) {
      const nonce = crypto.randomBytes(16).toString("hex");
      const iv = crypto.randomBytes(12),
        c = crypto.createCipheriv("aes-256-gcm", key, iv);
      const body = Buffer.concat([
        iv,
        c.update(JSON.stringify({ nonce, op, ...args })),
        c.final(),
        c.getAuthTag(),
      ]);
      const r = await post(body);
      if (!r.ok && bad) return;
      assert.equal(r.status, 200);
      const raw = Buffer.from(await r.arrayBuffer());
      const d = crypto.createDecipheriv(
        "aes-256-gcm",
        key,
        raw.subarray(0, 12),
      );
      d.setAuthTag(raw.subarray(-16));
      const json = JSON.parse(
        Buffer.concat([d.update(raw.subarray(12, -16)), d.final()]),
      );
      assert.equal(json.nonce, nonce);
      if (bad) assert.ok(json.error || json.ok === false);
      if (op === "list") assert.notEqual((await post(body)).status, 200);
      return json;
    }
    assert.notEqual((await post(Buffer.alloc(64))).status, 200);
    const list = await call("list");
    assert.equal(list.files.length, 1);
    const { hash } = list.files[0];
    assert.equal(
      hash,
      crypto.createHash("sha256").update(b).digest("hex").toUpperCase(),
    );
    assert.equal((await call("get", { hash })).data, b.toString("base64"));
    const other = Buffer.from(
      "R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==",
      "base64",
    );
    const payload = {
      hash: crypto
        .createHash("sha256")
        .update(other)
        .digest("hex")
        .toUpperCase(),
      data: other.toString("base64"),
    };
    await call("put", { ...payload, path: "../escape.gif" }, true);
    assert.ok(
      (await call("put", { ...payload, path: "手机导入/动图.gif" })).ok,
    );
    assert.deepEqual(
      fs.readFileSync(path.join(root, "手机导入", "动图.gif")),
      other,
    );
    assert.equal((await call("list")).files.length, 2);
    console.log(
      "PASS list, GET, PUT, replay, bad key, private files, traversal, UTF-8",
    );
  } finally {
    session.close();
  }
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
