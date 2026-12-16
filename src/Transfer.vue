<script setup lang="ts">
import { ref, watch, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  X,
  FolderOpen,
  FileArchive,
  Cloud,
  RefreshCw,
  CheckCircle2,
  TriangleAlert,
  Download,
} from "lucide-vue-next";
import Favorites from "./Favorites.vue";
const active = ref(false);
function pending(v: boolean) {
  active.value = v;
  emit("working", v);
}
const props = defineProps<{ sync: boolean; root: string }>();
const emit = defineEmits<{
  close: [];
  changed: [folder: string];
  working: [v: boolean];
}>();
const source = ref("QQ"),
  paths = ref<string[]>([]),
  chosen = ref(""),
  running = ref(false),
  note = ref(""),
  error = ref(""),
  summary = ref("");
const url = ref(localStorage.getItem("dav.url") || ""),
  user = ref(localStorage.getItem("dav.user") || ""),
  password = ref("");
const link = ref(""),
  token = ref("");
type Report = {
  added: number;
  failed: number;
  skipped: number;
  uploaded: number;
  folder: string;
  info: string;
};
let off: UnlistenFn | undefined;
onMounted(async () => {
  off = await listen<string>("transfer-progress", (e) => {
    note.value = e.payload;
  });
});
onUnmounted(() => off?.());
async function find() {
  if (props.sync || source.value !== "Telegram") {
    paths.value = [];
    return;
  }
  const from = source.value;
  paths.value = [];
  chosen.value = "";
  try {
    const result = await invoke<string[]>("sources", { source: from });
    if (source.value === from) {
      paths.value = result;
      chosen.value = result[0] || "";
    }
  } catch (e) {
    error.value = String(e);
  }
}
watch(
  source,
  () => {
    summary.value = "";
    error.value = "";
    find();
  },
  { immediate: true },
);
function close() {
  if (!running.value && !active.value) emit("close");
}
async function start(mode: string) {
  if (running.value) return;
  running.value = true;
  emit("working", true);
  summary.value = "";
  error.value = "";
  note.value = "正在准备…";
  const dav = props.sync;
  try {
    const r = await invoke<Report | null>("transfer", {
      a: {
        mode,
        source: source.value,
        pick: chosen.value,
        link: dav ? url.value.trim() : link.value.trim(),
        user: dav ? user.value.trim() : "",
        secret: dav ? password.value : mode === "telegram" ? token.value : "",
      },
    });
    if (!r) return;
    if (dav) {
      localStorage.setItem("dav.url", url.value.trim());
      localStorage.setItem("dav.user", user.value.trim());
    }
    summary.value =
      mode === "probe"
        ? r.info
        : dav
          ? "上传 " + r.uploaded + " 张，下载 " + r.added + " 张。" + r.info
          : "新增 " +
            r.added +
            " 张，重复 " +
            r.skipped +
            " 张，未导入 " +
            r.failed +
            " 项。" +
            r.info;
    if (mode !== "probe") {
      emit("changed", r.folder.replaceAll("/", "\\"));
      if (!dav) await find();
    }
  } catch (e) {
    error.value = String(e);
    if (mode !== "probe") emit("changed", "");
  } finally {
    running.value = false;
    emit("working", false);
  }
}
</script>
<template>
  <div class="shade" @mousedown.self="close">
    <section
      class="transfer"
      :class="{ client: !sync && source !== 'Telegram' }"
      role="dialog"
      aria-modal="true"
      :aria-label="sync ? '多端同步' : '从外部导入'"
    >
      <div class="top">
        <strong>{{ sync ? "多端同步" : "从外部导入" }}</strong><button
          title="关闭"
          @click="close"
          :disabled="running"
        >
          <X />
        </button>
      </div>
      <fieldset :disabled="running || active">
        <template v-if="sync">
          <h4><Cloud /> WebDAV</h4>
          <p>
            双向合并图片、文件夹、标签和收藏。同名异图都会保留，不传播删除，删过的图片可能重新出现。
          </p>
          <div class="path" :title="root">当前图库 · {{ root }}</div>
          <input
            autocomplete="off"
            placeholder="https://服务器/专用目录/"
            aria-label="WebDAV 地址"
            v-model="url"
          />
          <div class="line">
            <input
              autocomplete="off"
              placeholder="账号"
              v-model="user"
              aria-label="账号"
            /><input
              type="password"
              autocomplete="new-password"
              placeholder="应用密码"
              aria-label="应用密码"
              v-model="password"
            />
          </div>
          <p>
            两台电脑填写同一地址，分别点同步。测试连接会建立 MemePocket-v1
            目录。仅记住地址和账号。
          </p>
          <div class="line end">
            <button class="plain" :disabled="!url" @click="start('probe')">
              测试连接</button
            ><button class="primary" :disabled="!url" @click="start('dav')">
              <RefreshCw />立即同步
            </button>
          </div>
        </template>
        <template v-else>
          <div class="segments">
            <button
              v-for="s in ['QQ', '微信', 'Telegram']"
              :class="{ active: s === source }"
              @click="source = s"
            >
              {{ s }}
            </button>
          </div>
          <template v-if="source === 'Telegram'">
            <h4>贴纸包链接</h4>
            <input
              v-model="link"
              placeholder="https://t.me/addstickers/…"
              aria-label="贴纸包链接"
            />
            <input
              type="password"
              v-model="token"
              autocomplete="new-password"
              placeholder="Telegram Bot Token"
              aria-label="Telegram Bot Token"
            />
            <p>
              令牌仅用于向 Telegram
              请求贴纸，关闭后清空。动态和视频贴纸只取静态预览。
            </p>
            <button
              class="primary wide"
              :disabled="!link || !token"
              @click="start('telegram')"
            >
              <Download />导入贴纸包
            </button>
          </template>
          <Favorites
            v-if="source !== 'Telegram'"
            :key="source"
            :source="source"
            @working="pending"
            @changed="(folder) => emit('changed', folder)"
          />
          <template v-if="source === 'Telegram' && paths.length">
            <h4>
              {{ source === "Telegram" ? "上次使用的目录" : "本机表情目录" }}
            </h4>
            <select v-model="chosen" :title="chosen" aria-label="本机表情目录">
              <option v-for="p in paths" :value="p">{{ p }}</option>
            </select>
            <button class="primary wide" @click="start('quick')">
              <Download />导入表情口袋
            </button>
          </template>
          <div class="rule"></div>
          <div class="line">
            <button class="plain wide" @click="start('folder')">
              <FolderOpen />选择图片目录</button
            ><button class="plain wide" @click="start('zip')">
              <FileArchive />选择 ZIP
            </button>
          </div>
          <p>
            递归读取所选目录中的图片，按内容去重并归入「{{
              source
            }}」分类。仅选择表情专用目录。不会读取聊天数据库或解密缓存。
          </p>
        </template>
      </fieldset>
      <div
        class="feedback"
        v-if="running || error || summary"
        :class="{ bad: error }"
        role="status"
      >
        <RefreshCw class="spin" v-if="running" /><TriangleAlert
          v-else-if="error"
        /><CheckCircle2 v-else />{{ running ? note : error || summary }}
      </div>
    </section>
  </div>
</template>
<style scoped>
.transfer.client {
  width: min(520px, 94vw);
}
.transfer {
  background: white;
  padding: 22px 24px;
  border-radius: 15px;
  width: 434px;
  max-height: calc(100vh - 36px);
  overflow: auto;
  box-shadow: 0 20px 80px #27221b20;
}
fieldset {
  border: 0;
  margin: 0;
  padding: 0;
  min-width: 0;
}
fieldset:disabled {
  opacity: 0.65;
  pointer-events: none;
}
.line,
.top,
.segments,
h4,
.feedback {
  display: flex;
  align-items: center;
  gap: 9px;
}
.top {
  justify-content: space-between;
  margin: 0 0 16px;
}
.top button {
  padding: 5px;
}
.end {
  justify-content: flex-end;
}
.segments {
  padding: 4px;
  background: #f4f4f2;
  border-radius: 10px;
  margin-bottom: 19px;
  gap: 2px;
}
.segments button {
  flex: 1;
  color: #72716e;
}
.segments .active {
  background: white;
  color: #262422;
  box-shadow: 0 1px 4px #26181015;
  font-weight: 600;
}
h4 {
  margin: 12px 0 9px;
  font-size: 14px;
}
h4 svg,
.feedback svg {
  width: 17px;
  height: 17px;
  flex: none;
}
p,
.path {
  font-size: 12px;
  line-height: 1.7;
  color: #73706c;
  margin: 9px 0 13px;
}
.path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
input,
select {
  height: 38px;
  width: 100%;
  border: 1px solid #e2e0db;
  border-radius: 8px;
  padding: 0 10px;
  margin-bottom: 9px;
  font-size: 13px;
  background: #fff;
  color: #353331;
}
input:focus {
  border-color: #ef8465;
}
.plain {
  border: 1px solid #deddd8;
}
.wide {
  width: 100%;
}
.rule {
  height: 1px;
  background: #eee;
  margin: 18px 0;
}
.feedback {
  padding: 10px;
  border-radius: 8px;
  font-size: 13px;
  color: #25634c;
  background: #eff8f2;
  overflow-wrap: anywhere;
}
.bad {
  background: #fff1e8;
  color: #a14427;
}
</style>
