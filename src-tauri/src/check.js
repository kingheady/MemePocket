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
    for(const source of ["QQ","微信"]){
      const opts = await api("sources",{source});
      if(opts.length!==1)throw Error("candidate "+source);
      const a={mode:"quick",source,pick:opts[0]};
      const r=await api("transfer",{a});
      if(r.added!==1||r.failed!==0)throw Error(JSON.stringify(r));
      if((await api("transfer",{a})).skipped!==1)throw Error("duplicate");
    }
    const click = async text => {
      const b=Array.from(document.querySelectorAll("button")).find(el=>el.textContent.trim()===text);
      if(!b||b.disabled)throw Error("missing "+text);
      b.click();await new Promise(ok=>setTimeout(ok,180));
    };
    await click("批量导入");
    await click("Telegram");
    if(!document.querySelector('input[aria-label="贴纸包链接"]'))throw Error("TG form");
    document.querySelector(".transfer .top button").click();
    await new Promise(ok=>setTimeout(ok,100));
    await click("多端同步");
    if(!document.querySelector('input[aria-label="WebDAV 地址"]'))throw Error("DAV form");
    message+=" QQ, WeChat, Telegram and WebDAV forms,";
    message +=
      " image, IPC, folder, duplicate import, SQLite star, tag merge, hotkey=" +
      (await api("hotkey"));
  } catch (e) {
    message = "FAIL " + String(e);
  }
  await api("plugin:event|emit", { event: "check-result", payload: message });
})();

