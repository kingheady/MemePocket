const el = (id) => document.getElementById(id);
window.pocket.options().then(({ addresses, root }) => {
  el("root").textContent = root || "请从表情口袋打开此窗口";
  for (const ip of addresses) el("ip").add(new Option(ip, ip));
  if (!addresses.length || !root) {
    el("start").disabled = true;
    el("start").textContent = !root
      ? "请从表情口袋打开"
      : "未检测到局域网，请连接 Wi-Fi 后重新打开";
  }
});
el("done").onclick = () => window.close();
el("start").onclick = async () => {
  el("start").disabled = true;
  try {
    const { address, code } = await window.pocket.pair(el("ip").value);
    el("addr").textContent = address;
    el("code").textContent = code.match(/.{4}/g).join(" ");
    el("setup").hidden = true;
    el("paired").hidden = false;
    const end = Date.now() + 600000;
    function tick() {
      let t = Math.ceil((end - Date.now()) / 1000);
      if (t <= 0) return window.close();
      el("time").textContent =
        "剩余 " +
        Math.floor(t / 60) +
        " 分 " +
        (t % 60) +
        " 秒 · 关闭窗口即断开";
    }
    tick();
    setInterval(tick, 1000);
  } catch (e) {
    el("error").textContent = e.message;
    el("start").disabled = false;
  }
};
