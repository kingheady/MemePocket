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
    const click = async (text) => {
      const b = Array.from(document.querySelectorAll("button")).find(
        (el) => el.textContent.trim() === text,
      );
      if (!b || b.disabled) throw Error("missing " + text);
      b.click();
      await new Promise((ok) => setTimeout(ok, 180));
    };
    await click("从外部导入");
    const wait = async (pred, label) => {
      for (let n = 0; n < 15; n++) {
        if (pred()) return;
        await new Promise((r) => setTimeout(r, 120));
      }
      throw Error(
        label + " " + document.querySelector(".favorites")?.innerText,
      );
    };
    for (const source of ["QQ", "微信"]) {
      if (source !== "QQ") await click(source);
      await wait(
        () =>
          document.querySelector(".favorites select") &&
          !document.querySelector(".transfer fieldset").disabled,
        "accounts",
      );
      await click("读取表情");
      await wait(
        () => document.querySelectorAll(".tilesFav img").length === 2,
        "previews",
      );
      if (document.querySelectorAll(".tilesFav .picked").length !== 1)
        throw Error("new-only");
      await click("清空");
      await click("全选新增");
      await click("导入表情口袋（1）");
      await wait(
        () =>
          document
            .querySelector(".favorites [role=status]")
            ?.innerText.includes("已导入表情口袋 1 张"),
        "import",
      );
      await click("读取表情");
      await wait(
        () =>
          document.querySelectorAll(".tilesFav button:disabled").length === 2 &&
          !document.querySelector(".transfer fieldset").disabled,
        "dedup",
      );
    }
    const v2 = await api("library", { refresh: false });
    if (
      v2.items.length !== 4 ||
      !["QQ", "微信"].every((source) =>
        v2.items.some((i) => i.folder === source),
      )
    )
      throw Error("destination");
    const z = document.createElement("canvas");
    z.width = 48;
    z.height = 48;
    const ctx = z.getContext("2d");
    ctx.fillStyle = "#675321";
    ctx.fillRect(0, 0, 48, 48);
    const grid = await api("discover_favorites", {
      job: {
        source: "微信",
        mode: "grid",
        images: [z.toDataURL(), z.toDataURL()],
      },
    });
    if (grid.items.length !== 1 || grid.repeated !== 1)
      throw Error("grid dedup");
    message +=
      " account selection, original previews, selective import, grid and dedup,";
    await click("Telegram");
    if (!document.querySelector('input[aria-label="贴纸包链接"]'))
      throw Error("TG form");
    document.querySelector(".transfer .top button").click();
    await new Promise((ok) => setTimeout(ok, 100));
    await click("多端同步");
    if (!document.querySelector('input[aria-label="WebDAV 地址"]'))
      throw Error("DAV form");
    message += " QQ, WeChat, Telegram and WebDAV forms,";
    message +=
      " image, IPC, folder, duplicate import, SQLite star, tag merge, hotkey=" +
      (await api("hotkey"));
  } catch (e) {
    message = "FAIL " + String(e);
  }
  await api("plugin:event|emit", { event: "check-result", payload: message });
})();
