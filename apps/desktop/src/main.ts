import "./styles.css";
import { api, type AppOverview, type DaySummary, type DigestPeriod, type DigestRecord, type MemoEntry } from "./api";
import { paintLake } from "./lake";
import { renderSafeMarkdown } from "./markdown";

const paths: Record<string, string> = {
  book: "M12 6Q7 2 2 5v14q5-3 10 0 5-3 10 0V5q-5-3-10 1v13",
  calendar:
    "M5 5h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V7q0-2 2-2ZM7 3v4m10-4v4M3 10h18M8 14h1m3 0h1m3 0h1m-9 3h1m3 0h1",
  search: "M17.5 10.5a7 7 0 1 1-14 0 7 7 0 1 1 14 0ZM16 16l5 5",
  lock: "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM7 10V7a5 5 0 0 1 10 0v3m-5 4v3",
  settings:
    "M3 6h4m4 0h10M3 12h10m4 0h4M3 18h5m4 0h9M11 6a2 2 0 1 0-4 0 2 2 0 1 0 4 0Zm6 6a2 2 0 1 0-4 0 2 2 0 1 0 4 0Zm-5 6a2 2 0 1 0-4 0 2 2 0 1 0 4 0Z",
  prev: "M15 5l-7 7 7 7",
  next: "M9 5l7 7-7 7",
  down: "M5 9l7 7 7-7",
  share:
    "M12 14V2m-4 4 4-4 4 4M6 9H5q-2 0-2 2v8q0 2 2 2h14q2 0 2-2v-8q0-2-2-2h-1",
  more: "M5 12a.6.6 0 1 1-1.2 0 .6.6 0 1 1 1.2 0Zm7.6 0a.6.6 0 1 1-1.2 0 .6.6 0 1 1 1.2 0Zm7.6 0a.6.6 0 1 1-1.2 0 .6.6 0 1 1 1.2 0Z",
  dawn: "M2 17h20M6 17a6 6 0 1 1 12 0M12 4v3M5 8l2 2m10 0 2-2M7 21h10",
  sun: "M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m6 2 1-1m1 7h2m-4 6 1 1m-7 1v2m-6-4-1 1m-1-7H2m4-6L5 5",
  moon: "M21 14a9 9 0 1 1-11-11A9 9 0 0 0 21 14Z",
  close: "M6 6l12 12M6 18 18 6",
  copy: "M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2ZM4 16q-1 0-1-2V5q0-2 2-2h9q2 0 2 1",
  trash:
    "M3 6h18M9 6V3h6v3M5 6l1 13q0 2 2 2h8q2 0 2-2l1-13M10 10v7m4-7v7",
  eye: "M2 12Q12-3 22 12 12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z",
  hide: "M3 3l18 18M9 6q7-2 13 6l-3 4M5 8l-3 4q7 9 13 6",
  check: "M4 12l5 5L20 6",
  arrow: "M3 12h18m-7-7 7 7-7 7",
  back: "M21 12H3m7-7-7 7 7 7",
  file: "M4 5q0-2 2-2h8l6 6v10q0 2-2 2H6q-2 0-2-2ZM14 3v6h6M8 13h8m-8 4h6",
  shield: "M12 2 3 6v5q0 7 9 11 9-4 9-11V6l-9-4ZM8 12l3 3 5-6",
  key: "M7.5 15.5a5.5 5.5 0 1 0 0-11 5.5 5.5 0 0 0 0 11ZM21 2l-9.6 9.6M15.5 7.5l3 3L22 7l-3-3",
  folder:
    "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
  pause: "M7 5h3v14H7zM14 5h3v14h-3z",
  play: "M6 4l14 8-14 8V4z",
  layers: "M12 3 2 8l10 5 10-5-10-5ZM2 13l10 5 10-5M2 18l10 5 10-5",
  edit: "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4 12.5-12.5Z",
};

const icon = (name: string, width = 18) =>
  `<svg width="${width}" height="${width}" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name] || ""}"/></svg>`;

const seal =
  '<svg class="seal" aria-hidden="true" viewBox="0 0 48 48"><path fill="currentColor" d="M39 3Q46 3 46 11L45 38Q45 45 37 45L9 46Q2 46 2 38L3 10Q3 3 10 3Z"/><path fill="#fff4e3" d="M9 14q7-1 14 6v18q-5-6-14-6zm16 6q5-6 14-6v18q-9 0-14 6z"/><circle fill="#fff4e3" cx="24" cy="12" r="4.3"/></svg>';

const btn = (action: string, title: string, inside: string, classes = "", extra = "") =>
  `<button type="button" class="${classes}" data-act="${action}" title="${esc(title)}" aria-label="${esc(title)}" ${extra}>${inside}</button>`;

const ib = (action: string, title: string, name: string, classes = "", extra = "") =>
  btn(action, title, icon(name), `icon ${classes}`, extra);

const esc = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

const $ = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s);

function loadNum(key: string, fallback: number): number {
  const v = Number(localStorage.getItem(key));
  return Number.isFinite(v) ? v : fallback;
}

const media = window.matchMedia("(prefers-color-scheme: dark)");
const themeLabels = ["跟随系统", "浅色", "深色"];
const monthNames = [
  "一月",
  "二月",
  "三月",
  "四月",
  "五月",
  "六月",
  "七月",
  "八月",
  "九月",
  "十月",
  "十一月",
  "十二月",
];

let theme = loadNum("km.theme", 0);
let dark = media.matches;
let sizeIdx = loadNum("km.size", 1);
let songFont = localStorage.getItem("km.song") === "1";
let showDraft = localStorage.getItem("km.draft") === "1";
let hideNoise = localStorage.getItem("km.hideNoise") !== "0";

const BROWSER_NAMES = new Set([
  "google chrome",
  "safari",
  "arc",
  "firefox",
  "microsoft edge",
  "brave browser",
  "orion",
  "dia",
  "zen",
]);

function isLegacyNoiseEntry(e: MemoEntry): boolean {
  const trimmed = e.editedText.trim();
  if (!trimmed) {
    const stripped = (e.rawText || "")
      .replaceAll("[⌘V]", "")
      .replaceAll("[⌘Z]", "")
      .replaceAll("[⌘⇧Z]", "")
      .replaceAll("[⌘X]", "")
      .replaceAll("[⌘⌫]", "")
      .replaceAll("[⌥⌫]", "")
      .replaceAll("[⌦]", "")
      .replaceAll("⌫", "")
      .replace(/\s+/g, "");
    return stripped.length < 4;
  }
  if (BROWSER_NAMES.has(e.appName.toLowerCase()) && trimmed.length === 1 && trimmed.charCodeAt(0) < 128) {
    return true;
  }
  return false;
}

function formatContextTitle(e: MemoEntry): string | null {
  const raw = e.windowTitle?.trim();
  if (!raw || raw.toLowerCase() === e.appName.toLowerCase()) return null;
  const cleaned = raw
    .replace(/\s+[-—]\s+(Google Chrome|Safari|Arc|Mozilla Firefox|Microsoft Edge|Brave)$/i, "")
    .trim();
  if (!cleaned || cleaned.toLowerCase() === e.appName.toLowerCase()) return null;
  return cleaned;
}

let overview: AppOverview | null = null;
let days: DaySummary[] = [];
let dayPreviewCache = new Map<string, string>();
let selectedDayKey = todayKey();
let calendarYear = new Date().getFullYear();
let calendarMonth = new Date().getMonth() + 1;
let dayEntries: MemoEntry[] = [];
let allDigests: DigestRecord[] = [];
let activeDigestPeriod: DigestPeriod = "day";
let dayDigestCollapsed = false;
let activeSource = "全部";
let view: "read" | "month" | "digest" = "read";
let setupAutostart = true;
let busy = false;

let searchQuery = "";
let searchAppFilter = "全部";
let searchItems: MemoEntry[] = [];
let searchDigestItems: DigestRecord[] = [];

const DIGEST_PERIOD_META: { id: DigestPeriod; label: string; unit: string }[] = [
  { id: "day", label: "日整理", unit: "日" },
  { id: "week", label: "周整理", unit: "周" },
  { id: "month", label: "月整理", unit: "月" },
  { id: "year", label: "年整理", unit: "年" },
];

function digestCliSample(): string {
  const d = todayKey();
  return `keymemo digest pending --json\nkeymemo digest sources day ${d}\ncat summary.md | keymemo digest save day ${d} --title "今日手记"`;
}
let searchTimer: number | undefined;
let toastTimer: number | undefined;

const bar = document.getElementById("bar")!;
const page = document.getElementById("page")!;
const panel = document.getElementById("panel") as HTMLDialogElement;
const toast = document.getElementById("toast")!;

const resizeObserver = new ResizeObserver((list) => {
  list.forEach(({ target }) => {
    if (target instanceof HTMLCanvasElement) paintLake(target, dark);
  });
});

function todayKey(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function parseDayKey(dayKey: string): { year: number; month: number; day: number; weekday: string } {
  const [y, m, d] = dayKey.split("-").map(Number);
  const dt = new Date(y, (m || 1) - 1, d || 1);
  const wk = "星期" + "日一二三四五六"[dt.getDay()];
  return { year: y || new Date().getFullYear(), month: m || 1, day: d || 1, weekday: wk };
}

function shiftDayKey(dayKey: string, deltaDays: number): string {
  const { year, month, day } = parseDayKey(dayKey);
  const dt = new Date(year, month - 1, day + deltaDays);
  return `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, "0")}-${String(dt.getDate()).padStart(2, "0")}`;
}

function localHM(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "00:00";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

function localHour(iso: string): number {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? 0 : d.getHours();
}

function isCover(): boolean {
  if (!overview) return true;
  return overview.vaultState !== "initialized" || !overview.unlocked;
}

function say(text: string): void {
  window.clearTimeout(toastTimer);
  toast.textContent = text;
  toast.className = "open";
  toastTimer = window.setTimeout(() => {
    toast.className = "";
  }, 2200);
}

function applyTypographyAndTheme(): void {
  dark = theme === 2 || (theme === 0 && media.matches);
  document.documentElement.classList.toggle("night", dark);
  document.body.classList.toggle("song", songFont);
  document.body.style.setProperty("--read", `${[15, 17, 20][sizeIdx] ?? 17}px`);
  document.querySelectorAll<HTMLCanvasElement>(".ink").forEach((c) => paintLake(c, dark));
}

media.addEventListener("change", applyTypographyAndTheme);

function statusSummary(ov: AppOverview): { dot: string; label: string } {
  if (ov.vaultState === "uninitialized") return { dot: "", label: "本地加密手记" };
  if (ov.vaultState === "corruptMissingMeta") return { dot: "warn", label: "缺少 vault.meta" };
  if (ov.secureInputActive) return { dot: "warn", label: "密码框自动跳过" };
  if (ov.isPaused || ov.captureStatus.state === "paused") return { dot: "paused", label: "记录已暂停" };
  if (ov.captureStatus.state === "permissionRequired") return { dot: "warn", label: "需要系统权限" };
  if (ov.captureStatus.state === "running") return { dot: "", label: "后台静默记录中" };
  if (ov.captureStatus.state === "unsupportedPlatform") return { dot: "paused", label: "仅阅读模式" };
  return { dot: "warn", label: "记录未启动" };
}

function renderBar(): void {
  const isMac = overview?.platform === "macos";
  bar.className = isMac ? "macos" : "";
  bar.setAttribute("data-tauri-drag-region", "");

  const st = overview ? statusSummary(overview) : { dot: "", label: "" };
  const statusHint =
    overview && overview.vaultState === "initialized"
      ? `<small><i class="live-dot ${st.dot}"></i>${esc(st.label)}</small>`
      : "";
  const brand = `<div class="brand" data-tauri-drag-region>${seal}<span>KeyMemo</span>${statusHint}</div>`;

  if (isCover()) {
    bar.innerHTML = brand + ib("color", "切换明暗外观", dark ? "sun" : "moon");
    return;
  }

  bar.innerHTML =
    brand +
    `<nav>${btn("read", "按日阅读", icon("book", 16) + "日读", view === "read" ? "active" : "")}${btn(
      "month",
      "按月回看",
      icon("calendar", 16) + "月历",
      view === "month" ? "active" : ""
    )}${btn(
      "digest",
      "日 / 周 / 月 / 年整理",
      icon("layers", 16) + "整理",
      view === "digest" ? "active" : ""
    )}</nav>` +
    `<div class="tools">${btn(
      "search",
      "查找手记 ⌘K",
      icon("search", 17) + "<span>搜索</span><kbd>⌘ K</kbd>",
      "find"
    )}${ib("lock", "锁定档案 ⌘L", "lock")}${ib("prefs", "设置", "settings")}</div>`;
}

function refresh(preserveScroll = false): void {
  const prevScroll = page.scrollTop;
  resizeObserver.disconnect();
  document.body.classList.toggle("opening", isCover());
  renderBar();

  if (!overview) {
    page.innerHTML = "";
    return;
  }

  if (overview.vaultState === "corruptMissingMeta") {
    renderCorruptCover();
  } else if (overview.vaultState === "uninitialized") {
    renderSetupCover();
  } else if (!overview.unlocked) {
    renderUnlockCover();
  } else if (view === "month") {
    renderMonth();
  } else if (view === "digest") {
    renderDigestView();
  } else {
    renderDay();
  }

  applyTypographyAndTheme();
  document.querySelectorAll<HTMLCanvasElement>(".ink").forEach((el) => resizeObserver.observe(el));
  page.scrollTop = preserveScroll ? prevScroll : 0;
}

function coverStatusLine(ov: AppOverview): string {
  const st = statusSummary(ov);
  const countPart =
    ov.sessionCapturedCount > 0 ? ` · 本次已录 ${ov.sessionCapturedCount} 段` : "";
  return `<div class="status-row" id="cover-status"><i class="live-dot ${st.dot}"></i><span>${esc(st.label + countPart)}</span></div>`;
}

function renderCorruptCover(): void {
  if (!overview) return;
  page.innerHTML = `<canvas class="ink cover" aria-hidden="true"></canvas>
    <form id="corrupt-form">${seal}
      <h1>缺少 vault.meta</h1>
      <p>目录里已有历史密文，但找不到元数据文件。为防止覆盖数据，已暂停初始化。</p>
      ${btn("reveal-vault", "打开档案目录", icon("folder", 17) + "打开档案目录", "primary")}
    </form>`;
}

function renderSetupCover(): void {
  const field = (id: string, name: string) =>
    `<label class="field"><input id="${id}" autocomplete="off" type="password" placeholder="${name}" aria-label="${name}" required>${ib(
      "eye:" + id,
      "显示密码",
      "eye"
    )}</label>`;

  page.innerHTML = `<canvas class="ink cover" aria-hidden="true"></canvas>
    <form id="setup-form" autocomplete="off">${seal}
      <h1>给手记设个密码</h1>
      <p>平时在后台静默记录，不用输密码；打开翻看时再解锁。换电脑只需同步档案目录。</p>
      ${field("pw1", "设置主密码（非空即可）")}
      ${field("pw2", "再输入一次")}
      <div class="cover-opt">
        <span>开机自动启动</span>
        ${btn(
          "setup-autostart",
          "开机自动启动",
          "<i></i>",
          `toggle ${setupAutostart ? "on" : ""}`,
          `role="switch" aria-checked="${setupAutostart}"`
        )}
      </div>
      <output role="alert" id="auth-err"></output>
      <button class="primary" type="submit" ${busy ? "disabled" : ""}>${
        busy ? "正在创建…" : "开始记录"
      } ${icon("arrow", 17)}</button>
    </form>`;

  $("#pw1")?.focus();
  const form = $("#setup-form") as HTMLFormElement;
  form.oninput = () => {
    const out = $("#auth-err");
    if (out) out.textContent = "";
  };
  form.onsubmit = async (ev) => {
    ev.preventDefault();
    if (busy) return;
    const pw1 = ($("#pw1") as HTMLInputElement).value;
    const pw2 = ($("#pw2") as HTMLInputElement).value;
    const out = $("#auth-err")!;
    if (!pw1) {
      out.textContent = "密码不能为空。";
      return;
    }
    if (pw1 !== pw2) {
      out.textContent = "两次输入不同，请再确认一次。";
      ($("#pw2") as HTMLInputElement).select();
      return;
    }
    busy = true;
    (form.querySelector("button[type=submit]") as HTMLButtonElement).disabled = true;
    try {
      overview = await api.initVault(pw1, setupAutostart);
      await syncUnlockedState();
      refresh();
      say("已开启静默记录");
    } catch (err) {
      out.textContent = String(err);
      (form.querySelector("button[type=submit]") as HTMLButtonElement).disabled = false;
    } finally {
      busy = false;
    }
  };
}

function renderUnlockCover(): void {
  if (!overview) return;
  const needsPerm = overview.captureStatus.state === "permissionRequired";
  page.innerHTML = `<canvas class="ink cover" aria-hidden="true"></canvas>
    <form id="unlock-form" autocomplete="off">${seal}
      <h1>欢迎回来</h1>
      ${coverStatusLine(overview)}
      <label class="field">
        <input id="unlock-pw" autocomplete="off" type="password" placeholder="输入主密码翻开手记" aria-label="主密码" required>
        ${ib("eye:unlock-pw", "显示密码", "eye")}
      </label>
      <output role="alert" id="auth-err"></output>
      <button class="primary" type="submit" ${busy ? "disabled" : ""}>${
        busy ? "正在解锁…" : "解锁"
      } ${icon("arrow", 17)}</button>
      ${needsPerm ? btn("perm-guide", "授予系统权限", "授予系统权限以开始记录", "inline") : ""}
    </form>`;

  $("#unlock-pw")?.focus();
  const form = $("#unlock-form") as HTMLFormElement;
  form.oninput = () => {
    const out = $("#auth-err");
    if (out) out.textContent = "";
  };
  form.onsubmit = async (ev) => {
    ev.preventDefault();
    if (busy) return;
    const pw = ($("#unlock-pw") as HTMLInputElement).value;
    const out = $("#auth-err")!;
    if (!pw) {
      out.textContent = "请输入密码。";
      return;
    }
    busy = true;
    const submitBtn = form.querySelector("button[type=submit]") as HTMLButtonElement;
    submitBtn.disabled = true;
    try {
      overview = await api.unlockVault(pw);
      await syncUnlockedState();
      refresh();
    } catch (err) {
      out.textContent = String(err);
      submitBtn.disabled = false;
      ($("#unlock-pw") as HTMLInputElement).select();
    } finally {
      busy = false;
    }
  };
}

function dayAppNames(entries: MemoEntry[]): string[] {
  const seen = new Set<string>();
  const names = ["全部"];
  for (const e of entries) {
    if (e.appName && !seen.has(e.appName)) {
      seen.add(e.appName);
      names.push(e.appName);
    }
  }
  return names;
}

function renderTabsHtml(which: string, value: string, list: string[]): string {
  return `<div class="tabs">${list
    .map((label) =>
      btn(
        `${which}:${encodeURIComponent(label)}`,
        `筛选 ${label}`,
        esc(label),
        value === label ? "chosen" : "",
        `aria-pressed="${label === value}"`
      )
    )
    .join("")}</div>`;
}

function renderPermissionBar(): string {
  if (!overview || overview.captureStatus.state !== "permissionRequired") return "";
  return `<div class="perm-bar">
    <div><strong>还需要系统授权</strong>，才能在后台静默记录。在 macOS「系统与 App 保护覆盖」中点击左下角 <strong>+</strong> 添加 KeyMemo，授权后点「重启生效」。</div>
    <div class="perm-btns">
      ${btn("open-perm:accessibility", "打开系统设置", "打开系统设置")}
      ${btn("reveal-app", "在访达定位", "在访达定位")}
      ${btn("retry-capture", "重新检测", "重新检测")}
      ${btn("restart-app", "重启 KeyMemo 使系统权限生效", "重启生效", "primary")}
    </div>
  </div>`;
}

function renderDay(): void {
  const { year, month, day, weekday } = parseDayKey(selectedDayKey);
  const isToday = selectedDayKey === todayKey();
  const hasEntries = dayEntries.length > 0;
  const endDisabled = hasEntries ? "" : "disabled";
  const apps = dayAppNames(dayEntries);
  if (!apps.includes(activeSource)) activeSource = "全部";

  page.innerHTML = `<div class="landscape"><canvas class="ink" aria-hidden="true"></canvas><div class="measure day-head">
    <div class="date">
      <h1>${month}<small>月</small>${day}<small>日</small></h1>
      <div class="arrows">${ib("prev-day", "前一天", "prev")}${ib("next-day", "后一天", "next", "", isToday ? "disabled" : "")}</div>
    </div>
    <div class="date-sub">${year} 年<i></i>${weekday}${isToday ? "<i></i>今天" : btn("today", "回到今天", "回到今天", "inline")}</div>
  </div></div>
  <div class="measure">
    ${renderPermissionBar()}
    <div id="day-digest-slot">${renderDayDigestCardHtml()}</div>
    <div id="filters">
      ${renderTabsHtml("source", activeSource, apps)}
      <div class="share">${btn("share", "导出这一天", icon("share", 16) + "导出", "", endDisabled)}${ib("daymenu", "当日操作", "more")}</div>
    </div>
    <div id="text"></div>
  </div>`;

  renderDayText();
}

function findDigest(period: DigestPeriod, periodKey: string): DigestRecord | undefined {
  return allDigests.find((d) => d.period === period && d.periodKey === periodKey);
}

function digestPeriodLabel(period: DigestPeriod): string {
  return DIGEST_PERIOD_META.find((m) => m.id === period)?.label ?? period;
}

function formatDigestKeyHeading(period: DigestPeriod, periodKey: string): string {
  if (period === "day") {
    const { year, month, day, weekday } = parseDayKey(periodKey);
    return `${year} 年 ${month} 月 ${day} 日 · ${weekday}`;
  }
  if (period === "week") {
    const [y, w] = periodKey.split("-W");
    return `${y} 年 第 ${Number(w)} 周`;
  }
  if (period === "month") {
    const [y, m] = periodKey.split("-");
    return `${y} 年 ${Number(m)} 月`;
  }
  return `${periodKey} 年度`;
}

function formatDigestMarkdownExport(d: DigestRecord): string {
  const heading = d.title ? `# ${d.periodKey} · ${d.title}` : `# ${d.periodKey}`;
  const tagsLine = d.tags.length ? `\n\n${d.tags.map((t) => `#${t}`).join(" ")}` : "";
  return `${heading}${tagsLine}\n\n${d.content}\n`;
}

function renderDayDigestCardHtml(): string {
  const dg = findDigest("day", selectedDayKey);
  if (!dg) return "";
  const idKey = `${dg.period}:${dg.periodKey}`;
  const tagsHtml = dg.tags.length
    ? `<div class="digest-tags">${dg.tags.map((t) => `<span class="digest-tag">#${esc(t)}</span>`).join("")}</div>`
    : "";
  return `<aside class="day-digest">
    <div class="day-digest-head">
      <div class="day-digest-title">
        <span class="digest-badge">日整理</span>
        ${dg.title ? `<strong>${esc(dg.title)}</strong>` : ""}
      </div>
      <div class="digest-ops">
        ${ib(
          "toggle-day-digest",
          dayDigestCollapsed ? "展开整理" : "收起整理",
          "down",
          dayDigestCollapsed ? "collapsed-chevron" : ""
        )}
        ${ib("copy-digest:" + idKey, "复制整理", "copy")}
        ${ib("edit-digest:" + idKey, "编辑整理", "edit")}
        ${ib("ask-del-digest:" + idKey, "删除整理", "trash")}
      </div>
    </div>
    ${dayDigestCollapsed ? "" : `${tagsHtml}<div class="md-body">${renderSafeMarkdown(dg.content)}</div>`}
  </aside>`;
}

function renderDigestView(): void {
  const periodCounts = new Map<DigestPeriod, number>();
  for (const m of DIGEST_PERIOD_META) periodCounts.set(m.id, 0);
  for (const d of allDigests) {
    periodCounts.set(d.period, (periodCounts.get(d.period) ?? 0) + 1);
  }
  const items = allDigests.filter((d) => d.period === activeDigestPeriod);
  const tabsHtml = `<div class="tabs">${DIGEST_PERIOD_META.map((m) => {
    const count = periodCounts.get(m.id) ?? 0;
    const label = count > 0 ? `${m.unit} · ${count}` : m.unit;
    return btn(
      `dperiod:${m.id}`,
      m.label,
      esc(label),
      activeDigestPeriod === m.id ? "chosen" : "",
      `aria-pressed="${activeDigestPeriod === m.id}"`
    );
  }).join("")}</div>`;

  const cardsHtml = items
    .map((d) => {
      const idKey = `${d.period}:${d.periodKey}`;
      const tagsHtml = d.tags.length
        ? `<div class="digest-tags">${d.tags.map((t) => `<span class="digest-tag">#${esc(t)}</span>`).join("")}</div>`
        : "";
      const jumpDayBtn =
        d.period === "day"
          ? btn("open-day:" + d.periodKey, "查看当日原记", "查看原记", "inline")
          : "";
      return `<article class="digest-card" id="digest-${esc(d.period)}-${esc(d.periodKey)}">
        <div class="digest-card-meta">
          <span class="digest-badge">${esc(digestPeriodLabel(d.period))}</span>
          <span>${esc(formatDigestKeyHeading(d.period, d.periodKey))}</span>
          ${d.generator ? `<span>· ${esc(d.generator)}</span>` : ""}
          ${jumpDayBtn}
        </div>
        <div class="digest-card-head">
          <h2>${esc(d.title || d.periodKey)}</h2>
          <div class="digest-ops">
            ${ib("copy-digest:" + idKey, "复制整理", "copy")}
            ${ib("export-digest:" + idKey, "导出 Markdown", "share")}
            ${ib("edit-digest:" + idKey, "编辑整理", "edit")}
            ${ib("ask-del-digest:" + idKey, "删除整理", "trash")}
          </div>
        </div>
        ${tagsHtml}
        <div class="md-body">${renderSafeMarkdown(d.content)}</div>
      </article>`;
    })
    .join("");

  const emptyHtml = `<div class="empty">
    ${icon("layers", 32)}
    <h3>还没有${esc(digestPeriodLabel(activeDigestPeriod))}</h3>
    <p>KeyMemo 本身不内置模型，可通过 CLI 交由你信任的外部 AI 定时读取素材并加密写回：</p>
    <div class="digest-empty-cli">${esc(digestCliSample())}</div>
    ${btn("copy-digest-cli", "复制整理命令", icon("copy", 15) + "复制整理命令", "inline")}
  </div>`;

  page.innerHTML = `<div class="digest-wrap">
    <div class="digest-head">
      <h1>整理手记</h1>
      ${tabsHtml}
    </div>
    ${items.length ? `<div class="digest-list">${cardsHtml}</div>` : emptyHtml}
  </div>`;
}

function renderDayText(): void {
  const textEl = $("#text");
  if (!textEl) return;
  const list = dayEntries
    .filter((e) => (activeSource === "全部" || e.appName === activeSource) && (!hideNoise || !isLegacyNoiseEntry(e)))
    .slice()
    .sort((a, b) => new Date(b.timestamp).getTime() - new Date(a.timestamp).getTime());
  const periods: [string, string, number, number][] = [
    ["夜晚", "moon", 18, 24],
    ["午后", "sun", 12, 18],
    ["上午", "sun", 9, 12],
    ["清晨", "dawn", 0, 9],
  ];

  const html = periods
    .map(([name, sym, start, end]) => {
      const rows = list.filter((e) => {
        const h = localHour(e.timestamp);
        return h >= start && h < end;
      });
      if (!rows.length) return "";
      return `<section><h2>${icon(sym, 19)}${name}</h2>${rows
        .map((e, idx) => {
          const prev = idx > 0 ? rows[idx - 1] : null;
          const ctxTitle = formatContextTitle(e);
          const prevCtxTitle = prev ? formatContextTitle(prev) : null;
          const isCont =
            prev !== null &&
            prev.appName === e.appName &&
            prevCtxTitle === ctxTitle &&
            Math.abs(new Date(prev.timestamp).getTime() - new Date(e.timestamp).getTime()) <= 20000;
          const text = e.editedText.trim() ? esc(e.editedText) : "<span style='color:var(--dim)'>(已清空)</span>";
          const hasDraft = e.hadEdits && e.rawText && e.rawText !== e.editedText;
          const ctxTooltip = [ctxTitle, e.contextUrl].filter(Boolean).join(" · ");
          return `<article id="row-${esc(e.id)}"${isCont ? ' class="cont"' : ""}>
            <div class="meta"><time>${localHM(e.timestamp)}</time><span title="${esc(e.appName)}">${esc(e.appName)}</span></div>
            <div class="body">
              ${ctxTitle && !isCont ? `<div class="ctx-line" title="${esc(ctxTooltip)}">${esc(ctxTitle)}</div>` : ""}
              <p>${text}</p>
              ${
                hasDraft
                  ? `<details ${showDraft ? "open" : ""}><summary>${icon("down", 12)}初稿</summary><p>${esc(e.rawText)}</p></details>`
                  : ""
              }
            </div>
            <div class="per">${ib("copy:" + e.id, "复制这段", "copy")}${ib("entry:" + e.id, "更多操作", "more")}</div>
          </article>`;
        })
        .join("")}</section>`;
    })
    .join("");

  textEl.innerHTML =
    html ||
    `<div class="empty">${icon("book", 32)}<h3>${
      activeSource === "全部" ? "这一天还没有手记" : `这一天没有来自「${esc(activeSource)}」的手记`
    }</h3><p>${
      activeSource === "全部"
        ? "照常在任意应用打字，停顿或回车后会自动收录到这里。"
        : "试试切换其他应用或查看全部。"
    }</p>${
      activeSource === "全部"
        ? btn("month", "查看月历", "翻看其他日期", "inline")
        : btn("source:" + encodeURIComponent("全部"), "显示全部", "显示全部", "inline")
    }</div>`;
}

function renderMonth(): void {
  const firstOfMonth = new Date(calendarYear, calendarMonth - 1, 1);
  const daysInMonth = new Date(calendarYear, calendarMonth, 0).getDate();
  const leadingBlanks = (firstOfMonth.getDay() + 6) % 7;
  const totalCells = leadingBlanks + daysInMonth;
  const trailingBlanks = (7 - (totalCells % 7)) % 7;

  const summaryMap = new Map(days.map((d) => [d.dayKey, d]));
  const today = todayKey();
  const titleMonth = monthNames[calendarMonth - 1] ?? `${calendarMonth}月`;

  const blanksStart = "<div></div>".repeat(leadingBlanks);
  const blanksEnd = "<div></div>".repeat(trailingBlanks);

  const dayCells = Array.from({ length: daysInMonth }, (_, idx) => {
    const d = idx + 1;
    const key = `${calendarYear}-${String(calendarMonth).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
    const sum = summaryMap.get(key);
    const preview = dayPreviewCache.get(key);
    const cls = [
      "square",
      key === today ? "now" : "",
      key === selectedDayKey ? "current" : "",
      !sum ? "blank" : "",
    ]
      .filter(Boolean)
      .join(" ");

    const sub = preview
      ? `<span>${esc(preview)}</span>`
      : sum
        ? `<span>${sum.entryCount} 段 · ${sum.charCount} 字</span>`
        : "";

    return btn(`open-day:${key}`, `${calendarMonth} 月 ${d} 日`, `<b>${d}</b>${sub}`, cls);
  }).join("");

  page.innerHTML = `<div class="month-wrap">
    <div class="month-title">
      <div class="month-nav">
        <h1>${titleMonth} <small>${calendarYear}</small></h1>
        <div class="arrows">${ib("prev-month", "上个月", "prev")}${ib("next-month", "下个月", "next")}</div>
      </div>
      ${btn("today", "回到今天", "今天" + icon("arrow", 15), "inline")}
    </div>
    <div class="grid-head">${[..."一二三四五六日"].map((w) => `<strong>周${w}</strong>`).join("")}</div>
    <div class="grid">${blanksStart}${dayCells}${blanksEnd}</div>
  </div>`;

  hydrateMonthPreviews(calendarYear, calendarMonth);
}

async function hydrateMonthPreviews(year: number, month: number): Promise<void> {
  const prefix = `${year}-${String(month).padStart(2, "0")}-`;
  const missing = days
    .filter((d) => d.dayKey.startsWith(prefix) && !dayPreviewCache.has(d.dayKey))
    .slice(0, 31);
  if (missing.length === 0) return;

  let updated = false;
  for (const d of missing) {
    try {
      const list = await api.getDayEntries(d.dayKey);
      const first = list.find((e) => e.editedText.trim().length > 0);
      dayPreviewCache.set(d.dayKey, first ? first.editedText.trim() : `${d.entryCount} 段手记`);
      updated = true;
    } catch {
      break;
    }
  }
  if (updated && view === "month" && calendarYear === year && calendarMonth === month && !isCover()) {
    renderMonth();
  }
}

function popup(title: string, content: string, type = "", backAct = ""): void {
  panel.className = type;
  panel.innerHTML = `<div class="d-head">${backAct ? ib(backAct, "返回", "back") : ""}<h2>${title}</h2>${ib(
    "close",
    "关闭",
    "close"
  )}</div>${content}`;
  if (!panel.open) panel.showModal();
  panel.scrollTop = 0;
}

async function openSearchModal(): Promise<void> {
  searchQuery = "";
  searchAppFilter = "全部";
  popup(
    "查找手记",
    `<div class="query">${icon("search", 20)}<input id="q-input" type="search" placeholder="搜索原话、窗口标题或应用" aria-label="搜索所有日期" autocomplete="off"></div>
     <div id="by"></div>
     <div id="matches"></div>`,
    "search"
  );
  const input = $("#q-input") as HTMLInputElement;
  input.focus();
  input.oninput = () => {
    searchQuery = input.value.trim();
    window.clearTimeout(searchTimer);
    searchTimer = window.setTimeout(() => runSearch(), 140);
  };
  await runSearch();
}

async function runSearch(): Promise<void> {
  const matchesEl = $("#matches");
  if (!matchesEl) return;
  try {
    const [entries, digests] = await Promise.all([
      api.searchEntries(searchQuery, undefined, 150),
      searchQuery ? api.searchDigests(searchQuery, 20) : Promise.resolve([]),
    ]);
    searchItems = entries;
    searchDigestItems = digests;
  } catch {
    return;
  }
  const apps = dayAppNames(searchItems);
  if (!apps.includes(searchAppFilter)) searchAppFilter = "全部";
  const byEl = $("#by");
  if (byEl) byEl.innerHTML = renderTabsHtml("sfilter", searchAppFilter, apps);

  const filtered = searchItems.filter((e) => searchAppFilter === "全部" || e.appName === searchAppFilter);
  const qLower = searchQuery.toLowerCase();
  const highlight = (text: string) => {
    if (!searchQuery) return esc(text);
    const escaped = esc(text);
    const re = new RegExp(esc(searchQuery).replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi");
    return escaped.replace(re, (m) => `<mark>${m}</mark>`);
  };

  const digestHitsHtml =
    searchAppFilter === "全部" && searchDigestItems.length
      ? `<h3>整理手记</h3>` +
        searchDigestItems
          .map((d) => {
            const snippet = d.content.replace(/\s+/g, " ").slice(0, 110);
            const label = d.title ? `${d.periodKey} · ${d.title}` : d.periodKey;
            return btn(
              `jump-digest:${d.period}:${d.periodKey}`,
              `前往 ${label}`,
              `<time>${esc(digestPeriodLabel(d.period))}</time><span><span class="match-ctx">${highlight(label)}</span>${highlight(snippet)}</span>${icon("next", 14)}`,
              "match"
            );
          })
          .join("")
      : "";

  let lastDay = "";
  const entryHitsHtml = filtered
    .map((e) => {
      const meta = parseDayKey(e.dayKey);
      const heading =
        lastDay !== e.dayKey ? `<h3>${meta.month} 月 ${meta.day} 日　${meta.weekday}</h3>` : "";
      lastDay = e.dayKey;
      const preview = e.editedText.trim() || e.rawText;
      const hitText = qLower ? highlight(preview) : esc(preview);
      const ctxTitle = formatContextTitle(e);
      const ctxHtml = ctxTitle
        ? `<span class="match-ctx">${esc(e.appName)} · ${qLower ? highlight(ctxTitle) : esc(ctxTitle)}</span>`
        : "";
      return (
        heading +
        btn(
          `jump:${e.dayKey}:${e.id}`,
          `前往 ${e.dayKey}`,
          `<time>${localHM(e.timestamp)}</time><span>${ctxHtml}${hitText}</span>${icon("next", 14)}`,
          "match"
        )
      );
    })
    .join("");

  matchesEl.innerHTML =
    digestHitsHtml + entryHitsHtml ||
    '<div class="empty"><h3>没有找到相符的手记</h3><p>换个词，或切换其他应用看看。</p></div>';
}

function openPreferencesModal(): void {
  const isPaused = overview?.isPaused ?? false;
  popup(
    "阅读与偏好",
    `<div class="themes">${themeLabels
      .map((t, i) =>
        btn(
          `theme:${i}`,
          t,
          `<i></i>${t}${theme === i ? icon("check", 15) : ""}`,
          `swatch s${i}${i === theme ? " picked" : ""}`,
          `aria-pressed="${theme === i}"`
        )
      )
      .join("")}</div>
    <div class="pref">正文字体<div class="seg">${["黑体", "宋体"]
      .map((t, i) => btn(`font:${i}`, t, t, Number(songFont) === i ? "picked" : ""))
      .join("")}</div></div>
    <div class="pref">字号<div class="seg">${["小", "中", "大"]
      .map((t, i) => btn(`size:${i}`, t, t, sizeIdx === i ? "picked" : ""))
      .join("")}</div></div>
    <div class="pref">默认展开初稿${btn(
      "draft",
      "默认展开初稿",
      "<i></i>",
      `toggle ${showDraft ? "on" : ""}`,
      `role="switch" aria-checked="${showDraft}"`
    )}</div>
    <div class="pref">隐藏极短噪音${btn(
      "hide-noise",
      "隐藏极短噪音",
      "<i></i>",
      `toggle ${hideNoise ? "on" : ""}`,
      `role="switch" aria-checked="${hideNoise}"`
    )}</div>
    ${btn(
      "toggle-pause",
      isPaused ? "恢复后台记录" : "暂停后台记录",
      icon(isPaused ? "play" : "pause") + (isPaused ? "恢复后台记录" : "暂停后台记录") + `<small>${isPaused ? "已暂停" : "记录中"}</small>`,
      "line"
    )}
    ${btn("privacy", "记录与隐私", icon("shield") + "记录与隐私" + icon("next", 16), "line")}
    ${btn("passwd-sheet", "修改主密码", icon("key") + "修改主密码" + icon("next", 16), "line")}
    <div class="shortcuts">搜索 <kbd>⌘ K</kbd>　锁定 <kbd>⌘ L</kbd></div>`,
    "prefs"
  );
}

function openPrivacySheet(): void {
  if (!overview) return;
  const cfg = overview.config;
  const lockOpts = [
    { label: "1分", value: 1 },
    { label: "5分", value: 5 },
    { label: "15分", value: 15 },
    { label: "关窗", value: 0 },
  ];
  const chips = cfg.excludedApps
    .map(
      (r) =>
        `<span class="chip">${esc(r.name)}${btn("rm-rule:" + encodeURIComponent(r.id), "移除", "×")}</span>`
    )
    .join("");
  const titleKwChips = (cfg.excludedTitleKeywords ?? [])
    .map(
      (kw) =>
        `<span class="chip">${esc(kw)}${btn("rm-title-kw:" + encodeURIComponent(kw), "移除", "×")}</span>`
    )
    .join("");

  popup(
    "记录与隐私",
    `<div class="pref" style="border-top:none;padding-top:0">
       <div class="pref-label"><span>开机自动启动</span><small>登录后在托盘静默加密记录</small></div>
       ${btn("cfg-autostart", "开机自动启动", "<i></i>", `toggle ${cfg.autostartEnabled ? "on" : ""}`)}
     </div>
     <div class="pref">
       <div class="pref-label"><span>自动锁定</span><small>关闭窗口始终立即锁定</small></div>
       <div class="seg">${lockOpts
         .map((o) => btn(`cfg-lock:${o.value}`, o.label, o.label, cfg.autoLockMinutes === o.value ? "picked" : ""))
         .join("")}</div>
     </div>
     <div class="pref">
       <div class="pref-label"><span>记录剪贴板粘贴</span><small>关闭时仅记 [⌘V]</small></div>
       ${btn("cfg-paste", "记录剪贴板粘贴", "<i></i>", `toggle ${cfg.includePasteContent ? "on" : ""}`)}
     </div>
     <div class="pref">
       <div class="pref-label"><span>停顿分段</span><small>超过该秒数另起一段</small></div>
       <div style="display:flex;align-items:center;gap:6px">
         <input id="cfg-idle-input" class="pref-num" type="number" min="1" max="30" step="0.5" value="${cfg.idleFlushSecs}" />
         <span style="color:var(--dim);font-size:12.5px">秒</span>
       </div>
     </div>
     <div class="block-section">
       <h3>隐私黑名单</h3>
       <p class="hint" style="margin-bottom:6px">系统密码框与以下应用内的输入始终自动跳过。</p>
       <div class="rule-add">
         <input id="new-rule-input" placeholder="应用名或 Bundle ID" />
         ${btn("add-rule", "添加", "添加")}
       </div>
       <div class="chips">${chips}</div>
     </div>
     <div class="block-section" style="margin-top:12px">
       <h3>敏感窗口标题屏蔽</h3>
       <p class="hint" style="margin-bottom:6px">窗口标题包含以下关键词时自动跳过（如无痕浏览、收银台、2FA）。</p>
       <div class="rule-add">
         <input id="new-title-kw-input" placeholder="添加窗口标题关键词" />
         ${btn("add-title-kw", "添加", "添加")}
       </div>
       <div class="chips">${titleKwChips}</div>
     </div>
     <div class="block-section" style="margin-top:12px">
       <h3>本地档案与 AI 读取</h3>
       <div class="code-box">${esc(overview.vaultDir)}</div>
       <div style="margin-top:8px;display:flex;gap:8px;flex-wrap:wrap">
         ${btn("reveal-vault", "打开档案目录", icon("folder", 15) + "在访达打开")}
         ${btn("copy-cli", "复制 CLI 命令", icon("copy", 15) + "复制 AI 命令行")}
         ${overview.captureStatus.state === "permissionRequired" ? btn("perm-guide", "系统权限引导", icon("shield", 15) + "权限引导") : ""}
       </div>
     </div>`,
    "privacy",
    "prefs"
  );

  const idleInput = $("#cfg-idle-input") as HTMLInputElement | null;
  if (idleInput) {
    idleInput.onchange = async () => {
      const val = Number(idleInput.value);
      if (!overview || Number.isNaN(val) || val < 1 || val > 30) return;
      await patchConfig({ idleFlushSecs: val });
    };
  }
}

function openPasswordSheet(): void {
  const field = (id: string, name: string) =>
    `<label class="field"><input id="${id}" autocomplete="off" type="password" placeholder="${name}" aria-label="${name}" required>${ib(
      "eye:" + id,
      "显示密码",
      "eye"
    )}</label>`;

  popup(
    "修改主密码",
    `<p class="hint">仅重新包裹元数据中的私钥，毫秒完成，历史档案无需重新加密。密码非空即可。</p>
     <form id="pw-change-form" autocomplete="off">
       ${field("old-pw", "当前主密码")}
       ${field("new-pw1", "新主密码（非空即可）")}
       ${field("new-pw2", "再次确认新密码")}
       <output role="alert" id="pw-err"></output>
       <button class="primary" type="submit">更新主密码</button>
     </form>`,
    "",
    "prefs"
  );

  $("#old-pw")?.focus();
  const form = $("#pw-change-form") as HTMLFormElement;
  form.onsubmit = async (ev) => {
    ev.preventDefault();
    const oldPw = ($("#old-pw") as HTMLInputElement).value;
    const n1 = ($("#new-pw1") as HTMLInputElement).value;
    const n2 = ($("#new-pw2") as HTMLInputElement).value;
    const out = $("#pw-err")!;
    if (!n1) {
      out.textContent = "新密码不能为空。";
      return;
    }
    if (n1 !== n2) {
      out.textContent = "两次输入的新密码不一致。";
      return;
    }
    try {
      await api.changePassword(oldPw, n1);
      panel.close();
      say("主密码已更新");
    } catch (err) {
      out.textContent = String(err);
    }
  };
}

function openPermissionGuideSheet(): void {
  const ax = overview?.permissions.accessibilityGranted ? "已授权" : "未授权";
  const inp = overview?.permissions.inputMonitoringGranted ? "已授权" : "未授权";
  popup(
    "授予系统权限",
    `<p class="hint">KeyMemo 通过读取输入法候选与按键状态在后台记录，不录屏、不联网。</p>
     <p class="hint">当前状态：辅助功能（${ax}）· 输入监控（${inp}）。在 macOS 27「系统与 App 保护覆盖」中点击左下角 <strong>+</strong> 选择 <code>/Applications/KeyMemo.app</code>，完成后重启一次即可生效。</p>
     ${btn("open-perm:accessibility", "打开辅助功能设置", icon("shield") + "打开辅助功能 / 保护覆盖设置", "line")}
     ${btn("open-perm:input", "打开输入监控设置", icon("settings") + "打开输入监控设置", "line")}
     ${btn("reveal-app", "在访达定位 KeyMemo.app", icon("folder") + "在访达中定位 KeyMemo.app", "line")}
     <div class="actions" style="margin-top:16px">
       ${btn("retry-capture", "重新检测权限", "重新检测")}
       ${btn("restart-app", "重启 KeyMemo 使权限生效", "重启生效", "primary")}
     </div>`
  );
}

function openExportModal(): void {
  const { month, day } = parseDayKey(selectedDayKey);
  popup(
    `导出 ${month} 月 ${day} 日的手记`,
    `<p class="hint">随时带走你的文字，或直接复制结构化数据喂给 AI 做回顾整理。</p>
     ${btn("export-md-copy", "复制 Markdown", icon("file") + "复制 Markdown", "line")}
     ${btn("export-md-download", "下载 Markdown 文件", icon("share") + "下载 .md 文件", "line")}
     ${btn("export-jsonl", "复制给 AI", icon("copy") + "复制给 AI <small>JSONL</small>", "line")}`
  );
}

function openConfirmDelete(entry?: MemoEntry): void {
  const { month, day } = parseDayKey(selectedDayKey);
  popup(
    entry ? "删除这段手记？" : `删除 ${month} 月 ${day} 日的全部手记？`,
    `<p class="hint">${
      entry ? esc(entry.editedText || entry.rawText) : "这一天的全部正文与初稿都会永久移除，无法恢复。"
    }</p>
    <div class="actions">${btn("close", "取消", "取消")}${btn(
      entry ? `confirm-del-entry:${entry.id}` : "confirm-del-day",
      "确认删除",
      "确认删除",
      "primary"
    )}</div>`
  );
}

async function copyText(text: string, msg = "已复制"): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    say(msg);
  } catch {
    popup("请手动复制", `<textarea aria-label="待复制内容" readonly>${esc(text)}</textarea>`);
    ($("textarea") as HTMLTextAreaElement | null)?.select();
  }
}

async function patchConfig(patch: Partial<AppOverview["config"]>): Promise<void> {
  if (!overview) return;
  overview = await api.updateConfig({ ...overview.config, ...patch });
  if (panel.open && panel.className === "privacy") openPrivacySheet();
  renderBar();
  say("设置已保存");
}

function openEditDigestModal(period: DigestPeriod, periodKey: string): void {
  const existing = findDigest(period, periodKey);
  if (!existing) return;
  popup(
    `编辑${digestPeriodLabel(period)} · ${periodKey}`,
    `<form id="edit-digest-form" class="edit-digest-form" autocomplete="off">
      <label>标题（可选）<input id="dg-title" value="${esc(existing.title)}" placeholder="一句话概括这一阶段" /></label>
      <label>标签（逗号分隔）<input id="dg-tags" value="${esc(existing.tags.join(", "))}" placeholder="架构, 复盘" /></label>
      <label>正文（Markdown）<textarea id="dg-content" required>${esc(existing.content)}</textarea></label>
      <output role="alert" id="dg-err"></output>
      <div class="actions">
        ${btn("close", "取消", "取消")}
        <button class="primary" type="submit">保存加密手记</button>
      </div>
    </form>`,
    "search"
  );
  const form = $("#edit-digest-form") as HTMLFormElement;
  form.onsubmit = async (ev) => {
    ev.preventDefault();
    const title = ($("#dg-title") as HTMLInputElement).value.trim();
    const rawTags = ($("#dg-tags") as HTMLInputElement).value;
    const content = ($("#dg-content") as HTMLTextAreaElement).value.trim();
    const out = $("#dg-err")!;
    if (!content) {
      out.textContent = "正文不能为空。";
      return;
    }
    const tags = rawTags
      .split(/[,，]/)
      .map((t) => t.trim())
      .filter(Boolean);
    try {
      await api.saveDigest(period, periodKey, title, content, tags);
      allDigests = await api.listDigests();
      panel.close();
      refresh(true);
      say("已加密保存整理手记");
    } catch (err) {
      out.textContent = String(err);
    }
  };
}

function openConfirmDeleteDigest(period: DigestPeriod, periodKey: string): void {
  const existing = findDigest(period, periodKey);
  const label = existing?.title ? `${periodKey} · ${existing.title}` : periodKey;
  popup(
    `删除这篇${digestPeriodLabel(period)}？`,
    `<p class="hint">${esc(label)}。仅移除整理手记，不会影响原始输入记录。</p>
    <div class="actions">${btn("close", "取消", "取消")}${btn(
      `confirm-del-digest:${period}:${periodKey}`,
      "确认删除",
      "确认删除",
      "primary"
    )}</div>`
  );
}

async function syncUnlockedState(preferredDay?: string): Promise<void> {
  const [dayList, digestList] = await Promise.all([api.getDaySummaries(), api.listDigests()]);
  days = dayList;
  allDigests = digestList;
  if (preferredDay) {
    selectedDayKey = preferredDay;
  } else if (!days.some((d) => d.dayKey === selectedDayKey)) {
    selectedDayKey = days[0]?.dayKey ?? todayKey();
  }
  const { year, month } = parseDayKey(selectedDayKey);
  calendarYear = year;
  calendarMonth = month;
  dayEntries = await api.getDayEntries(selectedDayKey);
  const first = dayEntries.find((e) => e.editedText.trim().length > 0);
  if (first) dayPreviewCache.set(selectedDayKey, first.editedText.trim());
}

async function openDay(dayKey: string): Promise<void> {
  selectedDayKey = dayKey;
  const { year, month } = parseDayKey(dayKey);
  calendarYear = year;
  calendarMonth = month;
  activeSource = "全部";
  view = "read";
  const [entries, digestList] = await Promise.all([api.getDayEntries(dayKey), api.listDigests()]);
  dayEntries = entries;
  allDigests = digestList;
  refresh();
}

async function lockNow(): Promise<void> {
  panel.close();
  panel.innerHTML = "";
  overview = await api.lockVault();
  days = [];
  dayEntries = [];
  allDigests = [];
  searchDigestItems = [];
  dayPreviewCache.clear();
  activeSource = "全部";
  view = "read";
  refresh();
}

document.addEventListener("click", async (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>("button[data-act]");
  if (!b) return;
  const rawAct = b.dataset.act || "";
  const firstColon = rawAct.indexOf(":");
  const act = firstColon >= 0 ? rawAct.slice(0, firstColon) : rawAct;
  const val = firstColon >= 0 ? rawAct.slice(firstColon + 1) : "";

  switch (act) {
    case "eye": {
      const input = document.getElementById(val) as HTMLInputElement | null;
      if (!input) return;
      const showing = input.type === "text";
      input.type = showing ? "password" : "text";
      b.innerHTML = icon(showing ? "eye" : "hide");
      b.title = showing ? "显示密码" : "隐藏密码";
      input.focus();
      break;
    }
    case "setup-autostart": {
      setupAutostart = !setupAutostart;
      b.classList.toggle("on", setupAutostart);
      b.setAttribute("aria-checked", String(setupAutostart));
      break;
    }
    case "color": {
      theme = dark ? 1 : 2;
      localStorage.setItem("km.theme", String(theme));
      applyTypographyAndTheme();
      b.innerHTML = icon(dark ? "sun" : "moon");
      break;
    }
    case "read":
      view = "read";
      allDigests = await api.listDigests();
      refresh();
      break;
    case "month":
      view = "month";
      refresh();
      break;
    case "digest":
      view = "digest";
      allDigests = await api.listDigests();
      refresh();
      break;
    case "dperiod":
      activeDigestPeriod = val as DigestPeriod;
      allDigests = await api.listDigests();
      renderDigestView();
      break;
    case "toggle-day-digest": {
      dayDigestCollapsed = !dayDigestCollapsed;
      const slot = $("#day-digest-slot");
      if (slot) slot.innerHTML = renderDayDigestCardHtml();
      break;
    }
    case "copy-digest": {
      const sep = val.indexOf(":");
      const p = val.slice(0, sep) as DigestPeriod;
      const k = val.slice(sep + 1);
      const dg = findDigest(p, k);
      if (dg) await copyText(formatDigestMarkdownExport(dg), "已复制整理手记");
      break;
    }
    case "export-digest": {
      const sep = val.indexOf(":");
      const p = val.slice(0, sep) as DigestPeriod;
      const k = val.slice(sep + 1);
      const dg = findDigest(p, k);
      if (!dg) break;
      const md = formatDigestMarkdownExport(dg);
      const a = document.createElement("a");
      a.download = `KeyMemo-digest-${p}-${k}.md`;
      a.href = URL.createObjectURL(new Blob([md], { type: "text/markdown;charset=utf-8" }));
      a.click();
      window.setTimeout(() => URL.revokeObjectURL(a.href), 1500);
      say("已导出整理 Markdown");
      break;
    }
    case "edit-digest": {
      const sep = val.indexOf(":");
      openEditDigestModal(val.slice(0, sep) as DigestPeriod, val.slice(sep + 1));
      break;
    }
    case "ask-del-digest": {
      const sep = val.indexOf(":");
      openConfirmDeleteDigest(val.slice(0, sep) as DigestPeriod, val.slice(sep + 1));
      break;
    }
    case "confirm-del-digest": {
      const sep = val.indexOf(":");
      const p = val.slice(0, sep) as DigestPeriod;
      const k = val.slice(sep + 1);
      await api.deleteDigest(p, k);
      allDigests = await api.listDigests();
      panel.close();
      refresh(true);
      say("已删除整理手记");
      break;
    }
    case "copy-digest-cli":
      await copyText(digestCliSample(), "已复制整理 CLI 命令");
      break;
    case "jump-digest": {
      const sep = val.indexOf(":");
      const p = val.slice(0, sep) as DigestPeriod;
      const k = val.slice(sep + 1);
      panel.close();
      activeDigestPeriod = p;
      view = "digest";
      allDigests = await api.listDigests();
      refresh();
      const target = document.getElementById(`digest-${p}-${k}`);
      if (target) target.scrollIntoView({ block: "center" });
      break;
    }
    case "prev-day":
      await openDay(shiftDayKey(selectedDayKey, -1));
      break;
    case "next-day": {
      const next = shiftDayKey(selectedDayKey, 1);
      if (next <= todayKey()) await openDay(next);
      break;
    }
    case "today":
      await openDay(todayKey());
      break;
    case "prev-month":
      calendarMonth -= 1;
      if (calendarMonth < 1) {
        calendarMonth = 12;
        calendarYear -= 1;
      }
      renderMonth();
      break;
    case "next-month":
      calendarMonth += 1;
      if (calendarMonth > 12) {
        calendarMonth = 1;
        calendarYear += 1;
      }
      renderMonth();
      break;
    case "open-day":
      await openDay(val);
      break;
    case "source": {
      activeSource = decodeURIComponent(val);
      const tabsEl = $("#filters .tabs");
      if (tabsEl) tabsEl.outerHTML = renderTabsHtml("source", activeSource, dayAppNames(dayEntries));
      renderDayText();
      break;
    }
    case "sfilter": {
      searchAppFilter = decodeURIComponent(val);
      await runSearch();
      ($("#q-input") as HTMLInputElement | null)?.focus();
      break;
    }
    case "search":
      await openSearchModal();
      break;
    case "jump": {
      const sep = val.indexOf(":");
      const dayKey = val.slice(0, sep);
      const entryId = val.slice(sep + 1);
      panel.close();
      await openDay(dayKey);
      const target = document.getElementById(`row-${entryId}`);
      if (target) {
        target.scrollIntoView({ block: "center" });
        target.classList.add("focus-entry");
      }
      break;
    }
    case "lock":
      await lockNow();
      break;
    case "prefs":
      openPreferencesModal();
      break;
    case "privacy":
      openPrivacySheet();
      break;
    case "passwd-sheet":
      openPasswordSheet();
      break;
    case "perm-guide":
      openPermissionGuideSheet();
      break;
    case "close":
      panel.close();
      break;
    case "theme":
      theme = Number(val);
      localStorage.setItem("km.theme", String(theme));
      applyTypographyAndTheme();
      openPreferencesModal();
      break;
    case "font":
      songFont = val === "1";
      localStorage.setItem("km.song", songFont ? "1" : "0");
      applyTypographyAndTheme();
      openPreferencesModal();
      break;
    case "size":
      sizeIdx = Number(val);
      localStorage.setItem("km.size", String(sizeIdx));
      applyTypographyAndTheme();
      openPreferencesModal();
      break;
    case "draft":
      showDraft = !showDraft;
      localStorage.setItem("km.draft", showDraft ? "1" : "0");
      document.querySelectorAll("details").forEach((el) => {
        (el as HTMLDetailsElement).open = showDraft;
      });
      openPreferencesModal();
      break;
    case "hide-noise":
      hideNoise = !hideNoise;
      localStorage.setItem("km.hideNoise", hideNoise ? "1" : "0");
      if (view === "read") renderDayText();
      openPreferencesModal();
      break;
    case "toggle-pause":
      if (!overview) return;
      overview = await api.setPaused(!overview.isPaused);
      renderBar();
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      say(overview.isPaused ? "已暂停后台记录" : "已恢复静默记录");
      break;
    case "cfg-autostart":
      if (overview) await patchConfig({ autostartEnabled: !overview.config.autostartEnabled });
      break;
    case "cfg-paste":
      if (overview) await patchConfig({ includePasteContent: !overview.config.includePasteContent });
      break;
    case "cfg-lock":
      if (overview) await patchConfig({ autoLockMinutes: Number(val) });
      break;
    case "add-rule": {
      if (!overview) return;
      const input = $("#new-rule-input") as HTMLInputElement | null;
      const text = input?.value.trim() ?? "";
      if (!text) return;
      const isBid = text.includes(".");
      const rule = { id: text.toLowerCase(), name: text, bundleId: isBid ? text : null };
      await patchConfig({ excludedApps: [...overview.config.excludedApps, rule] });
      break;
    }
    case "rm-rule": {
      if (!overview) return;
      const id = decodeURIComponent(val);
      await patchConfig({ excludedApps: overview.config.excludedApps.filter((r) => r.id !== id) });
      break;
    }
    case "add-title-kw": {
      if (!overview) return;
      const input = $("#new-title-kw-input") as HTMLInputElement | null;
      const kw = input?.value.trim() ?? "";
      if (!kw) return;
      const existing = overview.config.excludedTitleKeywords ?? [];
      if (existing.some((k) => k.toLowerCase() === kw.toLowerCase())) return;
      await patchConfig({ excludedTitleKeywords: [...existing, kw] });
      break;
    }
    case "rm-title-kw": {
      if (!overview) return;
      const target = decodeURIComponent(val);
      const existing = overview.config.excludedTitleKeywords ?? [];
      await patchConfig({ excludedTitleKeywords: existing.filter((k) => k !== target) });
      break;
    }
    case "open-perm":
      await api.openPermissionSettings(val === "input" ? "input" : "accessibility");
      break;
    case "reveal-app":
      await api.revealApp();
      break;
    case "reveal-vault":
      await api.revealVault();
      break;
    case "copy-cli":
      await copyText(
        'keymemo show\nkeymemo search "关键词" --jsonl\nkeymemo digest pending --json\nkeymemo digest sources day ' +
          todayKey(),
        "已复制 CLI 命令"
      );
      break;
    case "retry-capture":
      overview = await api.retryCapture();
      if (panel.open) panel.close();
      refresh(true);
      say(overview.captureStatus.state === "running" ? "权限已就绪，开始静默记录" : "尚未检测到完整权限，如刚授权请点「重启生效」");
      break;
    case "restart-app":
      say("正在重启 KeyMemo…");
      await api.restartApp();
      break;
    case "copy": {
      const entry = dayEntries.find((r) => r.id === val);
      panel.close();
      if (entry) await copyText(entry.editedText || entry.rawText);
      break;
    }
    case "entry": {
      const entry = dayEntries.find((r) => r.id === val);
      if (!entry) return;
      popup(
        `${localHM(entry.timestamp)}　${esc(entry.appName)}`,
        btn("copy:" + entry.id, "复制这段", icon("copy") + "复制这段", "line") +
          btn("ask-del-entry:" + entry.id, "删除这段", icon("trash") + "删除这段", "line red")
      );
      break;
    }
    case "daymenu": {
      const { month, day } = parseDayKey(selectedDayKey);
      const isPaused = overview?.isPaused ?? false;
      popup(
        `${month} 月 ${day} 日`,
        btn("share", "导出手记", icon("share") + "导出手记", "line", dayEntries.length ? "" : "disabled") +
          btn(
            "toggle-pause",
            isPaused ? "恢复后台记录" : "暂停后台记录",
            icon(isPaused ? "play" : "pause") + (isPaused ? "恢复后台记录" : "暂停后台记录"),
            "line"
          ) +
          btn("ask-del-day", "删除这一天", icon("trash") + "删除这一天", "line red", dayEntries.length ? "" : "disabled")
      );
      break;
    }
    case "share":
      openExportModal();
      break;
    case "export-md-copy": {
      const md = await api.exportDay(selectedDayKey, "markdown", showDraft);
      panel.close();
      await copyText(md, "已复制 Markdown");
      break;
    }
    case "export-md-download": {
      const md = await api.exportDay(selectedDayKey, "markdown", showDraft);
      panel.close();
      const a = document.createElement("a");
      a.download = `KeyMemo-${selectedDayKey}.md`;
      a.href = URL.createObjectURL(new Blob([md], { type: "text/markdown;charset=utf-8" }));
      a.click();
      window.setTimeout(() => URL.revokeObjectURL(a.href), 1500);
      say("已导出 Markdown");
      break;
    }
    case "export-jsonl": {
      const jsonl = await api.exportDay(selectedDayKey, "jsonl", true);
      panel.close();
      await copyText(jsonl, "已复制 JSONL（可直接贴给 AI）");
      break;
    }
    case "ask-del-entry": {
      const entry = dayEntries.find((r) => r.id === val);
      if (entry) openConfirmDelete(entry);
      break;
    }
    case "ask-del-day":
      openConfirmDelete(undefined);
      break;
    case "confirm-del-entry":
      await api.deleteEntry(selectedDayKey, val);
      panel.close();
      dayPreviewCache.delete(selectedDayKey);
      await syncUnlockedState(selectedDayKey);
      refresh(true);
      say("已删除该段手记");
      break;
    case "confirm-del-day":
      await api.deleteDay(selectedDayKey);
      panel.close();
      dayPreviewCache.delete(selectedDayKey);
      await syncUnlockedState();
      refresh();
      say("已删除这一天的手记");
      break;
  }
});

panel.addEventListener("click", (e) => {
  if (e.target !== panel) return;
  const r = panel.getBoundingClientRect();
  if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) {
    panel.close();
  }
});

document.addEventListener("keydown", async (e) => {
  if (e.isComposing || isCover()) return;
  if (e.key === "Escape" && panel.open) {
    e.preventDefault();
    panel.close();
    return;
  }
  if (e.metaKey || e.ctrlKey) {
    const k = e.key.toLowerCase();
    if (k === "k") {
      e.preventDefault();
      await openSearchModal();
      return;
    }
    if (k === "l") {
      e.preventDefault();
      await lockNow();
      return;
    }
    if (k === ",") {
      e.preventDefault();
      openPreferencesModal();
      return;
    }
  }
  if (panel.open || view !== "read" || e.metaKey || e.altKey || e.ctrlKey) return;
  if (e.key === "ArrowLeft") {
    await openDay(shiftDayKey(selectedDayKey, -1));
  } else if (e.key === "ArrowRight") {
    const next = shiftDayKey(selectedDayKey, 1);
    if (next <= todayKey()) await openDay(next);
  }
});

async function bootstrap(): Promise<void> {
  applyTypographyAndTheme();
  overview = await api.getOverview();
  if (overview.unlocked) {
    await syncUnlockedState();
  }
  refresh();

  await api.onEntryCaptured(async (dayKey) => {
    overview = await api.getOverview();
    if (isCover()) {
      const statusEl = $("#cover-status");
      if (statusEl) {
        statusEl.outerHTML = coverStatusLine(overview);
      }
      renderBar();
      return;
    }
    dayPreviewCache.delete(dayKey);
    days = await api.getDaySummaries();
    if (view === "read" && selectedDayKey === dayKey) {
      dayEntries = await api.getDayEntries(dayKey);
      const tabsEl = $("#filters .tabs");
      if (tabsEl) tabsEl.outerHTML = renderTabsHtml("source", activeSource, dayAppNames(dayEntries));
      renderDayText();
    } else if (view === "month") {
      renderMonth();
    }
    renderBar();
  });

  await api.onVaultLocked(async () => {
    overview = await api.getOverview();
    panel.close();
    panel.innerHTML = "";
    days = [];
    dayEntries = [];
    allDigests = [];
    searchDigestItems = [];
    dayPreviewCache.clear();
    refresh();
  });

  await api.onDigestsChanged(async () => {
    if (isCover()) return;
    allDigests = await api.listDigests();
    if (view === "digest") {
      renderDigestView();
    } else if (view === "read") {
      const slot = $("#day-digest-slot");
      if (slot) slot.innerHTML = renderDayDigestCardHtml();
    }
  });

  const handleStatusUpdate = async () => {
    overview = await api.getOverview();
    if (isCover()) {
      const statusEl = $("#cover-status");
      if (statusEl) statusEl.outerHTML = coverStatusLine(overview);
      renderBar();
    } else {
      renderBar();
      if (view === "read") refresh(true);
    }
  };

  await api.onStatusChanged(handleStatusUpdate);
  await api.onOverviewChanged(handleStatusUpdate);
}

bootstrap();
