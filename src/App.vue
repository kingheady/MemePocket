<script setup lang="ts">
import { computed, ref, onMounted, nextTick, watch } from "vue";
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Search,
  Plus,
  Star,
  Clock3,
  LayoutGrid,
  Folder,
  FolderOpen,
  RefreshCw,
  Minus,
  X,
  Maximize2,
  ArrowDownAZ,
  ArrowDownWideNarrow,
  ChevronDown,
  Upload,
  Cloud,
  Smartphone,
  PackageOpen,
  Trash2,
  CheckSquare,
  Check,
  RotateCcw,
} from "lucide-vue-next";
import Transfer from "./Transfer.vue";
import { score } from "./search";
type Item = {
  path: string;
  name: string;
  folder: string;
  hash: string;
  tags: string;
  fav: boolean;
  used: number;
  time: number;
};
type Library = {
  root: string;
  items: Item[];
  folders: string[];
  failed: number;
};
const win = getCurrentWindow();
const lib = ref<Library>({ root: "", folders: [], items: [], failed: 0 });
const tab = ref("all"),
  q = ref(""),
  alpha = ref(false),
  drag = ref(false),
  busy = ref(false),
  error = ref(""),
  notice = ref(""),
  hot = ref("Ctrl+Alt+M");
const transferring = ref(false);
async function transferred(folder: string) {
  await load();
  if (folder) select("dir:" + folder);
}
const modal = ref(""),
  target = ref<Item>(),
  input = ref(""),
  preview = ref<Item>(),
  search = ref<HTMLInputElement>(),
  edit = ref<HTMLInputElement>(),
  scroll = ref<HTMLElement>();
const selected = ref(-1),
  limit = ref(60);
let timer: number, tid: number;
const nav = [
  { id: "all", name: "全部表情", icon: LayoutGrid },
  { id: "fav", name: "我的收藏", icon: Star },
  { id: "recent", name: "最近使用", icon: Clock3 },
];
const dir = computed(() =>
  tab.value.startsWith("dir:") ? tab.value.slice(4) : "",
);
const title = computed(
  () =>
    nav.find((n) => n.id === tab.value)?.name ||
    dir.value.split("\\").pop() ||
    "未分类",
);
const results = computed(() => {
  const list = lib.value.items.filter((i) =>
    tab.value === "fav"
      ? i.fav
      : tab.value === "recent"
        ? i.used > 0
        : tab.value === "all" ||
          i.folder === dir.value ||
          (!!dir.value && i.folder.startsWith(dir.value + "\\")),
  );
  const query = q.value.trim();
  return list
    .map((i) => ({
      i,
      s: query ? score(query, i.name + " " + i.tags + " " + i.folder) : 1,
    }))
    .filter((x) => x.s > 0)
    .sort(
      (a, b) =>
        b.s - a.s ||
        (tab.value === "recent"
          ? b.i.used - a.i.used
          : alpha
            ? a.i.name.localeCompare(b.i.name, "zh-CN")
            : b.i.time - a.i.time),
    )
    .map((x) => x.i);
});
type TrashRow = { id: string; label: string; count: number };
const picking = ref(false),
  marked = ref(new Set<string>()),
  rows = ref<TrashRow[]>([]);
const purging = ref<TrashRow>(),
  folderTarget = ref("");
const pending = ref<Item[]>([]),
  removingFolder = ref(""),
  trashError = ref(""),
  trashBusy = ref(false);
function finishSelection() {
  marked.value.clear();
  picking.value = false;
}
watch([tab, q], finishSelection);
function tile(i: Item) {
  if (!picking.value) {
    act("copy", i);
    return;
  }
  if (marked.value.has(i.path)) marked.value.delete(i.path);
  else marked.value.add(i.path);
}
function askRemove(items: Item[], folder = "") {
  if (busy.value || trashBusy.value || (!items.length && !folder)) return;
  leave();
  pending.value = items;
  removingFolder.value = folder;
  trashError.value = "";
  modal.value = "remove";
}
function editFolder(folder: string) {
  if (busy.value || trashBusy.value) return;
  leave();
  folderTarget.value = folder;
  input.value = folder.split("\\").pop() || "";
  error.value = "";
  target.value = undefined;
  modal.value = "renameFolder";
  nextTick(() => edit.value?.select());
}
function askFolder(folder: string) {
  if (folder)
    askRemove(
      lib.value.items.filter(
        (i) => i.folder === folder || i.folder.startsWith(folder + "\\"),
      ),
      folder,
    );
}
function askMarked() {
  askRemove(results.value.filter((i) => marked.value.has(i.path)));
}
async function trash(op: "list" | "recycle" | "restore" | "purge", id = "") {
  if (trashBusy.value || busy.value) return;
  leave();
  trashBusy.value = true;
  trashError.value = "";
  if (op === "list") {
    purging.value = undefined;
    modal.value = "bin";
    rows.value = [];
  }
  try {
    const req = {
      root: lib.value.root,
      folder: op === "recycle" ? removingFolder.value : "",
      files:
        op === "recycle"
          ? pending.value.map((i) => ({ path: i.path, hash: i.hash }))
          : [],
    };
    rows.value = await invoke<TrashRow[]>("trash", { op, req, id });
    if (op === "purge") {
      purging.value = undefined;
      return;
    }
    if (op !== "list") {
      finishSelection();
      if (op === "recycle") {
        modal.value = "";
        if (removingFolder.value) select("all");
      }
      await load();
      message(
        op === "restore" ? "已恢复到原位置" : "已移入回收站，可在左侧恢复",
      );
    }
  } catch (e) {
    trashError.value = String(e);
    if (op !== "list") await load();
  } finally {
    trashBusy.value = false;
  }
}
const linking = ref(false);
const phoneIP = ref(""),
  addresses = ref<string[]>([]),
  pairInfo = ref(""),
  pairError = ref("");
let pairTimer = 0;
async function linkPhone(op = "open") {
  if (linking.value || busy.value) return;
  linking.value = true;
  error.value = "";
  pairError.value = "";
  try {
    const result = await invoke<{
      addresses: string[];
      address: string;
      code: string;
    } | null>("mobile_link", {
      op,
      ip: phoneIP.value,
      library: lib.value.root,
    });
    if (op === "open" && result) {
      addresses.value = result.addresses;
      phoneIP.value = addresses.value[0] || "";
      modal.value = "phone";
    } else if (op === "pair" && result) {
      pairInfo.value =
        result.address + " · " + result.code.match(/.{4}/g)?.join(" ");
      pairTimer = window.setTimeout(() => linkPhone("stop"), 600000);
    } else {
      clearTimeout(pairTimer);
      pairInfo.value = "";
      if (modal.value === "phone") modal.value = "";
      await load(true);
    }
  } catch (e) {
    if (modal.value === "phone") pairError.value = String(e);
    else error.value = String(e);
  } finally {
    linking.value = false;
  }
}
function message(s: string) {
  notice.value = s;
  clearTimeout(tid);
  tid = window.setTimeout(() => (notice.value = ""), 2600);
}
function leave() {
  clearTimeout(timer);
  preview.value = undefined;
}
function hover(i: Item) {
  leave();
  timer = window.setTimeout(() => (preview.value = i), 620);
}
watch([tab, q, alpha], () => {
  leave();
  selected.value = -1;
  limit.value = 60;
  if (scroll.value) scroll.value.scrollTop = 0;
});
function select(t: string) {
  tab.value = t;
  q.value = "";
  search.value?.focus();
}
async function load(refresh = false) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    lib.value = await invoke<Library>("library", { refresh });
    if (dir.value && !lib.value.folders.includes(dir.value)) select("all");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
async function act(op: string, i?: Item, paths: string[] = []) {
  if (busy.value) return;
  busy.value = true;
  leave();
  error.value = "";
  try {
    const value = await invoke<string>("action", {
      a: {
        op,
        path:
          op === "renameFolder" ? folderTarget.value : (i?.path ?? dir.value),
        hash: i?.hash ?? "",
        value: input.value,
        base: op === "renameFolder" ? lib.value.root : (i?.tags ?? ""),
        paths,
      },
    });
    if (op === "copy" || op === "file") {
      if (i) i.used = Date.now();
      modal.value = "";
      await win.hide();
      return;
    }
    if (op === "star" || op === "tags") {
      for (const x of lib.value.items)
        if (x.hash === i?.hash) {
          if (op === "star") x.fav = !x.fav;
          else x.tags = value;
        }
      if (op === "tags") {
        modal.value = "";
        message("标签已保存");
      }
      return;
    }
    if (op === "choose" && !value) return;
    if (op === "renameFolder") {
      finishSelection();
      message("文件夹已重命名");
    }
    modal.value = "";
    select(
      op === "folder" || op === "renameFolder"
        ? "dir:" + value
        : op === "import" && tab.value.startsWith("dir:")
          ? tab.value
          : "all",
    );
    busy.value = false;
    await load();
  } catch (e) {
    error.value = String(e);
    if (op === "renameFolder") return;
    modal.value = "";
    if (op === "import") {
      busy.value = false;
      const msg = error.value;
      await load();
      error.value = msg;
    }
  } finally {
    busy.value = false;
  }
}
function dialog(mode: string, i?: Item) {
  leave();
  target.value = i;
  modal.value = mode;
  input.value = i?.tags || "";
  nextTick(() => edit.value?.focus());
}
function key(e: KeyboardEvent) {
  if (e.isComposing || transferring.value || trashBusy.value) return;
  if (e.key === "Escape") {
    if (modal.value === "phone") {
      linkPhone("stop");
      return;
    }
    if (modal.value === "bin" && purging.value) {
      purging.value = undefined;
      trashError.value = "";
    } else if (modal.value) modal.value = "";
    else if (picking.value) finishSelection();
    else if (q.value) q.value = "";
    else win.hide();
    return;
  }
  if (modal.value) return;
  if (
    picking.value &&
    e.key === "Delete" &&
    !(e.target instanceof HTMLInputElement)
  ) {
    askMarked();
    return;
  }
  if (e.key === "F5") {
    e.preventDefault();
    load(true);
  }
  if (e.ctrlKey && e.key === "f") {
    e.preventDefault();
    search.value?.select();
  }
  if (e.target instanceof HTMLButtonElement && e.key === "Enter") return;
  if (e.key === "Enter" && results.value.length) {
    e.preventDefault();
    tile(results.value[Math.max(selected.value, 0)]);
  }
  if (["ArrowDown", "ArrowUp"].includes(e.key) && results.value.length) {
    e.preventDefault();
    selected.value = Math.max(
      0,
      Math.min(
        results.value.length - 1,
        selected.value + (e.key === "ArrowDown" ? 1 : -1),
      ),
    );
    limit.value = Math.max(limit.value, selected.value + 1);
    nextTick(() =>
      document.querySelector(".chosen")?.scrollIntoView({ block: "nearest" }),
    );
  }
}
onMounted(async () => {
  window.addEventListener("keydown", key);
  win.listen("wake", () => {
    leave();
    if (!modal.value) {
      search.value?.select();
      load();
    }
  });
  win.onDragDropEvent(({ payload: p }) => {
    drag.value = !modal.value && (p.type === "over" || p.type === "enter");
    if (p.type === "drop" && modal.value === "batch")
      window.dispatchEvent(
        new CustomEvent("favorite-drop", { detail: p.paths }),
      );
    if (p.type === "drop" && !modal.value) act("import", undefined, p.paths);
  });
  search.value?.focus();
  load();
  hot.value = await invoke<string>("hotkey");
});
</script>
<template>
  <div class="frame" @contextmenu.prevent>
    <aside>
      <div class="brand" data-tauri-drag-region>
        <svg width="30" height="30" viewBox="0 0 32 32">
          <path
            d="M3 13 5 3l8 5h6l8-5 2 10v9q-13 14-26 0Z"
            fill="currentColor"
          />
          <path
            d="M10 14v3m12-3v3M12 21q4 4 8 0"
            stroke="white"
            stroke-linecap="round"
            stroke-width="2.5"
            fill="none"
          /></svg
        >表情口袋
      </div>
      <button
        v-for="n in nav"
        :class="{ on: tab === n.id }"
        @click="select(n.id)"
      >
        <component :is="n.icon" />{{ n.name }}
      </button>
      <div class="cap">
        文件夹<button @click="dialog('folder')" title="新建文件夹">
          <Plus />
        </button>
      </div>
      <div class="folders">
        <button
          v-for="d in ['', ...lib.folders]"
          :title="d ? d + ' · 右键重命名或删除' : '未分类'"
          :class="{ on: tab === 'dir:' + d }"
          @click="select('dir:' + d)"
          @contextmenu.prevent="d && editFolder(d)"
          :style="{
            paddingLeft: 12 + Math.min(3, d.split('\\').length - 1) * 12 + 'px',
          }"
        >
          <Folder /><span>{{ d.split("\\").pop() || "未分类" }}</span>
        </button>
      </div>
      <button :disabled="busy || linking" @click="linkPhone()">
        <Smartphone />{{ linking ? "互连窗口已打开" : "手机互连" }}
      </button>
      <button @click="trash('list')" :disabled="busy"><Trash2 />回收站</button>
      <button @click="dialog('batch')" :disabled="busy">
        <PackageOpen />从外部导入
      </button>
      <button @click="dialog('sync')" :disabled="busy">
        <Cloud />多端同步
      </button>
      <button
        class="root"
        :title="lib.root + ' · 切换图库'"
        @click="act('choose')"
      >
        <FolderOpen /><span>{{ lib.root.split("\\").pop() || "切换图库" }}</span
        ><ChevronDown />
      </button>
    </aside>
    <main>
      <header data-tauri-drag-region @dblclick.self="win.toggleMaximize()">
        <button @click="win.minimize()" title="最小化"><Minus /></button
        ><button @click="win.toggleMaximize()" title="最大化">
          <Maximize2 /></button
        ><button @click="win.hide()" title="隐藏至托盘"><X /></button>
      </header>
      <div class="tools">
        <label
          ><Search /><input
            ref="search"
            v-model="q"
            placeholder="搜索表情、标签或心情"
            maxlength="80"
          /><button v-if="q" @click="q = ''"><X /></button
          ><kbd v-else>Ctrl F</kbd></label
        >
        <button class="primary" @click="act('import')"><Plus />导入</button>
      </div>
      <div class="bar">
        <strong>{{ title }}</strong><small>{{ results.length }}</small>
        <div class="space"></div>
        <template v-if="picking">
          <button
            @click="
              marked =
                marked.size === results.length
                  ? new Set()
                  : new Set(results.map((i) => i.path))
            "
          >
            {{ marked.size === results.length ? "清空" : "全选" }}
          </button>
          <button
            class="red"
            :disabled="!marked.size || busy"
            @click="askMarked"
          >
            删除 ({{ marked.size }})
          </button>
          <button @click="finishSelection">取消</button>
        </template>
        <template v-else>
          <button
            v-if="dir"
            title="删除当前文件夹和所有子目录"
            @click="askFolder(dir)"
            :disabled="busy"
          >
            <Trash2 />删除文件夹
          </button>
          <button
            v-if="results.length"
            @click="
              picking = true;
              leave();
            "
            :disabled="busy"
          >
            <CheckSquare />多选
          </button>
          <button @click="load(true)" title="重新扫描图库 (F5)">
            <RefreshCw :class="{ spin: busy }" />
          </button>
          <button
            v-if="tab !== 'recent'"
            @click="alpha = !alpha"
            title="切换排序"
          >
            <component :is="alpha ? ArrowDownAZ : ArrowDownWideNarrow" />{{
              alpha ? "名称" : "最新"
            }}
          </button>
        </template>
      </div>
      <div
        class="gallery"
        ref="scroll"
        @scroll="
          leave();
          if (
            scroll &&
            scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 160
          )
            limit += 60;
        "
      >
        <div class="tiles" v-if="results.length">
          <article
            v-for="(i, k) in results.slice(0, limit)"
            :key="i.path"
            :class="{
              chosen: k === selected,
              marked: picking && marked.has(i.path),
            }"
            @click="tile(i)"
            @contextmenu.prevent="dialog('tags', i)"
            @mouseenter="!picking && hover(i)"
            @mouseleave="leave"
          >
            <img
              :src="convertFileSrc(i.path)"
              loading="lazy"
              :alt="i.name"
              draggable="false"
            />
            <span v-if="picking" class="mark"
              ><Check v-if="marked.has(i.path)" :size="15"
            /></span>
            <button
              v-else
              :class="{ saved: i.fav }"
              @click.stop="act('star', i)"
              @mouseenter="leave"
              :title="i.fav ? '取消收藏' : '收藏'"
            >
              <Star :fill="i.fav ? 'currentColor' : 'none'" />
            </button>
          </article>
        </div>
        <div v-else class="empty">
          <svg width="152" height="112" viewBox="0 0 152 112" fill="none">
            <g
              transform="rotate(-13 60 60)"
              stroke="#33312c"
              stroke-width="2.6"
              stroke-linejoin="round"
            >
              <rect
                x="26"
                y="25"
                width="75"
                height="73"
                rx="13"
                fill="#ffbca6"
              />
              <path d="M36 65l18-14 14 11 8-6 14 15" stroke-linecap="round" />
              <circle cx="45" cy="42" r="5" fill="white" />
            </g>
            <g
              transform="rotate(10 95 58)"
              stroke="#33312c"
              stroke-width="2.6"
              stroke-linejoin="round"
            >
              <path
                d="M58 35Q58 21 72 21H116Q130 21 130 35V75L110 96H72Q58 96 58 82Z"
                fill="#ffe29b"
              />
              <path d="M110 96V84Q110 75 119 75H130" fill="white" />
              <path
                d="M81 45v7m23-7v7M79 62q14 18 29-1"
                stroke-width="4"
                stroke-linecap="round"
              />
            </g>
            <path
              d="M117 13l3-8m7 11 7-7m-1 14 9-3"
              stroke="#f46a41"
              stroke-width="3"
              stroke-linecap="round"
            />
          </svg>
          <template v-if="busy"><b>正在读取图库…</b></template>
          <template v-else-if="!lib.items.length"
            ><b>把表情拖到这里</b>
            <p>支持 PNG、JPG、GIF、WebP 和 BMP</p>
            <button class="outline" @click="act('choose')">
              <FolderOpen />打开已有图库
            </button></template
          >
          <template v-else
            ><b>{{
              q
                ? "没有找到相关表情"
                : tab === "fav"
                  ? "点击表情右上角的星标收藏"
                  : tab === "recent"
                    ? "复制过的表情会出现在这里"
                    : "这个文件夹还是空的"
            }}</b
            ><button class="outline" @click="select('all')">
              查看全部表情
            </button></template
          >
        </div>
      </div>
      <footer>
        <span :title="lib.root">{{
          error ||
          notice ||
          (lib.failed
            ? "有 " + lib.failed + " 项无法读取，请检查云盘"
            : !hot
              ? "快捷键不可用，可从托盘或再次运行打开"
              : "单击复制 · 右键编辑标签")
        }}</span><kbd v-if="hot">{{ hot.split("+").join(" + ") }}</kbd>
      </footer>
    </main>
    <div class="zoom" v-if="preview">
      <img :src="convertFileSrc(preview.path)" /><span>{{ preview.name }}</span>
    </div>
    <div v-if="drag" class="drop">
      <Upload />松开导入到{{ dir || "图库根目录" }}
    </div>
    <div class="shade" v-if="modal === 'phone'">
      <section class="trashBox" role="dialog" aria-modal="true">
        <div class="bar">
          <strong>手机互连</strong>
          <div class="space"></div>
          <button :disabled="linking" @click="linkPhone('stop')"><X /></button>
        </div>
        <template v-if="!pairInfo">
          <p>
            连接同一个可信 Wi-Fi。持有配对码的设备可以读取和添加当前图库的图片。
          </p>
          <p class="help">{{ lib.root }}</p>
          <select v-if="addresses.length" v-model="phoneIP">
            <option v-for="ip in addresses" :key="ip">{{ ip }}</option>
          </select>
          <p v-else>未检测到局域网，请连接 Wi-Fi 后重试。</p>
          <button
            class="primary"
            :disabled="linking || !phoneIP"
            @click="linkPhone('pair')"
          >
            生成配对码
          </button>
        </template>
        <template v-else
          ><p>在手机端点击「互连电脑」，输入地址和配对码。10 分钟内有效。</p>
          <p style="font: bold 18px monospace">{{ pairInfo }}</p>
          <button
            class="primary"
            :disabled="linking"
            @click="linkPhone('stop')"
          >
            结束互连并刷新图库
          </button></template
        >
        <p v-if="pairError" class="red">{{ pairError }}</p>
      </section>
    </div>
    <Transfer
      v-else-if="modal === 'sync' || modal === 'batch'"
      :sync="modal === 'sync'"
      :root="lib.root"
      @close="modal = ''"
      @working="transferring = $event"
      @changed="transferred"
    />
    <div
      v-else-if="modal === 'bin' || modal === 'remove'"
      class="shade"
      @mousedown.self="!trashBusy && (modal = '')"
    >
      <section class="trashBox" role="dialog" aria-modal="true">
        <div class="bar">
          <strong>{{
            modal === "bin"
              ? "回收站"
              : removingFolder
                ? "删除文件夹？"
                : "删除表情？"
          }}</strong>
          <div class="space"></div>
          <button :disabled="trashBusy" @click="modal = ''"><X /></button>
        </div>
        <template v-if="modal === 'remove'">
          <p v-if="removingFolder">
            将「{{ removingFolder }}」及其所有子文件夹移到回收站，共
            {{ pending.length }} 张表情。包含搜索结果之外的图片。
          </p>
          <p v-else>将 {{ pending.length }} 张表情移到回收站。</p>
          <div class="samples">
            <img
              v-for="i in pending.slice(0, 5)"
              :key="i.path"
              :src="convertFileSrc(i.path)"
              :alt="i.name"
            />
          </div>
          <p class="help">
            只移动当前图库内的文件。可在左侧回收站恢复。云盘客户端可能同步这次移动，WebDAV
            不会删除远端副本。
          </p>
          <div class="actions">
            <div class="space"></div>
            <button :disabled="trashBusy" @click="modal = ''">取消</button
            ><button
              class="danger"
              :disabled="trashBusy"
              @click="trash('recycle')"
            >
              {{ trashBusy ? "正在移动…" : "移入回收站" }}
            </button>
          </div>
        </template>
        <template v-else-if="purging">
          <p>
            永久删除「{{ purging.label }}」{{
              purging.count > 1 ? "等" : ""
            }}这一批内容？共 {{ purging.count }} 张表情。
          </p>
          <p class="help">
            {{ new Date(Number(purging.id)).toLocaleString() }} ·
            删除后无法恢复，也不会进入 Windows 回收站。WebDAV 远端副本会保留。
          </p>
          <div class="actions">
            <div class="space"></div>
            <button
              :disabled="trashBusy"
              @click="
                purging = undefined;
                trashError = '';
              "
            >
              取消</button
            ><button
              class="danger"
              :disabled="trashBusy"
              @click="trash('purge', purging.id)"
            >
              {{ trashBusy ? "正在删除…" : "确认永久删除" }}
            </button>
          </div>
        </template>
        <template v-else>
          <p class="help">
            按批次恢复或永久删除。回收站保存在当前图库内，文件仍占用磁盘空间。
          </p>
          <div v-for="r in rows" :key="r.id" class="binRow">
            <div>
              <b :title="r.label">{{ r.label }}</b><small
                >{{ new Date(Number(r.id)).toLocaleString() }} ·
                {{ r.count }} 张</small
              >
            </div>
            <button :disabled="trashBusy" @click="trash('restore', r.id)">
              <RotateCcw />恢复</button
            ><button
              class="red"
              :disabled="trashBusy"
              @click="
                purging = r;
                trashError = '';
              "
            >
              永久删除
            </button>
          </div>
          <p v-if="!rows.length && !trashError">
            {{ trashBusy ? "正在读取…" : "回收站是空的" }}
          </p>
        </template>
        <p v-if="trashError" role="alert" class="red">{{ trashError }}</p>
      </section>
    </div>
    <div class="shade" v-else-if="modal" @mousedown.self="modal = ''">
      <form @submit.prevent="act(modal, target)">
        <div class="bar">
          <strong>{{
            modal === "renameFolder"
              ? "重命名文件夹"
              : target
                ? "编辑标签"
                : "新建文件夹"
          }}</strong>
          <div class="space"></div>
          <button type="button" @click="modal = ''"><X /></button>
        </div>
        <img v-if="target" :src="convertFileSrc(target.path)" />
        <p>
          {{
            modal === "renameFolder"
              ? folderTarget
              : target
                ? target.name
                : "所在位置 · " + (dir || "图库根目录")
          }}
        </p>
        <input
          v-model="input"
          ref="edit"
          :maxlength="target ? 2000 : 80"
          :placeholder="
            target ? '用空格分隔，例如 猫猫 无语 摸鱼' : '文件夹名称'
          "
        />
        <p v-if="modal === 'renameFolder' && error" role="alert" class="red">
          {{ error }}
        </p>
        <div class="actions">
          <button
            v-if="modal === 'renameFolder'"
            type="button"
            class="red"
            :disabled="busy"
            @click="askFolder(folderTarget)"
          >
            删除文件夹
          </button>
          <button
            v-if="target"
            type="button"
            class="red"
            title="删除表情"
            @click="askRemove([target])"
          >
            <Trash2 />删除
          </button>
          <button v-if="target" type="button" @click="act('file', target)">
            复制原文件
          </button>
          <div class="space"></div>
          <button type="button" @click="modal = ''">取消</button
          ><button class="primary" :disabled="busy">
            {{ modal === "renameFolder" ? "重命名" : "保存" }}
          </button>
        </div>
      </form>
    </div>
  </div>
</template>
