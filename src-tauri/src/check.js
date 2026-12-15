(async () => {
  const api = window.__TAURI_INTERNALS__.invoke;
  let message = "PASS";
  try {
    const l = await api("library", { refresh: true });
    const i = l.items[0],
      image = document.querySelector("article img");
    if (!i || !image || !image.naturalWidth)
      throw Error("image: " + document.body.innerText + " " + image?.src);
    const call = (op, data) =>
      api("action", { a: { op, path: i.path, hash: i.hash, ...data } });
    await call("star", {});
    await call("tags", { value: "猫猫 开心" });
    await call("tags", { value: "摸鱼" });
    await api("action", { a: { op: "folder", value: "工作" } });
    await api("action", {
      a: { op: "import", path: "工作", paths: [i.path, i.path] },
    });
    const v = await api("library", { refresh: false });
    if (
      v.items.length !== 2 ||
      !v.items.every(
        (j) => j.fav && j.tags.includes("摸鱼") && j.tags.includes("开心"),
      )
    )
      throw Error(JSON.stringify(v));
    message +=
      " image, IPC, folder, duplicate import, SQLite star, tag merge, hotkey=" +
      (await api("hotkey"));
  } catch (e) {
    message = "FAIL " + String(e);
  }
  await api("plugin:event|emit", { event: "check-result", payload: message });
})();
