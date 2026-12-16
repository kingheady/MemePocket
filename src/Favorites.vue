<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Check,
  ClipboardPaste,
  ScanLine,
  RefreshCw,
  FolderOpen,
} from "lucide-vue-next";
const props = defineProps<{ source: string }>();
const emit = defineEmits<{
  working: [v: boolean];
  changed: [folder: string];
}>();
type Account = { key: string; label: string; scope: string };
type Item = { id: string; known: boolean; format: string };
type Listing = { items: Item[]; unreadable: number; repeated: number };
const accounts = ref<Account[]>([]),
  key = ref(""),
  working = ref(false),
  fault = ref(""),
  note = ref(""),
  list = ref<Listing>();
const chosen = ref(new Set<string>()),
  thumbs = ref<Record<string, string>>({}),
  page = ref(0);
const panel = ref(""),
  rows = ref(3),
  cols = ref(5),
  gap = ref(4);
const candidates = computed(
  () => list.value?.items.filter((x) => !x.known) || [],
);
const visible = computed(
  () => list.value?.items.slice(page.value * 18, (page.value + 1) * 18) || [],
);
const dim = (n: number) => Math.min(12, Math.max(1, Math.round(+n || 1)));
const inset = computed(() => Math.min(30, Math.max(0, +gap.value || 0)) / 100);
let epoch = 0;
async function task(f: () => Promise<void>) {
  if (working.value) return;
  working.value = true;
  emit("working", true);
  fault.value = "";
  note.value = "";
  try {
    await f();
  } catch (e) {
    fault.value = String(e);
  } finally {
    working.value = false;
    emit("working", false);
  }
}
async function find(locate = false) {
  await task(async () => {
    accounts.value = await invoke<Account[]>("accounts", {
      source: props.source,
      locate,
    });
    key.value = locate
      ? (
          accounts.value.find((x) => x.scope.includes("自选")) ||
          accounts.value[0]
        )?.key || ""
      : accounts.value[0]?.key || "";
  });
}
function reset() {
  epoch++;
  list.value = undefined;
  panel.value = "";
  chosen.value = new Set();
  thumbs.value = {};
  page.value = 0;
  note.value = "";
  fault.value = "";
}
watch(key, reset);
watch(visible, async (items) => {
  const run = ++epoch;
  const queue = items.slice();
  async function next() {
    while (queue.length && epoch === run) {
      const x = queue.shift()!;
      if (thumbs.value[x.id]) continue;
      try {
        const data = await invoke<string>("favorite_thumb", {
          id: x.id,
          source: props.source,
        });
        if (epoch === run) thumbs.value[x.id] = data;
      } catch {
        if (epoch === run) {
          thumbs.value[x.id] = "failed";
          chosen.value.delete(x.id);
        }
      }
    }
  }
  await Promise.all([next(), next(), next()]);
});
async function read(mode: string, extra: Record<string, unknown> = {}) {
  await task(async () => {
    const data = await invoke<Listing>("discover_favorites", {
      job: { source: props.source, mode, key: key.value, ...extra },
    });
    reset();
    list.value = data;
    selectAll(true);
  });
}
function selectAll(on: boolean) {
  chosen.value = new Set(
    on
      ? candidates.value
          .filter((x) => thumbs.value[x.id] !== "failed")
          .map((x) => x.id)
      : [],
  );
}
function toggle(i: Item) {
  if (chosen.value.has(i.id)) chosen.value.delete(i.id);
  else chosen.value.add(i.id);
}
async function commit() {
  await task(async () => {
    const result = await invoke<{
      added: number;
      skipped: number;
      failed: number;
      folder: string;
    }>("commit_favorites", {
      job: { source: props.source, ids: [...chosen.value] },
    });
    note.value =
      "已导入表情口袋 " +
      result.added +
      " 张 · 重复 " +
      result.skipped +
      " 张 · 失败 " +
      result.failed +
      " 张";
    if (!result.failed) {
      list.value?.items.forEach((x) => {
        if (chosen.value.has(x.id)) x.known = true;
      });
      chosen.value.clear();
    }
    emit("changed", result.added ? result.folder : "");
  });
}
function screenshot() {
  task(async () => {
    const data = await invoke<string>("panel_image");
    reset();
    panel.value = data;
  });
}
async function split() {
  const img = new Image();
  img.src = panel.value;
  try {
    await img.decode();
  } catch {
    fault.value = "无法读取面板截图";
    return;
  }
  const w = img.naturalWidth / dim(cols.value),
    h = img.naturalHeight / dim(rows.value);
  if (w < 8 || h < 8) {
    fault.value = "截图太小，请检查行列数";
    return;
  }
  const images: string[] = [];
  const cv = document.createElement("canvas"),
    ctx = cv.getContext("2d")!;
  cv.width = Math.round(w * (1 - inset.value * 2));
  cv.height = Math.round(h * (1 - inset.value * 2));
  for (let y = 0; y < dim(rows.value); y++)
    for (let x = 0; x < dim(cols.value); x++) {
      ctx.clearRect(0, 0, cv.width, cv.height);
      ctx.drawImage(
        img,
        (x + inset.value) * w,
        (y + inset.value) * h,
        w * (1 - 2 * inset.value),
        h * (1 - 2 * inset.value),
        0,
        0,
        cv.width,
        cv.height,
      );
      images.push(cv.toDataURL("image/png"));
    }
  await read("grid", { images });
}
function drop(e: Event) {
  if (!working.value)
    read("drop", { files: (e as CustomEvent<string[]>).detail });
}
function paste(e: ClipboardEvent) {
  if (!working.value && !(e.target instanceof HTMLInputElement)) {
    e.preventDefault();
    read("paste");
  }
}
onMounted(() => {
  find();
  window.addEventListener("favorite-drop", drop);
  window.addEventListener("paste", paste);
});
onUnmounted(() => {
  epoch++;
  window.removeEventListener("favorite-drop", drop);
  window.removeEventListener("paste", paste);
  invoke("clear_favorites").catch(() => {});
});
</script>
<template>
  <div class="favorites">
    <div class="heading">
      从{{ source }}收藏导入<span>保存到表情口袋 / {{ source }}</span>
    </div>
    <div class="row">
      <select v-if="accounts.length" v-model="key" aria-label="选择本机账号">
        <option v-for="a in accounts" :value="a.key">
          {{ a.label }} · {{ a.scope }}
        </option>
      </select>
      <span class="muted" v-else>{{
        working ? "读取中…" : "没有发现本机账号的表情目录"
      }}</span>
      <button
        class="outlineBtn"
        @click="find()"
        title="重新查找账号"
        aria-label="重新查找账号"
      >
        <RefreshCw />
      </button>
      <button class="outlineBtn" @click="find(true)" title="选择客户端账号目录">
        <FolderOpen />定位账号
      </button>
      <button v-if="key" class="outlineBtn" @click="read('account')">
        <RefreshCw />读取表情
      </button>
    </div>
    <p v-if="!list && !panel">
      仅显示本机可读的自定义表情或缓存，可能与收藏面板不同。也可直接拖入{{
        source
      }}原图，或复制后按 Ctrl + V。
    </p>
    <div class="row extras">
      <button @click="read('paste')"><ClipboardPaste />粘贴原图</button
      ><button @click="screenshot"><ScanLine />粘贴截图切图</button>
    </div>
    <p v-if="!list && !panel">
      截图切图仅保留静态画面。请先截取紧贴表情网格边缘的区域，不含聊天内容、昵称和工具栏。
    </p>
    <template v-if="panel">
      <div class="split">
        <img :src="panel" />
        <div
          :style="{
            gridTemplateColumns: 'repeat(' + dim(cols) + ',1fr)',
            gridTemplateRows: 'repeat(' + dim(rows) + ',1fr)',
          }"
        >
          <i
            v-for="i in dim(cols) * dim(rows)"
            :style="{ clipPath: 'inset(' + inset * 100 + '%)' }"
          ></i>
        </div>
      </div>
      <div class="row controls">
        行<input
          aria-label="行"
          v-model.number="rows"
          type="number"
          min="1"
          max="12"
        />列<input
          aria-label="列"
          v-model.number="cols"
          type="number"
          min="1"
          max="12"
        />内缩 %<input
          aria-label="内缩百分比"
          v-model.number="gap"
          type="number"
          min="0"
          max="30"
        /><button class="primary" @click="split">切图预览</button>
      </div>
    </template>
    <template v-if="list">
      <p v-if="!list.items.length" class="hint">
        没有可读原图。请在{{
          source
        }}打开收藏面板，复制表情，或截取网格后点「粘贴截图切图」。加密文件和未下载的收藏无法直接读取。
      </p>
      <template v-else>
        <div class="row select">
          <span>已选 {{ chosen.size }} / {{ list.items.length }} 张</span
          ><button @click="selectAll(true)">全选新增</button
          ><button @click="selectAll(false)">清空</button>
        </div>
        <div class="tilesFav">
          <button
            v-for="i in visible"
            :key="i.id"
            :class="{ picked: chosen.has(i.id) }"
            :aria-pressed="chosen.has(i.id)"
            :disabled="i.known || thumbs[i.id] === 'failed'"
            @click="toggle(i)"
          >
            <img
              v-if="thumbs[i.id] && thumbs[i.id] !== 'failed'"
              :src="thumbs[i.id]"
              alt="表情预览"
            /><span v-else>{{
              thumbs[i.id] === "failed" ? "无预览" : "…"
            }}</span>
            <b v-if="i.known">已有</b
            ><b v-else-if="chosen.has(i.id)"><Check /></b
            ><small v-if="i.format === 'gif'">GIF</small>
          </button>
        </div>
        <div class="row pager" v-if="list.items.length > 18">
          <button :disabled="!page" @click="page--">上一页</button
          >{{ page + 1 }} / {{ Math.ceil(list.items.length / 18)
          }}<button
            :disabled="(page + 1) * 18 >= list.items.length"
            @click="page++"
          >
            下一页
          </button>
        </div>
      </template>
      <div class="row select end">
        <span class="muted"
          >已有 {{ list.items.length - candidates.length }} · 来源重复
          {{ list.repeated }} · 不可读 {{ list.unreadable }}</span
        >
        <button
          class="primary"
          v-if="list.items.length"
          :disabled="!chosen.size || working"
          @click="commit"
        >
          导入表情口袋（{{ chosen.size }}）
        </button>
      </div>
    </template>
    <div role="status" :class="{ warn: fault }" v-if="fault || note || working">
      {{ fault || note || "正在处理…" }}
    </div>
  </div>
</template>
<style scoped>
.heading,
.row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.heading {
  font-weight: 600;
  justify-content: space-between;
  margin: 10px 0 12px;
}
.heading span,
.muted,
p,
.select span,
.pager {
  font-size: 12px;
  font-weight: 400;
  color: #757571;
  line-height: 1.6;
}
.muted,
.select span {
  flex: 1;
}
select {
  min-width: 0;
  flex: 1;
  border: 1px solid #deddd8;
  border-radius: 8px;
  height: 36px;
  padding: 0 7px;
  background: white;
  color: #333;
  font-size: 13px;
}
button {
  font-size: 13px;
  gap: 5px;
  padding: 8px;
}
.outlineBtn {
  border: 1px solid #deddd8;
}
.extras {
  margin: 10px 0;
}
.extras button {
  flex: 1;
  background: #f6f5f2;
}
.extras button:hover {
  background: #ffebe3;
}
.tilesFav {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 6px;
}
.tilesFav button {
  position: relative;
  aspect-ratio: 1;
  overflow: hidden;
  background: #f5f4f1;
  padding: 3px;
  min-width: 0;
}
.tilesFav img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.tilesFav .picked {
  box-shadow: inset 0 0 0 2px var(--accent);
}
.tilesFav b,
.tilesFav small {
  position: absolute;
  background: #423f3bdb;
  color: white;
  font-size: 10px;
  border-radius: 5px;
  padding: 2px 4px;
  top: 3px;
  right: 3px;
}
.tilesFav .picked b {
  background: var(--accent);
  padding: 1px;
}
.tilesFav b svg {
  width: 14px;
  height: 14px;
  display: block;
}
.tilesFav small {
  top: auto;
  right: auto;
  left: 3px;
  bottom: 3px;
}
.pager {
  justify-content: center;
}
.end {
  margin-top: 12px;
}
.primary {
  height: 36px;
  padding: 0 13px;
}
.hint,
[role="status"] {
  padding: 10px;
  background: #f6f6f4;
  border-radius: 8px;
  font-size: 13px;
  margin: 10px 0;
}
.warn {
  color: #ba421e;
}
.split {
  display: table;
  position: relative;
  margin: 10px auto;
  max-width: 100%;
}
.split img {
  max-width: 100%;
  max-height: 200px;
  display: block;
}
.split div {
  position: absolute;
  inset: 0;
  display: grid;
}
.split i {
  background: #fa73271c;
  box-shadow: inset 0 0 0 1px #e85932;
}
.controls {
  font-size: 12px;
}
.controls input {
  border: 1px solid #ddd;
  border-radius: 6px;
  width: 55px;
  height: 32px;
  padding: 4px;
}
.controls button {
  margin-left: auto;
}
</style>
