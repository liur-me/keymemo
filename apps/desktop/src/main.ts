import "./styles.css";
import { api, type AppOverview, type DaySummary, type DigestPeriod, type DigestRecord, type MemoEntry } from "./api";
import { renderSafeMarkdown } from "./markdown";

const paths: Record<string, string> = {
  book: "M12 6Q7 2 2 5v14q5-3 10 0 5-3 10 0V5q-5-3-10 1v13",
  calendar:
    "M5 5h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V7q0-2 2-2ZM7 3v4m10-4v4M3 10h18M8 14h1m3 0h1m3 0h1m-9 3h1m3 0h1",
  sidebar: "M4 5h16q1 0 1 1v12q0 1-1 1H4q-1 0-1-1V6q0-1 1-1ZM9 5v14",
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
  palette:
    "M12 3a9 9 0 1 0 0 18h1.5a2.5 2.5 0 0 0 0-5H13a2 2 0 0 1 0-4h4a4 4 0 0 0 4-4 5 5 0 0 0-9-5ZM7.5 11.5h.01M10.5 8h.01M14.5 8h.01",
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
  touchid:
    "M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4M14 13.12c0 2.38 0 6.38-1 8.88M17.29 21.02c.12-.6.43-2.3.5-3.02M2 12a10 10 0 0 1 18-6M2 16h.01M21.8 16c.2-2 .13-5.35 0-6M5 19.5C5.5 18 6 15 6 12a6 6 0 0 1 .34-2M8.65 22c.21-.66.45-1.32.57-2M9 6.8a6 6 0 0 1 9 5.2v2",
};

const icon = (name: string, width = 16) =>
  `<svg width="${width}" height="${width}" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name] || ""}"/></svg>`;

const seal =
  '<svg class="seal" aria-hidden="true" viewBox="0 0 48 48"><defs><linearGradient id="kmLL" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#85D8FF"/><stop offset="100%" stop-color="#2E9BFF"/></linearGradient><linearGradient id="kmRL" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#0E56E0"/><stop offset="100%" stop-color="#2F90FF"/></linearGradient><linearGradient id="kmLD" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#76CEFF" stop-opacity=".93"/><stop offset="100%" stop-color="#2286FA" stop-opacity=".94"/></linearGradient><linearGradient id="kmRD" x1="1" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#69C5FF" stop-opacity=".93"/><stop offset="100%" stop-color="#1876F2" stop-opacity=".93"/></linearGradient></defs><rect x="2" y="2" width="44" height="44" rx="11" fill="#FFFFFF" stroke="rgba(22,68,156,.12)" stroke-width="1"/><path d="M9.5 16.5L18.2 22.8v9.4q0 .8-.7 1.2l-6.8 3.9q-1.2.6-1.2-.6Z" fill="url(#kmLL)"/><path d="M38.5 16.5L29.8 22.8v9.4q0 .8.7 1.2l6.8 3.9q1.2.6 1.2-.6Z" fill="url(#kmRL)"/><path d="M9.9 15.4q-.6.8.1 1.5l13 12.6q1 .9 2 0l3.2-3q.5-.5 0-1L15.4 13q-1-.9-2.2-.2l-3.3 2.6Z" fill="url(#kmLD)"/><path d="M38.1 15.4q.6.8-.1 1.5l-13 12.6q-1 .9-2 0l-3.2-3q-.5-.5 0-1L32.6 13q1-.9 2.2-.2l3.3 2.6Z" fill="url(#kmRD)"/></svg>';

const EMPTY_DAY_STICKERS: { svg: string; label: string }[] = [
  {
    label: "没碰电脑",
    svg: '<svg viewBox="0 0 40 40" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="19" cy="22" r="11" fill="var(--surface-tint)" stroke="currentColor"/><path d="M14 21q2 2 4 0M21 21q2 2 4 0M17.5 26.2q1.5 1.2 3 0"/><path d="M28 11h5l-5 5h5" stroke-width="1.4"/><path d="M32 7h3l-3 3h3" stroke-width="1.2"/></svg>',
  },
  {
    label: "离线摸鱼",
    svg: '<svg viewBox="0 0 40 40" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M10 17h15v10a6 6 0 0 1-6 6h-3a6 6 0 0 1-6-6V17Z" fill="var(--surface-tint)"/><path d="M25 19h3.5a3.5 3.5 0 0 1 0 7H25"/><path d="M14.5 12q1-2 0-4M19.5 12q1-2 0-4" stroke-width="1.4"/><path d="M14.5 23.5h.1M20.5 23.5h.1M16.2 26.2q1.3 1.2 2.6 0"/></svg>',
  },
  {
    label: "放空一天",
    svg: '<svg viewBox="0 0 40 40" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M12 29h17a6 6 0 0 0 .8-11.9A8 8 0 0 0 14.3 15a5.8 5.8 0 0 0-2.3 14Z" fill="var(--surface-tint)"/><circle cx="17" cy="22" r="1" fill="currentColor"/><circle cx="23.5" cy="22" r="1" fill="currentColor"/><path d="M19.2 24.8q1.2.9 2.4 0"/></svg>',
  },
  {
    label: "出门歇着",
    svg: '<svg viewBox="0 0 40 40" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="20" cy="20" r="8" fill="var(--surface-tint)"/><path d="M20 7v2.5M20 30.5V33M7 20h2.5M30.5 20H33M10.8 10.8l1.8 1.8M27.4 27.4l1.8 1.8M29.2 10.8l-1.8 1.8M12.6 27.4l-1.8 1.8" stroke-width="1.4"/><path d="M16.8 19.2q1-1.2 2 0M21.2 19.2q1-1.2 2 0M18 22.8q2 1.6 4 0"/></svg>',
  },
  {
    label: "键盘放假",
    svg: '<svg viewBox="0 0 40 40" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="7" y="12" width="26" height="19" rx="5" fill="var(--surface-tint)"/><rect x="11" y="15" width="18" height="12" rx="3" stroke-width="1.2"/><path d="M15.5 20.5q1.2 1.3 2.4 0M22.1 20.5q1.2 1.3 2.4 0M18.6 23.5h2.8"/></svg>',
  },
  {
    label: "线下生活",
    svg: '<svg viewBox="0 0 40 40" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="20" cy="21" r="10.5" fill="var(--surface-tint)"/><path d="M15.2 19.5q1.3-1.6 2.6 0M22.2 19.5q1.3-1.6 2.6 0M16.5 24.2q3.5 3 7 0"/><path d="M12 13l-2-3M28 13l2-3" stroke-width="1.4"/></svg>',
  },
];

function emptyDaySticker(dayKey: string): { svg: string; label: string } {
  let hash = 0;
  for (let i = 0; i < dayKey.length; i++) {
    hash = (hash * 31 + dayKey.charCodeAt(i)) >>> 0;
  }
  return EMPTY_DAY_STICKERS[hash % EMPTY_DAY_STICKERS.length];
}

const esc = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

const btn = (action: string, title: string, inside: string, classes = "", extra = "") =>
  `<button type="button" class="${classes}" data-act="${action}" title="${esc(title)}" aria-label="${esc(title)}" ${extra}>${inside}</button>`;

const ib = (action: string, title: string, name: string, classes = "", extra = "") =>
  btn(action, title, icon(name), `icon ${classes}`, extra);

const $ = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s);

function loadNum(key: string, fallback: number): number {
  const raw = localStorage.getItem(key);
  if (raw === null) return fallback;
  const v = Number(raw);
  return Number.isFinite(v) ? v : fallback;
}

type StyleTheme = "paper" | "native" | "darkroom";

const STYLE_META: { id: StyleTheme; name: string; desc: string }[] = [
  { id: "paper", name: "纸墨", desc: "温暖纸底与书房阅读感" },
  { id: "native", name: "原生", desc: "macOS 极简冷灰与高效率" },
  { id: "darkroom", name: "暗房", desc: "深曜暖黑与深夜沉浸感" },
];

const MODE_LABELS = ["跟随系统", "浅色", "深色"];

const PERIOD_META: { id: DigestPeriod; unit: string; label: string }[] = [
  { id: "day", unit: "日", label: "日整理" },
  { id: "week", unit: "周", label: "周整理" },
  { id: "month", unit: "月", label: "月整理" },
  { id: "year", unit: "年", label: "年整理" },
];

const WEEKDAYS_CN = ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"];
const WEEKDAYS_SHORT = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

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

const media = window.matchMedia("(prefers-color-scheme: dark)");

function loadStyle(): StyleTheme {
  const s = localStorage.getItem("km.style");
  if (s === "paper" || s === "native" || s === "darkroom") return s;
  return "paper";
}

let styleTheme: StyleTheme = loadStyle();
let appearanceMode = loadNum("km.theme", 0); // 0 auto, 1 light, 2 dark
let isDark = media.matches;
let sizeIdx = loadNum("km.size", 1);
let songFont = localStorage.getItem("km.song") === "1";
let showDraft = localStorage.getItem("km.draft") === "1";
let hideNoise = localStorage.getItem("km.hideNoise") !== "0";
let expandRawDefault = localStorage.getItem("km.expandRaw") === "1";
let sidebarCollapsed = localStorage.getItem("km.sidebar") === "0";

let overview: AppOverview | null = null;
let view: "journal" | "month" = "journal";
let activePeriod: DigestPeriod = "day";
let activeTag = ""; // "" = all
let sidebarQuery = "";
let sidebarComposing = false;
let selectedDayKey = todayKey();
let selectedDigestKey = ""; // for week/month/year
let calendarYear = new Date().getFullYear();
let calendarMonth = new Date().getMonth() + 1;
let days: DaySummary[] = [];
let dayEntries: MemoEntry[] = [];
let allDigests: DigestRecord[] = [];
let activeSource = "全部";
let rawExpandedOverride: boolean | null = null;
let dayPreviewCache = new Map<string, string>();

let searchQuery = "";
let searchAppFilter = "全部";
let searchItems: MemoEntry[] = [];
let searchDigestItems: DigestRecord[] = [];
let searchTimer: number | undefined;
let setupAutostart = true;
let unlockEnableBio = false;
let unlockShowPassword = false;
let autoBioArmed = true;
let bioPromptInFlight = false;
let busy = false;
let toastTimer: number | undefined;

const bar = $("#bar")!;
const page = $("#page")!;
const panel = $("#panel") as HTMLDialogElement;
const toast = $("#toast")!;

function todayKey(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function parseDayKey(dayKey: string): { year: number; month: number; day: number; weekday: string; weekdayShort: string } {
  const [y, m, d] = dayKey.split("-").map(Number);
  const dt = new Date(y, (m || 1) - 1, d || 1);
  return {
    year: y,
    month: m,
    day: d,
    weekday: WEEKDAYS_CN[dt.getDay()] ?? "",
    weekdayShort: WEEKDAYS_SHORT[dt.getDay()] ?? "",
  };
}

function shiftDayKey(dayKey: string, delta: number): string {
  const [y, m, d] = dayKey.split("-").map(Number);
  const dt = new Date(y, (m || 1) - 1, d || 1);
  dt.setDate(dt.getDate() + delta);
  return `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, "0")}-${String(dt.getDate()).padStart(2, "0")}`;
}

function isoWeekDates(weekKey: string): string[] {
  const m = weekKey.match(/^(\d{4})-W(\d{2})$/);
  if (!m) return [];
  const year = Number(m[1]);
  const week = Number(m[2]);
  // Jan 4 is always in ISO week 1
  const jan4 = new Date(year, 0, 4);
  const dow = (jan4.getDay() + 6) % 7; // Mon=0..Sun=6
  const monday = new Date(year, 0, 4 - dow + (week - 1) * 7);
  const out: string[] = [];
  for (let i = 0; i < 7; i++) {
    const dt = new Date(monday);
    dt.setDate(monday.getDate() + i);
    out.push(`${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, "0")}-${String(dt.getDate()).padStart(2, "0")}`);
  }
  return out;
}

function formatWeekSpan(weekKey: string): string {
  const list = isoWeekDates(weekKey);
  if (list.length !== 7) return weekKey;
  const a = parseDayKey(list[0]);
  const b = parseDayKey(list[6]);
  return `${a.month}/${a.day} – ${b.month}/${b.day}`;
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

function isLegacyNoiseEntry(e: MemoEntry): boolean {
  const trimmed = e.editedText.trim();
  if (!trimmed) {
    const stripped = (e.rawText || "").replace(/\[(?:⌫|←|→|↑|↓|⏎|↩|⇥|⎋|⌘V)\]/g, "").trim();
    return stripped.length === 0;
  }
  const letters = trimmed.replace(/\s+/g, "");
  if (letters.length === 1 && /^[a-z0-9]$/i.test(letters)) return true;
  if (e.rawText && (e.rawText.match(/\[⌫\]/g)?.length ?? 0) >= 4 && letters.length <= 2) return true;
  return false;
}

function formatContextTitle(e: MemoEntry): string | null {
  const title = (e.windowTitle || "").trim();
  const url = (e.contextUrl || "").trim();
  const appLower = (e.appName || "").trim().toLowerCase();
  const effectiveTitle = title && title.toLowerCase() !== appLower ? title : "";
  if (BROWSER_NAMES.has(appLower) && url) {
    try {
      const host = new URL(url).hostname.replace(/^www\./, "");
      if (effectiveTitle) return `${effectiveTitle} · ${host}`;
      return host;
    } catch {
      return effectiveTitle || url;
    }
  }
  return effectiveTitle || null;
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

function applyThemeAndTypography(): void {
  if (appearanceMode === 1) {
    isDark = false;
  } else if (appearanceMode === 2) {
    isDark = true;
  } else {
    // Auto: darkroom defaults to dark when OS is light so choosing "暗房" immediately feels atmospheric
    isDark = styleTheme === "darkroom" ? true : media.matches;
  }
  document.documentElement.setAttribute("data-style", styleTheme);
  document.documentElement.setAttribute("data-mode", isDark ? "dark" : "light");
  document.body.classList.toggle("song", songFont);
  document.documentElement.style.setProperty("--read-size", `${[15, 16.5, 18.5][sizeIdx] ?? 16.5}px`);
}

media.addEventListener("change", () => {
  applyThemeAndTypography();
  renderBar();
});

function statusSummary(ov: AppOverview): { dot: string; label: string } {
  if (ov.vaultState === "uninitialized") return { dot: "", label: "本地加密手记" };
  if (ov.vaultState === "corruptMissingMeta") return { dot: "warn", label: "缺少 vault.meta" };
  if (ov.secureInputActive) return { dot: "warn", label: "密码框跳过" };
  if (ov.isPaused || ov.captureStatus.state === "paused") return { dot: "paused", label: "记录已暂停" };
  if (ov.captureStatus.state === "permissionRequired") return { dot: "warn", label: "需要系统权限" };
  if (ov.captureStatus.state === "running") return { dot: "", label: "静默记录中" };
  if (ov.captureStatus.state === "unsupportedPlatform") return { dot: "paused", label: "仅阅读模式" };
  return { dot: "warn", label: "记录未启动" };
}

function findDigest(period: DigestPeriod, periodKey: string): DigestRecord | undefined {
  return allDigests.find((d) => d.period === period && d.periodKey === periodKey);
}

function periodLabel(period: DigestPeriod): string {
  return PERIOD_META.find((m) => m.id === period)?.label ?? period;
}

function formatPeriodHeading(period: DigestPeriod, key: string): string {
  if (period === "day") {
    const { year, month, day, weekday } = parseDayKey(key);
    return `${year} 年 ${month} 月 ${day} 日 · ${weekday}`;
  }
  if (period === "week") {
    const [y, w] = key.split("-W");
    return `${y} 年 第 ${Number(w)} 周 · ${formatWeekSpan(key)}`;
  }
  if (period === "month") {
    const [y, m] = key.split("-");
    return `${y} 年 ${Number(m)} 月`;
  }
  return `${key} 年度`;
}

function formatDigestMarkdownExport(d: DigestRecord): string {
  const heading = d.title ? `# ${d.periodKey} · ${d.title}` : `# ${d.periodKey}`;
  const tagsLine = d.tags.length ? `\n\n${d.tags.map((t) => `#${t}`).join(" ")}` : "";
  return `${heading}${tagsLine}\n\n${d.content}\n`;
}

function digestCliSample(period: DigestPeriod = activePeriod, key = currentItemKey()): string {
  return `keymemo digest pending --json\nkeymemo digest sources ${period} ${key}\nkeymemo digest save ${period} ${key} --title "标题" --tags "工作,生活"`;
}

function currentItemKey(): string {
  return activePeriod === "day" ? selectedDayKey : selectedDigestKey;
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

interface SidebarEntry {
  key: string;
  group: string;
  dateLabel: string;
  title: string;
  searchBlob: string;
  hasDigest: boolean;
  tags: string[];
  entryCount?: number;
}

function buildSidebarItems(period: DigestPeriod): SidebarEntry[] {
  const digestByKey = new Map<string, DigestRecord>();
  for (const d of allDigests) {
    if (d.period === period) digestByKey.set(d.periodKey, d);
  }
  const q = sidebarQuery.trim().toLowerCase();

  if (period === "day") {
    const daySummaryMap = new Map(days.map((d) => [d.dayKey, d]));
    const allKeys = new Set<string>();
    for (const d of days) allKeys.add(d.dayKey);
    for (const k of digestByKey.keys()) allKeys.add(k);
    if (allKeys.size === 0) allKeys.add(todayKey());

    const today = todayKey();
    const sorted = Array.from(allKeys).sort((a, b) => b.localeCompare(a));
    return sorted
      .map((key) => {
        const dg = digestByKey.get(key);
        const sum = daySummaryMap.get(key);
        const { year, month, day, weekdayShort } = parseDayKey(key);
        const dateLabel = key === today ? `今天 · ${month}/${day}` : `${month}/${day} ${weekdayShort}`;
        const title = dg?.title || (key === today ? "今日记录中" : sum ? `${sum.entryCount} 段原记` : "空白日");
        const tags = dg?.tags ?? [];
        const searchBlob = `${key} ${dateLabel} ${title} ${tags.join(" ")} ${dg?.content ?? ""} ${(sum?.apps ?? []).join(" ")}`.toLowerCase();
        return {
          key,
          group: `${year} 年 ${month} 月`,
          dateLabel,
          title,
          searchBlob,
          hasDigest: Boolean(dg),
          tags,
          entryCount: sum?.entryCount,
        };
      })
      .filter((item) => (!activeTag || item.tags.includes(activeTag)) && (!q || item.searchBlob.includes(q)));
  }

  const sorted = Array.from(digestByKey.values()).sort((a, b) => b.periodKey.localeCompare(a.periodKey));
  return sorted
    .map((dg) => {
      let group = "年度手记";
      let dateLabel = `${dg.periodKey} 年`;
      let title = dg.title || `${dg.periodKey} 年度整理`;
      if (period === "week") {
        const [y, w] = dg.periodKey.split("-W");
        group = `${y} 年`;
        dateLabel = `第 ${Number(w)} 周 · ${formatWeekSpan(dg.periodKey)}`;
        title = dg.title || dg.periodKey;
      } else if (period === "month") {
        const [y, m] = dg.periodKey.split("-");
        group = `${y} 年`;
        dateLabel = `${Number(m)} 月`;
        title = dg.title || dg.periodKey;
      }
      const searchBlob = `${dg.periodKey} ${dateLabel} ${title} ${dg.tags.join(" ")} ${dg.content}`.toLowerCase();
      return {
        key: dg.periodKey,
        group,
        dateLabel,
        title,
        searchBlob,
        hasDigest: true,
        tags: dg.tags,
      };
    })
    .filter((item) => (!activeTag || item.tags.includes(activeTag)) && (!q || item.searchBlob.includes(q)));
}

function collectPeriodTags(period: DigestPeriod): string[] {
  const counts = new Map<string, number>();
  for (const d of allDigests) {
    if (d.period !== period) continue;
    for (const t of d.tags) {
      counts.set(t, (counts.get(t) ?? 0) + 1);
    }
  }
  return Array.from(counts.entries())
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, 14)
    .map(([t]) => t);
}

/* ==========================================================================
   Top Bar Rendering
   ========================================================================== */
function renderBar(): void {
  const isMac = overview?.platform === "macos";
  bar.className = isMac ? "macos" : "";
  bar.setAttribute("data-tauri-drag-region", "");

  if (isCover()) {
    const brand = `<div class="bar-left" data-tauri-drag-region><div class="brand">${seal}<span class="brand-name">KeyMemo</span></div></div>`;
    const right = `<div class="bar-right">${ib("toggle-mode", "切换明暗外观", isDark ? "sun" : "moon")}</div>`;
    bar.innerHTML = `${brand}<div></div>${right}`;
    return;
  }

  const st = overview ? statusSummary(overview) : { dot: "", label: "" };
  const sidebarBtn =
    view === "journal"
      ? ib("toggle-sidebar", sidebarCollapsed ? "展开目录栏 ⌘\\" : "收起目录栏 ⌘\\", "sidebar", sidebarCollapsed ? "" : "active")
      : "";
  const statusPill = overview
    ? btn(
        "status-sheet",
        st.label,
        `<i class="live-dot ${st.dot}"></i><span>${esc(st.label)}</span>`,
        "status-pill"
      )
    : "";

  const left = `<div class="bar-left" data-tauri-drag-region>${sidebarBtn}<div class="brand">${seal}<span class="brand-name">KeyMemo</span></div>${statusPill}</div>`;

  const center = `<nav class="mode-switch" aria-label="主视图">${btn(
    "view:journal",
    "手记与原记",
    icon("book", 15) + "手记",
    view === "journal" ? "active" : ""
  )}${btn(
    "view:month",
    "月历总览",
    icon("calendar", 15) + "月历",
    view === "month" ? "active" : ""
  )}</nav>`;

  const right = `<div class="bar-right">${btn(
    "search",
    "全局搜索 ⌘K",
    icon("search", 15) + "<span>搜索</span><kbd>⌘K</kbd>",
    "find-btn"
  )}${ib("cycle-style", `切换风格（当前：${STYLE_META.find((s) => s.id === styleTheme)?.name ?? ""}）`, "palette")}${ib(
    "toggle-mode",
    "切换明暗外观",
    isDark ? "sun" : "moon"
  )}${ib("lock", "锁定档案 ⌘L", "lock")}${ib("prefs", "阅读与偏好 ⌘,", "settings")}</div>`;

  bar.innerHTML = left + center + right;
}

/* ==========================================================================
   Cover Views (Setup / Unlock / Corrupt)
   ========================================================================== */
function coverStatusLine(ov: AppOverview): string {
  const st = statusSummary(ov);
  const countPart = ov.sessionCapturedCount > 0 ? ` · 本次已录 ${ov.sessionCapturedCount} 段` : "";
  return `<div class="status-row" id="cover-status"><i class="live-dot ${st.dot}"></i><span>${esc(st.label + countPart)}</span></div>`;
}

function renderCorruptCover(): void {
  if (!overview) return;
  page.innerHTML = `<div class="cover-card">
    ${seal}
    <h1>检测到档案元数据缺失</h1>
    <p class="cover-desc">档案目录已有加密分片，但缺少 <code>vault.meta</code>。为保护既有记录，已阻止重新初始化。</p>
    <div class="code-box">${esc(overview.vaultDir)}</div>
    ${btn("reveal-vault", "在访达打开档案目录", icon("folder", 16) + "在访达打开目录", "primary")}
  </div>`;
}

function renderSetupCover(): void {
  page.innerHTML = `<form class="cover-card" id="setup-form" autocomplete="off">
    ${seal}
    <h1>启用你的本地记忆库</h1>
    <p class="cover-desc">设一个主密码保护所有本地记录。打字内容用公钥静默加密，只有解锁时才在内存中解密。</p>
    <label class="field">
      <input id="pw1" autocomplete="off" type="password" placeholder="设置主密码（非空即可）" aria-label="设置主密码" required>
      ${ib("eye:pw1", "显示密码", "eye")}
    </label>
    <label class="field">
      <input id="pw2" autocomplete="off" type="password" placeholder="再次输入确认" aria-label="确认主密码" required>
      ${ib("eye:pw2", "显示密码", "eye")}
    </label>
    <div class="setup-option">
      <span>开机后静默启动</span>
      ${btn("setup-autostart", "开机后静默启动", "<i></i>", `toggle ${setupAutostart ? "on" : ""}`, `role="switch" aria-checked="${setupAutostart}"`)}
    </div>
    <output role="alert" class="auth-err" id="auth-err"></output>
    <button class="primary" type="submit" ${busy ? "disabled" : ""}>开启 KeyMemo ${icon("arrow", 16)}</button>
    <div class="setup-notes">不联网、不上传云端。请记牢密码，本地无找回通道。</div>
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

async function triggerBiometricUnlock(): Promise<void> {
  if (
    !overview ||
    overview.unlocked ||
    overview.vaultState !== "initialized" ||
    !overview.biometricAvailable ||
    !overview.biometricEnabled ||
    busy ||
    bioPromptInFlight
  ) {
    return;
  }
  busy = true;
  bioPromptInFlight = true;
  autoBioArmed = false;
  const bioBtn = document.querySelector<HTMLButtonElement>('button[data-act="bio-unlock"]');
  const out = $("#auth-err");
  if (out) out.textContent = "";
  if (bioBtn) {
    bioBtn.disabled = true;
    bioBtn.innerHTML = `${icon("touchid", 18)}<span>正在验证触控 ID…</span>`;
  }
  try {
    overview = await api.unlockWithBiometric();
    unlockShowPassword = false;
    autoBioArmed = true;
    await syncUnlockedState();
    refresh();
  } catch (err) {
    const msg = String(err);
    if (!msg.includes("BIOMETRIC_CANCELLED")) {
      overview = await api.getOverview();
      if (!overview.biometricEnabled) {
        unlockShowPassword = true;
        renderUnlockCover();
      }
      const errOut = $("#auth-err");
      if (errOut) errOut.textContent = msg;
    }
    const freshBioBtn = document.querySelector<HTMLButtonElement>('button[data-act="bio-unlock"]');
    if (freshBioBtn) {
      freshBioBtn.disabled = false;
      freshBioBtn.innerHTML = `${icon("touchid", 18)}<span>使用触控 ID 解锁</span>`;
      freshBioBtn.focus();
    } else {
      $("#unlock-pw")?.focus();
    }
  } finally {
    busy = false;
    bioPromptInFlight = false;
  }
}

function renderUnlockCover(): void {
  if (!overview) return;
  const needsPerm = overview.captureStatus.state === "permissionRequired";
  const bioReady = overview.biometricAvailable && overview.biometricEnabled;
  const bioCanOptIn = overview.biometricAvailable && !overview.biometricEnabled;

  // Touch ID-first cover when biometric unlock is enabled and user hasn't switched to password fallback.
  if (bioReady && !unlockShowPassword) {
    page.innerHTML = `<div class="cover-card" id="unlock-bio-card">
      ${seal}
      <h1>欢迎回来</h1>
      ${coverStatusLine(overview)}
      <div class="bio-hero">
        <div class="bio-badge">${icon("touchid", 28)}</div>
        <div class="bio-hint">轻触指纹即可翻开本地加密手记</div>
      </div>
      <output role="alert" class="auth-err" id="auth-err"></output>
      ${btn(
        "bio-unlock",
        "使用触控 ID 解锁",
        `${icon("touchid", 18)}<span>${busy ? "正在验证触控 ID…" : "使用触控 ID 解锁"}</span>`,
        "primary bio-btn",
        busy ? "disabled" : ""
      )}
      <div class="cover-alt-row">
        ${btn("use-pw-unlock", "改用主密码解锁", "改用主密码解锁", "inline-link")}
        ${needsPerm ? btn("perm-guide", "授予系统权限", "授予系统权限", "inline-link") : ""}
      </div>
    </div>`;

    document.querySelector<HTMLButtonElement>('button[data-act="bio-unlock"]')?.focus();
    return;
  }

  page.innerHTML = `<form class="cover-card" id="unlock-form" autocomplete="off">
    ${seal}
    <h1>欢迎回来</h1>
    ${coverStatusLine(overview)}
    <label class="field">
      <input id="unlock-pw" autocomplete="off" type="password" placeholder="输入主密码翻开手记" aria-label="主密码" required>
      ${ib("eye:unlock-pw", "显示密码", "eye")}
    </label>
    ${
      bioCanOptIn
        ? `<div class="setup-option">
             <span>解锁后启用触控 ID</span>
             ${btn(
               "toggle-unlock-bio",
               "解锁后启用触控 ID",
               "<i></i>",
               `toggle ${unlockEnableBio ? "on" : ""}`,
               `role="switch" aria-checked="${unlockEnableBio}"`
             )}
           </div>`
        : ""
    }
    <output role="alert" class="auth-err" id="auth-err"></output>
    <button class="primary" type="submit" ${busy ? "disabled" : ""}>${busy ? "正在解锁…" : "解锁"} ${icon("arrow", 16)}</button>
    <div class="cover-alt-row">
      ${bioReady ? btn("use-bio-unlock", "返回触控 ID 解锁", "返回触控 ID 解锁", "inline-link") : ""}
      ${needsPerm ? btn("perm-guide", "授予系统权限", "授予系统权限以开始记录", "inline-link") : ""}
    </div>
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
    const wantBio = bioCanOptIn && unlockEnableBio;
    const submitBtn = form.querySelector("button[type=submit]") as HTMLButtonElement;
    submitBtn.disabled = true;
    try {
      overview = await api.unlockVault(pw, wantBio);
      unlockEnableBio = false;
      unlockShowPassword = false;
      autoBioArmed = true;
      await syncUnlockedState();
      refresh();
      if (wantBio && overview.biometricEnabled) {
        say("已启用触控 ID 解锁");
      }
    } catch (err) {
      out.textContent = String(err);
      submitBtn.disabled = false;
      ($("#unlock-pw") as HTMLInputElement).select();
    } finally {
      busy = false;
    }
  };
}

/* ==========================================================================
   Journal Two-Pane Studio View
   ========================================================================== */
function renderPermissionBar(): string {
  if (!overview || overview.captureStatus.state !== "permissionRequired") return "";
  return `<div class="perm-bar">
    <div><strong>还需要系统授权</strong>，才能在后台静默记录。授权 KeyMemo 后点「重启生效」。</div>
    <div class="perm-btns">
      ${btn("open-perm:accessibility", "打开系统设置", "系统设置", "ghost-btn")}
      ${btn("reveal-app", "在访达定位", "定位 App", "ghost-btn")}
      ${btn("retry-capture", "重新检测", "重新检测", "ghost-btn")}
      ${btn("restart-app", "重启 KeyMemo 使权限生效", "重启生效", "primary")}
    </div>
  </div>`;
}

function renderSidebarRowsHtml(items: SidebarEntry[]): string {
  const currentKey = currentItemKey();
  const q = sidebarQuery.trim();
  let lastGroup = "";
  const hitHeader =
    q && items.length
      ? `<div class="sidebar-match-meta">找到 ${items.length} 条匹配</div>`
      : "";
  const rowsHtml = items
    .map((it) => {
      const groupHtml =
        it.group !== lastGroup ? `<div class="sidebar-group-title">${esc(it.group)}</div>` : "";
      lastGroup = it.group;
      const isSelected = it.key === currentKey;
      return `${groupHtml}${btn(
        `select-item:${activePeriod}:${it.key}`,
        `${it.dateLabel} · ${it.title}`,
        `<div class="index-item-top"><span>${esc(it.dateLabel)}</span></div><div class="index-item-title">${esc(it.title)}</div>`,
        `index-item ${isSelected ? "active" : ""}`
      )}`;
    })
    .join("");

  if (!rowsHtml) {
    return `<div class="sidebar-empty">${
      q
        ? `没有找到包含「${esc(q)}」的${periodLabel(activePeriod)}`
        : activeTag
          ? `当前没有带「#${esc(activeTag)}」的${periodLabel(activePeriod)}`
          : `还没有${periodLabel(activePeriod)}`
    }</div>`;
  }
  return hitHeader + rowsHtml;
}

function renderSidebarHtml(items: SidebarEntry[]): string {
  const counts = new Map<DigestPeriod, number>();
  for (const m of PERIOD_META) counts.set(m.id, 0);
  for (const d of allDigests) counts.set(d.period, (counts.get(d.period) ?? 0) + 1);

  const scaleHtml = `<div class="scale-tabs" role="tablist">${PERIOD_META.map((m) => {
    const c = counts.get(m.id) ?? 0;
    const countBadge = c > 0 ? `<small>${c}</small>` : "";
    return btn(
      `period:${m.id}`,
      m.label,
      `${m.unit}${countBadge}`,
      activePeriod === m.id ? "active" : "",
      `role="tab" aria-selected="${activePeriod === m.id}"`
    );
  }).join("")}</div>`;

  const searchHtml = `<div class="sidebar-search">
    ${icon("search", 14)}
    <input id="sidebar-q" type="text" value="${esc(sidebarQuery)}" placeholder="检索标题、正文或日期…" aria-label="检索左侧目录" autocomplete="off" />
    <button type="button" class="sidebar-q-clear${sidebarQuery ? " show" : ""}" id="sidebar-q-clear" data-act="clear-sidebar-q" title="清空检索" aria-label="清空检索">${icon("close", 12)}</button>
  </div>`;

  const tags = collectPeriodTags(activePeriod);
  if (activeTag && !tags.includes(activeTag)) activeTag = "";
  const tagBarHtml = tags.length
    ? `<div class="tag-bar">${btn(
        "filter-tag:",
        "显示全部",
        "全部",
        `tag-chip ${activeTag === "" ? "active" : ""}`
      )}${tags
        .map((t) =>
          btn(
            `filter-tag:${encodeURIComponent(t)}`,
            `筛选 #${t}`,
            `#${esc(t)}`,
            `tag-chip ${activeTag === t ? "active" : ""}`
          )
        )
        .join("")}</div>`
    : "";

  return `<aside class="sidebar">
    <div class="sidebar-top">${scaleHtml}${searchHtml}${tagBarHtml}</div>
    <div class="sidebar-list" id="sidebar-list">${renderSidebarRowsHtml(items)}</div>
  </aside>`;
}

function renderDrilldownHtml(period: DigestPeriod, periodKey: string): string {
  if (period === "week") {
    const weekDays = isoWeekDates(periodKey).reverse();
    const summarySet = new Set(days.map((d) => d.dayKey));
    const rows = weekDays
      .map((dk) => {
        const dg = findDigest("day", dk);
        if (!dg && !summarySet.has(dk)) return "";
        const { month, day, weekdayShort } = parseDayKey(dk);
        const title = dg?.title || "查看当日原记";
        return btn(
          `jump-day:${dk}`,
          `前往 ${dk}`,
          `<span class="drill-key">${month}/${day} ${weekdayShort}</span><span class="drill-title">${esc(title)}</span>${icon("next", 14)}`,
          "drill-row"
        );
      })
      .filter(Boolean)
      .join("");
    if (!rows) return "";
    return `<section class="drill-section"><div class="drill-head"><h2>这一周的日子</h2></div><div class="drill-list">${rows}</div></section>`;
  }

  if (period === "month") {
    const [y, m] = periodKey.split("-").map(Number);
    const weeks = allDigests
      .filter((d) => {
        if (d.period !== "week") return false;
        const dates = isoWeekDates(d.periodKey);
        return dates.some((dk) => dk.startsWith(`${periodKey}-`));
      })
      .sort((a, b) => b.periodKey.localeCompare(a.periodKey));

    const weekRows = weeks
      .map((w) => {
        const wNum = Number(w.periodKey.split("-W")[1]);
        return btn(
          `jump-digest:week:${w.periodKey}`,
          `前往 ${w.periodKey}`,
          `<span class="drill-key">第 ${wNum} 周</span><span class="drill-title">${esc(w.title || formatWeekSpan(w.periodKey))}</span>${icon("next", 14)}`,
          "drill-row"
        );
      })
      .join("");

    const calJump = btn(
      `open-cal-month:${y}-${String(m).padStart(2, "0")}`,
      "在月历中查看本月",
      "打开本月月历" + icon("arrow", 14),
      "inline-link"
    );

    return `<section class="drill-section">
      <div class="drill-head"><h2>这个月的周整理</h2>${calJump}</div>
      ${weekRows ? `<div class="drill-list">${weekRows}</div>` : `<p class="hint">本月还没有周整理，可直接打开月历翻看每日。</p>`}
    </section>`;
  }

  if (period === "year") {
    const months = allDigests
      .filter((d) => d.period === "month" && d.periodKey.startsWith(`${periodKey}-`))
      .sort((a, b) => b.periodKey.localeCompare(a.periodKey));
    if (!months.length) return "";
    const rows = months
      .map((mo) => {
        const mNum = Number(mo.periodKey.split("-")[1]);
        return btn(
          `jump-digest:month:${mo.periodKey}`,
          `前往 ${mo.periodKey}`,
          `<span class="drill-key">${mNum} 月</span><span class="drill-title">${esc(mo.title || mo.periodKey)}</span>${icon("next", 14)}`,
          "drill-row"
        );
      })
      .join("");
    return `<section class="drill-section"><div class="drill-head"><h2>这一年的月份</h2></div><div class="drill-list">${rows}</div></section>`;
  }

  return "";
}

function isRawExpanded(hasDigest: boolean): boolean {
  if (rawExpandedOverride !== null) return rawExpandedOverride;
  if (!hasDigest) return true;
  return expandRawDefault;
}

function renderRawTimelineHtml(): string {
  const list = dayEntries
    .filter((e) => (activeSource === "全部" || e.appName === activeSource) && (!hideNoise || !isLegacyNoiseEntry(e)))
    .slice()
    .sort((a, b) => new Date(b.timestamp).getTime() - new Date(a.timestamp).getTime());

  if (!list.length) {
    return `<div class="empty-state" style="padding:28px 16px">
      <p>${activeSource === "全部" ? "这一天还没有原始打字记录。照常在任意应用打字，停顿或回车后会自动收录。" : `这一天没有来自「${esc(activeSource)}」的记录。`}</p>
    </div>`;
  }

  const periods: [string, string, number, number][] = [
    ["夜晚", "moon", 18, 24],
    ["午后", "sun", 12, 18],
    ["上午", "sun", 9, 12],
    ["清晨", "dawn", 0, 9],
  ];

  return periods
    .map(([name, sym, start, end]) => {
      const rows = list.filter((e) => {
        const h = localHour(e.timestamp);
        return h >= start && h < end;
      });
      if (!rows.length) return "";
      return `<div class="raw-period">
        <div class="raw-period-title">${icon(sym, 15)}${name}</div>
        ${rows
          .map((e, idx) => {
            const prev = idx > 0 ? rows[idx - 1] : null;
            const ctxTitle = formatContextTitle(e);
            const prevCtxTitle = prev ? formatContextTitle(prev) : null;
            const isCont =
              prev !== null &&
              prev.appName === e.appName &&
              prevCtxTitle === ctxTitle &&
              Math.abs(new Date(prev.timestamp).getTime() - new Date(e.timestamp).getTime()) <= 20000;
            const text = e.editedText.trim()
              ? esc(e.editedText)
              : "<span style='color:var(--ink-3)'>(已清空)</span>";
            const hasDraft = e.hadEdits && e.rawText && e.rawText !== e.editedText;
            const ctxTooltip = [ctxTitle, e.contextUrl].filter(Boolean).join(" · ");
            return `<div class="entry-row${isCont ? " cont" : ""}" id="row-${esc(e.id)}">
              <div class="entry-meta"><time>${localHM(e.timestamp)}</time><span title="${esc(e.appName)}">${esc(e.appName)}</span></div>
              <div class="entry-body">
                ${ctxTitle && !isCont ? `<div class="entry-ctx" title="${esc(ctxTooltip)}">${esc(ctxTitle)}</div>` : ""}
                <div class="entry-text">${text}</div>
                ${
                  hasDraft
                    ? `<details class="entry-draft" ${showDraft ? "open" : ""}><summary>${icon("down", 12)}初稿</summary><p>${esc(e.rawText)}</p></details>`
                    : ""
                }
              </div>
              <div class="entry-ops">${ib("copy:" + e.id, "复制这段", "copy")}${ib("entry:" + e.id, "更多操作", "more")}</div>
            </div>`;
          })
          .join("")}
      </div>`;
    })
    .join("");
}

function renderRawSectionHtml(hasDigest: boolean): string {
  const expanded = isRawExpanded(hasDigest);
  const apps = dayAppNames(dayEntries);
  if (!apps.includes(activeSource)) activeSource = "全部";
  const countLabel = dayEntries.length > 0 ? `当日原记 · ${dayEntries.length} 段` : "当日原记";

  const filtersHtml =
    expanded && apps.length > 2
      ? `<div class="raw-filters">${apps
          .map((label) =>
            btn(
              `source:${encodeURIComponent(label)}`,
              `筛选 ${label}`,
              esc(label),
              `raw-filter-btn ${activeSource === label ? "chosen" : ""}`
            )
          )
          .join("")}</div>`
      : "";

  return `<section class="raw-section" id="raw-section">
    <div class="raw-head">
      ${btn(
        "toggle-raw",
        expanded ? "收起当日原记" : "展开当日原记",
        icon("down", 14) + esc(countLabel),
        `raw-toggle ${expanded ? "" : "collapsed"}`
      )}
      <div class="raw-actions">
        ${btn("share", "导出当日原记", icon("share", 14) + "导出", "ghost-btn", dayEntries.length ? "" : "disabled")}
        ${ib("daymenu", "当日操作", "more")}
      </div>
    </div>
    ${filtersHtml}
    ${expanded ? `<div class="raw-timeline" id="raw-timeline">${renderRawTimelineHtml()}</div>` : ""}
  </section>`;
}

function renderReaderHtml(items: SidebarEntry[]): string {
  const permHtml = renderPermissionBar();

  // For week/month/year with no digests at all
  if (activePeriod !== "day" && items.length === 0) {
    return `<div class="reader-scroll"><div class="reader-canvas">${permHtml}
      <div class="empty-state">
        ${icon("layers", 32)}
        <h3>还没有${periodLabel(activePeriod)}</h3>
        <p>KeyMemo 本身不内置模型，可通过 CLI 交由你信任的外部 AI 定时读取素材并加密写回：</p>
        <div class="no-digest-cli" style="max-width:520px;width:100%;text-align:left">${esc(digestCliSample(activePeriod, todayKey()))}</div>
        ${btn("copy-digest-cli", "复制整理命令", icon("copy", 14) + "复制整理命令", "ghost-btn")}
      </div>
    </div></div>`;
  }

  const key = currentItemKey();
  const idx = items.findIndex((it) => it.key === key);
  const hasPrev = idx >= 0 && idx < items.length - 1; // older item
  const hasNext = idx > 0; // newer item
  const dg = findDigest(activePeriod, key);
  const idKey = `${activePeriod}:${key}`;
  const isToday = activePeriod === "day" && key === todayKey();

  const headingDate = formatPeriodHeading(activePeriod, key);
  const titleText = dg?.title || (isToday ? "今天" : headingDate);

  const navArrows = `<div class="reader-date-nav">
    ${ib("nav-older", "上一篇（更早）", "prev", "", hasPrev ? "" : "disabled")}
    ${ib("nav-newer", "下一篇（更新）", "next", "", hasNext ? "" : "disabled")}
    <span>${esc(headingDate)}</span>
    ${activePeriod === "day" && !isToday ? btn("today", "回到今天", "回到今天", "inline-link") : ""}
  </div>`;

  const opsHtml = dg
    ? `<div class="reader-ops">
        ${ib("copy-digest:" + idKey, "复制整理手记", "copy")}
        ${ib("export-digest:" + idKey, "导出 Markdown", "share")}
        ${ib("edit-digest:" + idKey, "编辑整理手记", "edit")}
        ${ib("ask-del-digest:" + idKey, "删除整理手记", "trash")}
      </div>`
    : "";

  const tagsHtml =
    dg && dg.tags.length
      ? `<div class="reader-tags">${dg.tags
          .map((t) =>
            btn(
              `filter-tag:${encodeURIComponent(t)}`,
              `筛选 #${t}`,
              `#${esc(t)}`,
              `reader-tag ${activeTag === t ? "active" : ""}`
            )
          )
          .join("")}</div>`
      : "";

  const hasNoDayData = activePeriod === "day" && !dg && dayEntries.length === 0;
  const sticker = hasNoDayData && !isToday ? emptyDaySticker(key) : null;
  const bodyHtml = dg
    ? `<div class="md-body">${renderSafeMarkdown(dg.content)}</div>`
    : sticker
      ? `<div class="empty-day-card">
          <div class="empty-day-art">${sticker.svg}</div>
          <h3>${esc(sticker.label)} · 这一天没有记录</h3>
          <p>那天大概没碰这台电脑，或者处于暂停记录状态，安心留白就好。</p>
          ${btn("view:month", "返回月历", "返回月历翻看其他日子", "ghost-btn")}
        </div>`
      : `<div class="no-digest-box">
          <div>${isToday ? "今天还在持续记录中，等今天结束后可通过外部 AI 整理成手记。" : "这一天还没有整理手记，你依然可以浏览下方全部原始记录，或用 CLI 随时整理。"}</div>
          ${
            !isToday
              ? `<div class="no-digest-cli">${esc(digestCliSample("day", key))}</div>
                 <div>${btn("copy-digest-cli", "复制整理命令", icon("copy", 14) + "复制整理命令", "ghost-btn")}</div>`
              : ""
          }
        </div>`;

  const footerHtml =
    activePeriod === "day"
      ? hasNoDayData && !isToday
        ? ""
        : renderRawSectionHtml(Boolean(dg))
      : renderDrilldownHtml(activePeriod, key);

  return `<div class="reader-scroll" id="reader-scroll"><div class="reader-canvas">
    ${permHtml}
    <div class="reader-meta-row">${navArrows}${opsHtml}</div>
    <h1 class="reader-title">${esc(titleText)}</h1>
    ${tagsHtml}
    ${bodyHtml}
    ${footerHtml}
  </div></div>`;
}

function renderJournal(preserveSidebarScroll = false, preserveReaderScroll = false): void {
  const prevSidebarTop = $("#sidebar-list")?.scrollTop ?? 0;
  const prevReaderTop = $("#reader-scroll")?.scrollTop ?? 0;

  const items = buildSidebarItems(activePeriod);
  if (activePeriod === "day") {
    if (!selectedDayKey && items.length) {
      selectedDayKey = items[0].key;
    }
  } else {
    if (items.length && !items.some((it) => it.key === selectedDigestKey)) {
      selectedDigestKey = items[0].key;
    } else if (!items.length) {
      selectedDigestKey = "";
    }
  }

  page.innerHTML = `<div class="studio${sidebarCollapsed ? " sidebar-hidden" : ""}">
    ${renderSidebarHtml(items)}
    ${renderReaderHtml(items)}
  </div>`;

  if (preserveSidebarScroll) {
    const sb = $("#sidebar-list");
    if (sb) sb.scrollTop = prevSidebarTop;
  }
  if (preserveReaderScroll) {
    const rs = $("#reader-scroll");
    if (rs) rs.scrollTop = prevReaderTop;
  }
}

/* ==========================================================================
   Month Calendar View
   ========================================================================== */
function renderMonth(): void {
  const firstOfMonth = new Date(calendarYear, calendarMonth - 1, 1);
  const daysInMonth = new Date(calendarYear, calendarMonth, 0).getDate();
  const leadingBlanks = (firstOfMonth.getDay() + 6) % 7;
  const totalCells = leadingBlanks + daysInMonth;
  const trailingBlanks = (7 - (totalCells % 7)) % 7;

  const summaryMap = new Map(days.map((d) => [d.dayKey, d]));
  const today = todayKey();
  const monthKey = `${calendarYear}-${String(calendarMonth).padStart(2, "0")}`;
  const monthDigest = findDigest("month", monthKey);

  let activeDayCount = 0;
  let monthEntryTotal = 0;
  let monthDigestCount = 0;
  for (let d = 1; d <= daysInMonth; d++) {
    const key = `${monthKey}-${String(d).padStart(2, "0")}`;
    const sum = summaryMap.get(key);
    const dg = findDigest("day", key);
    if (sum || dg) activeDayCount++;
    if (sum) monthEntryTotal += sum.entryCount;
    if (dg) monthDigestCount++;
  }

  const blanksStart = '<div class="cal-blank"></div>'.repeat(leadingBlanks);
  const blanksEnd = '<div class="cal-blank"></div>'.repeat(trailingBlanks);

  const dayCells = Array.from({ length: daysInMonth }, (_, idx) => {
    const d = idx + 1;
    const key = `${monthKey}-${String(d).padStart(2, "0")}`;
    const sum = summaryMap.get(key);
    const dg = findDigest("day", key);
    const preview = dg?.title || dayPreviewCache.get(key);
    const active = Boolean(sum || dg);
    const isFuture = key > today;
    const isPastEmpty = !active && !isFuture && key < today;
    const isBusy = Boolean(sum && sum.entryCount >= 120);

    const cls = [
      "cal-cell",
      key === today ? "now" : "",
      key === selectedDayKey ? "current" : "",
      !active ? "blank" : "",
      isPastEmpty ? "empty-past" : "",
      isFuture ? "future" : "",
      dg ? "has-digest" : "",
      isBusy ? "busy" : "",
    ]
      .filter(Boolean)
      .join(" ");

    const countBadge = sum
      ? `<span class="cal-count">${sum.entryCount} 段</span>`
      : key === today
        ? '<span class="cal-count today-tag">今天</span>'
        : "";

    let midHtml = "";
    if (active) {
      const snippet = preview
        ? `<span class="cal-snippet">${esc(preview)}</span>`
        : sum
          ? `<span class="cal-snippet">${sum.entryCount} 段原记</span>`
          : "";
      const tagsHtml =
        dg && dg.tags.length
          ? `<div class="cal-tags">${dg.tags
              .slice(0, 2)
              .map((t) => `<span class="cal-tag">#${esc(t)}</span>`)
              .join("")}</div>`
          : "";
      midHtml = `<div class="cal-body">${snippet}</div>${tagsHtml}`;
    } else if (isPastEmpty) {
      const st = emptyDaySticker(key);
      midHtml = `<div class="cal-empty-fill" title="${esc(st.label)}">${st.svg}<span>${esc(st.label)}</span></div>`;
    } else if (key === today) {
      midHtml = `<div class="cal-empty-fill today-wait"><span>等待今天的第一段字…</span></div>`;
    }

    return btn(
      `jump-day:${key}`,
      `${calendarYear} 年 ${calendarMonth} 月 ${d} 日`,
      `<div class="cal-cell-top"><span class="cal-day-num">${d}</span>${countBadge}</div>${midHtml}`,
      cls
    );
  }).join("");

  const monthDigestBtn = monthDigest
    ? btn(
        `jump-digest:month:${monthKey}`,
        `阅读 ${calendarMonth} 月整理`,
        "本月整理" + icon("arrow", 14),
        "ghost-btn"
      )
    : "";

  const pulseText =
    activeDayCount > 0
      ? `记录 ${activeDayCount} 天 · ${monthEntryTotal.toLocaleString("zh-CN")} 段原记${monthDigestCount ? ` · ${monthDigestCount} 篇手记` : ""}`
      : "这个月还没有记录";

  page.innerHTML = `<div class="month-scroll"><div class="month-wrap">
    <div class="month-head">
      <div class="month-title-stack">
        <div class="month-title-group">
          <h1>${calendarMonth} 月<small>${calendarYear}</small></h1>
          <div class="month-nav-btns">
            ${ib("prev-month", "上个月", "prev")}
            ${ib("next-month", "下个月", "next")}
          </div>
        </div>
        <div class="month-pulse">${esc(pulseText)}</div>
      </div>
      <div class="month-head-right">
        ${monthDigestBtn}
        ${btn("today", "回到今天", "今天", "ghost-btn")}
      </div>
    </div>
    <div class="cal-head">${[..."一二三四五六日"].map((w) => `<strong>周${w}</strong>`).join("")}</div>
    <div class="cal-grid">${blanksStart}${dayCells}${blanksEnd}</div>
  </div></div>`;

  hydrateMonthPreviews(calendarYear, calendarMonth);
}

async function hydrateMonthPreviews(year: number, month: number): Promise<void> {
  const prefix = `${year}-${String(month).padStart(2, "0")}-`;
  const missing = days
    .filter((d) => d.dayKey.startsWith(prefix) && !findDigest("day", d.dayKey) && !dayPreviewCache.has(d.dayKey))
    .slice(0, 31);
  if (missing.length === 0) return;

  let updated = false;
  for (const d of missing) {
    try {
      const list = await api.getDayEntries(d.dayKey);
      const first = list.find((e) => e.editedText.trim().length > 0);
      dayPreviewCache.set(d.dayKey, first ? first.editedText.trim() : `${d.entryCount} 段原记`);
      updated = true;
    } catch {
      break;
    }
  }
  if (updated && view === "month" && calendarYear === year && calendarMonth === month && !isCover()) {
    renderMonth();
  }
}

/* ==========================================================================
   Main Refresh Coordinator
   ========================================================================== */
function refresh(preserveSidebarScroll = false, preserveReaderScroll = false): void {
  document.body.classList.toggle("opening", isCover());
  applyThemeAndTypography();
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
  } else {
    renderJournal(preserveSidebarScroll, preserveReaderScroll);
  }
}

/* ==========================================================================
   Modals (Search, Preferences, Privacy, Password, Status, Edit, Export)
   ========================================================================== */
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
    "全局搜索",
    `<div class="query-box">${icon("search", 17)}<input id="q-input" type="search" placeholder="搜索整理手记、原话、窗口标题或应用" aria-label="全局搜索" autocomplete="off"></div>
     <div id="by" class="raw-filters" style="margin-top:0"></div>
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
      searchQuery ? api.searchDigests(searchQuery, 25) : Promise.resolve(allDigests.slice(0, 8)),
    ]);
    searchItems = entries;
    searchDigestItems = digests;
  } catch {
    return;
  }

  const apps = dayAppNames(searchItems);
  if (!apps.includes(searchAppFilter)) searchAppFilter = "全部";
  const byEl = $("#by");
  if (byEl) {
    byEl.innerHTML =
      apps.length > 2
        ? apps
            .map((label) =>
              btn(
                `sfilter:${encodeURIComponent(label)}`,
                `筛选 ${label}`,
                esc(label),
                `raw-filter-btn ${searchAppFilter === label ? "chosen" : ""}`
              )
            )
            .join("")
        : "";
  }

  const highlight = (text: string) => {
    if (!searchQuery) return esc(text);
    const escaped = esc(text);
    const re = new RegExp(esc(searchQuery).replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi");
    return escaped.replace(re, (m) => `<mark>${m}</mark>`);
  };

  const digestHitsHtml =
    searchAppFilter === "全部" && searchDigestItems.length
      ? `<h3>${searchQuery ? "整理手记" : "最近手记"}</h3>` +
        searchDigestItems
          .map((d) => {
            const snippet = d.content.replace(/\s+/g, " ").slice(0, 96);
            const label = d.title ? `${d.periodKey} · ${d.title}` : d.periodKey;
            return btn(
              `jump-digest:${d.period}:${d.periodKey}`,
              `前往 ${label}`,
              `<time>${esc(periodLabel(d.period))}</time><span class="match-body"><span class="match-ctx">${highlight(label)}</span><span>${highlight(snippet)}</span></span>${icon("next", 14)}`,
              "match-row"
            );
          })
          .join("")
      : "";

  const filtered = searchItems.filter((e) => searchAppFilter === "全部" || e.appName === searchAppFilter);
  let lastDay = "";
  const entryHitsHtml = filtered
    .map((e) => {
      const meta = parseDayKey(e.dayKey);
      const heading =
        lastDay !== e.dayKey ? `<h3>${meta.year} 年 ${meta.month} 月 ${meta.day} 日 · ${meta.weekdayShort}</h3>` : "";
      lastDay = e.dayKey;
      const preview = (e.editedText.trim() || e.rawText).slice(0, 140);
      const ctxTitle = formatContextTitle(e);
      const ctxLine = ctxTitle ? `${e.appName} · ${ctxTitle}` : e.appName;
      return `${heading}${btn(
        `jump-entry:${e.dayKey}:${e.id}`,
        `前往 ${e.dayKey}`,
        `<time>${localHM(e.timestamp)}</time><span class="match-body"><span class="match-ctx">${highlight(ctxLine)}</span><span>${highlight(preview)}</span></span>${icon("next", 14)}`,
        "match-row"
      )}`;
    })
    .join("");

  matchesEl.innerHTML =
    digestHitsHtml + entryHitsHtml ||
    '<div class="empty-state" style="padding:36px 12px"><h3>没有找到相符的内容</h3><p>换个关键词，或切换应用筛选看看。</p></div>';
}

function openStatusSheet(): void {
  if (!overview) return;
  if (overview.captureStatus.state === "permissionRequired") {
    openPermissionGuideSheet();
    return;
  }
  const st = statusSummary(overview);
  const isPaused = overview.isPaused;
  const countLine =
    overview.sessionCapturedCount > 0 ? `本次运行已加密收录 ${overview.sessionCapturedCount} 段记录。` : "后台正静默等待输入，所有记录仅存于本机。";
  popup(
    "采集状态",
    `<div class="status-row" style="margin-bottom:12px"><i class="live-dot ${st.dot}"></i><span>${esc(st.label)}</span></div>
     <p class="hint">${countLine}</p>
     ${btn(
       "toggle-pause",
       isPaused ? "恢复后台记录" : "暂停后台记录",
       icon(isPaused ? "play" : "pause") + (isPaused ? "恢复后台记录" : "暂停后台记录"),
       "line-btn"
     )}
     ${btn("privacy", "隐私与黑名单设置", icon("shield") + "隐私与黑名单设置" + icon("next", 14), "line-btn")}
     ${btn("reveal-vault", "在访达打开档案目录", icon("folder") + "在访达打开档案目录" + icon("next", 14), "line-btn")}`
  );
}

function openPreferencesModal(): void {
  const isPaused = overview?.isPaused ?? false;
  const styleCardsHtml = `<div class="style-cards">${STYLE_META.map((s) =>
    btn(
      `style:${s.id}`,
      `${s.name}主题`,
      `<span class="style-preview p-${s.id}"><i></i><i></i></span><strong>${s.name}</strong><small>${s.desc}</small>`,
      `style-card ${styleTheme === s.id ? "picked" : ""}`,
      `aria-pressed="${styleTheme === s.id}"`
    )
  ).join("")}</div>`;

  popup(
    "阅读与偏好",
    `${styleCardsHtml}
    <div class="pref-row">外观明暗<div class="seg">${MODE_LABELS.map((t, i) =>
      btn(`mode:${i}`, t, t, appearanceMode === i ? "picked" : "")
    ).join("")}</div></div>
    <div class="pref-row">正文字体<div class="seg">${["黑体", "宋体"]
      .map((t, i) => btn(`font:${i}`, t, t, Number(songFont) === i ? "picked" : ""))
      .join("")}</div></div>
    <div class="pref-row">阅读字号<div class="seg">${["小", "中", "大"]
      .map((t, i) => btn(`size:${i}`, t, t, sizeIdx === i ? "picked" : ""))
      .join("")}</div></div>
    <div class="pref-row">有整理时默认展开原记${btn(
      "expand-raw-default",
      "有整理时默认展开原记",
      "<i></i>",
      `toggle ${expandRawDefault ? "on" : ""}`,
      `role="switch" aria-checked="${expandRawDefault}"`
    )}</div>
    <div class="pref-row">默认展开初稿${btn(
      "draft",
      "默认展开初稿",
      "<i></i>",
      `toggle ${showDraft ? "on" : ""}`,
      `role="switch" aria-checked="${showDraft}"`
    )}</div>
    <div class="pref-row">隐藏极短噪音${btn(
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
      "line-btn"
    )}
    ${
      overview?.biometricAvailable
        ? `<div class="pref-row">
             <div class="pref-label"><span>触控 ID 解锁</span><small>仅存于本机钥匙串，不联网同步</small></div>
             ${btn(
               "toggle-biometric",
               "触控 ID 解锁",
               "<i></i>",
               `toggle ${overview.biometricEnabled ? "on" : ""}`,
               `role="switch" aria-checked="${overview.biometricEnabled}"`
             )}
           </div>`
        : ""
    }
    ${btn("privacy", "记录与隐私", icon("shield") + "记录与隐私" + icon("next", 15), "line-btn")}
    ${btn("passwd-sheet", "修改主密码", icon("key") + "修改主密码" + icon("next", 15), "line-btn")}
    <div class="shortcuts-foot"><span>搜索 <kbd>⌘K</kbd></span><span>锁定 <kbd>⌘L</kbd></span><span>目录 <kbd>⌘\\</kbd></span><span>设置 <kbd>⌘,</kbd></span></div>`,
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
    .map((r) => `<span class="chip">${esc(r.name)}${btn("rm-rule:" + encodeURIComponent(r.id), "移除", "×")}</span>`)
    .join("");
  const titleKwChips = (cfg.excludedTitleKeywords ?? [])
    .map((kw) => `<span class="chip">${esc(kw)}${btn("rm-title-kw:" + encodeURIComponent(kw), "移除", "×")}</span>`)
    .join("");

  popup(
    "记录与隐私",
    `<div class="pref-row no-border">
       <div class="pref-label"><span>开机自动启动</span><small>登录后在托盘静默加密记录</small></div>
       ${btn("cfg-autostart", "开机自动启动", "<i></i>", `toggle ${cfg.autostartEnabled ? "on" : ""}`)}
     </div>
     <div class="pref-row">
       <div class="pref-label"><span>自动锁定</span><small>关闭窗口始终立即锁定</small></div>
       <div class="seg">${lockOpts
         .map((o) => btn(`cfg-lock:${o.value}`, o.label, o.label, cfg.autoLockMinutes === o.value ? "picked" : ""))
         .join("")}</div>
     </div>
     <div class="pref-row">
       <div class="pref-label"><span>记录剪贴板粘贴</span><small>关闭时仅记 [⌘V]</small></div>
       ${btn("cfg-paste", "记录剪贴板粘贴", "<i></i>", `toggle ${cfg.includePasteContent ? "on" : ""}`)}
     </div>
     <div class="pref-row">
       <div class="pref-label"><span>停顿分段</span><small>超过该秒数另起一段</small></div>
       <div style="display:flex;align-items:center;gap:6px">
         <input id="cfg-idle-input" class="pref-num" type="number" min="1" max="30" step="0.5" value="${cfg.idleFlushSecs}" />
         <span style="color:var(--ink-2);font-size:12.5px">秒</span>
       </div>
     </div>
     <div class="block-section">
       <h3>隐私黑名单</h3>
       <p class="hint" style="margin-bottom:8px">系统密码框与以下应用内的输入始终自动跳过。</p>
       <div class="rule-add">
         <input id="new-rule-input" placeholder="应用名或 Bundle ID" />
         ${btn("add-rule", "添加", "添加", "ghost-btn")}
       </div>
       <div class="chips">${chips}</div>
     </div>
     <div class="block-section">
       <h3>敏感窗口标题屏蔽</h3>
       <p class="hint" style="margin-bottom:8px">窗口标题包含以下关键词时自动跳过（如无痕浏览、收银台、2FA）。</p>
       <div class="rule-add">
         <input id="new-title-kw-input" placeholder="添加窗口标题关键词" />
         ${btn("add-title-kw", "添加", "添加", "ghost-btn")}
       </div>
       <div class="chips">${titleKwChips}</div>
     </div>
     <div class="block-section">
       <h3>本地档案与 AI 命令行</h3>
       <div class="code-box">${esc(overview.vaultDir)}</div>
       <div style="margin-top:10px;display:flex;gap:8px;flex-wrap:wrap">
         ${btn("reveal-vault", "打开档案目录", icon("folder", 14) + "在访达打开", "ghost-btn")}
         ${btn("copy-cli", "复制 CLI 命令", icon("copy", 14) + "复制 AI 命令行", "ghost-btn")}
         ${overview.captureStatus.state === "permissionRequired" ? btn("perm-guide", "系统权限引导", icon("shield", 14) + "权限引导", "ghost-btn") : ""}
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

function openEnableBiometricSheet(): void {
  popup(
    "启用触控 ID 解锁",
    `<p class="hint">输入一次当前主密码并验证触控 ID，后续翻看手记即可轻触解锁。口令仅加密保存在本机钥匙串，不上传云端。</p>
     <form id="bio-enable-form" autocomplete="off">
       <label class="field" style="margin-bottom:10px">
         <input id="bio-pw" autocomplete="off" type="password" placeholder="输入当前主密码" aria-label="当前主密码" required>
         ${ib("eye:bio-pw", "显示密码", "eye")}
       </label>
       <output role="alert" class="auth-err" id="bio-err"></output>
       <div class="actions">
         <button class="primary bio-btn" type="submit">${icon("touchid", 16)}<span>验证触控 ID 并开启</span></button>
       </div>
     </form>`,
    "",
    "prefs"
  );

  $("#bio-pw")?.focus();
  const form = $("#bio-enable-form") as HTMLFormElement;
  form.onsubmit = async (ev) => {
    ev.preventDefault();
    const pw = ($("#bio-pw") as HTMLInputElement).value;
    const out = $("#bio-err")!;
    if (!pw) {
      out.textContent = "请输入当前主密码。";
      return;
    }
    const submitBtn = form.querySelector("button[type=submit]") as HTMLButtonElement;
    submitBtn.disabled = true;
    out.textContent = "";
    try {
      overview = await api.enableBiometric(pw);
      openPreferencesModal();
      say("已启用触控 ID 解锁");
    } catch (err) {
      const msg = String(err);
      out.textContent = msg.includes("BIOMETRIC_CANCELLED") ? "已取消触控 ID 验证。" : msg;
      submitBtn.disabled = false;
    }
  };
}

function openPasswordSheet(): void {
  const field = (id: string, name: string) =>
    `<label class="field" style="margin-bottom:10px"><input id="${id}" autocomplete="off" type="password" placeholder="${name}" aria-label="${name}" required>${ib(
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
       <output role="alert" class="auth-err" id="pw-err"></output>
       <div class="actions"><button class="primary" type="submit">更新主密码</button></div>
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
    `<p class="hint">KeyMemo 通过读取输入法候选与按键状态在后台静默记录，不录屏、不联网。</p>
     <p class="hint">当前状态：辅助功能（${ax}）· 输入监控（${inp}）。在系统设置中勾选或添加 <code>/Applications/KeyMemo.app</code>，完成后点「重启生效」。</p>
     ${btn("open-perm:accessibility", "打开辅助功能设置", icon("shield") + "打开辅助功能设置", "line-btn")}
     ${btn("open-perm:input", "打开输入监控设置", icon("settings") + "打开输入监控设置", "line-btn")}
     ${btn("reveal-app", "在访达定位 KeyMemo.app", icon("folder") + "在访达中定位 KeyMemo.app", "line-btn")}
     <div class="actions">
       ${btn("retry-capture", "重新检测权限", "重新检测", "ghost-btn")}
       ${btn("restart-app", "重启 KeyMemo 使权限生效", "重启生效", "primary")}
     </div>`
  );
}

function openExportModal(): void {
  const { month, day } = parseDayKey(selectedDayKey);
  popup(
    `导出 ${month} 月 ${day} 日原记`,
    `<p class="hint">随时带走你的文字，或直接复制结构化数据喂给 AI 做回顾整理。</p>
     ${btn("export-md-copy", "复制 Markdown", icon("file") + "复制 Markdown", "line-btn")}
     ${btn("export-md-download", "下载 Markdown 文件", icon("share") + "下载 .md 文件", "line-btn")}
     ${btn("export-jsonl", "复制给 AI", icon("copy") + "复制给 AI <small>JSONL</small>", "line-btn")}`
  );
}

function openEditDigestModal(period: DigestPeriod, periodKey: string): void {
  const existing = findDigest(period, periodKey);
  if (!existing) return;
  popup(
    `编辑${periodLabel(period)} · ${periodKey}`,
    `<form id="edit-digest-form" class="edit-digest-form" autocomplete="off">
      <label>标题<input id="dg-title" value="${esc(existing.title)}" placeholder="一句话概括这一阶段" /></label>
      <label>标签（逗号分隔）<input id="dg-tags" value="${esc(existing.tags.join(", "))}" placeholder="工作, 生活" /></label>
      <label>正文（Markdown）<textarea id="dg-content" required>${esc(existing.content)}</textarea></label>
      <output role="alert" class="auth-err" id="dg-err"></output>
      <div class="actions">
        ${btn("close", "取消", "取消", "ghost-btn")}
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
      refresh(true, true);
      say("已加密保存整理手记");
    } catch (err) {
      out.textContent = String(err);
    }
  };
}

function openConfirmDelete(entry?: MemoEntry): void {
  const { month, day } = parseDayKey(selectedDayKey);
  popup(
    entry ? "删除这段原记？" : `删除 ${month} 月 ${day} 日的全部原记？`,
    `<p class="hint">${
      entry ? esc((entry.editedText || entry.rawText).slice(0, 160)) : "这一天的全部原始正文与初稿都会永久移除，无法恢复。"
    }</p>
    <div class="actions">${btn("close", "取消", "取消", "ghost-btn")}${btn(
      entry ? `confirm-del-entry:${entry.id}` : "confirm-del-day",
      "确认删除",
      "确认删除",
      "primary"
    )}</div>`
  );
}

function openConfirmDeleteDigest(period: DigestPeriod, periodKey: string): void {
  const existing = findDigest(period, periodKey);
  const label = existing?.title ? `${periodKey} · ${existing.title}` : periodKey;
  popup(
    `删除这篇${periodLabel(period)}？`,
    `<p class="hint">${esc(label)}。仅移除整理手记，不会影响原始输入记录。</p>
    <div class="actions">${btn("close", "取消", "取消", "ghost-btn")}${btn(
      `confirm-del-digest:${period}:${periodKey}`,
      "确认删除",
      "确认删除",
      "primary"
    )}</div>`
  );
}

/* ==========================================================================
   State Sync & Helpers
   ========================================================================== */
async function copyText(text: string, msg = "已复制"): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    say(msg);
  } catch {
    popup("请手动复制", `<textarea class="edit-digest-form" style="width:100%;height:200px;padding:10px;border:1px solid var(--line);border-radius:8px" readonly>${esc(text)}</textarea>`);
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

async function syncUnlockedState(preferredDay?: string): Promise<void> {
  const [dayList, digestList] = await Promise.all([api.getDaySummaries(), api.listDigests()]);
  days = dayList;
  allDigests = digestList;
  if (preferredDay) {
    selectedDayKey = preferredDay;
  } else {
    const latestDayDigest = allDigests
      .filter((d) => d.period === "day")
      .sort((a, b) => b.periodKey.localeCompare(a.periodKey))[0];
    if (days.some((d) => d.dayKey === selectedDayKey) || findDigest("day", selectedDayKey)) {
      // keep current
    } else if (days[0]?.dayKey) {
      selectedDayKey = days[0].dayKey;
    } else if (latestDayDigest) {
      selectedDayKey = latestDayDigest.periodKey;
    } else {
      selectedDayKey = todayKey();
    }
  }
  const { year, month } = parseDayKey(selectedDayKey);
  calendarYear = year;
  calendarMonth = month;
  dayEntries = await api.getDayEntries(selectedDayKey);
  const first = dayEntries.find((e) => e.editedText.trim().length > 0);
  if (first) dayPreviewCache.set(selectedDayKey, first.editedText.trim());
}

async function selectDay(dayKey: string, opts: { expandRaw?: boolean; focusEntryId?: string; preserveSidebar?: boolean } = {}): Promise<void> {
  selectedDayKey = dayKey;
  activePeriod = "day";
  view = "journal";
  const { year, month } = parseDayKey(dayKey);
  calendarYear = year;
  calendarMonth = month;
  activeSource = "全部";
  rawExpandedOverride = opts.expandRaw === undefined ? null : opts.expandRaw;
  const [entries, digestList] = await Promise.all([api.getDayEntries(dayKey), api.listDigests()]);
  dayEntries = entries;
  allDigests = digestList;
  refresh(Boolean(opts.preserveSidebar), false);
  if (opts.focusEntryId) {
    window.requestAnimationFrame(() => {
      const el = document.getElementById(`row-${opts.focusEntryId}`);
      if (el) {
        el.scrollIntoView({ behavior: "smooth", block: "center" });
        el.classList.add("focus-entry");
      }
    });
  }
}

async function selectPeriodItem(period: DigestPeriod, key: string, preserveSidebar = true): Promise<void> {
  if (period === "day") {
    await selectDay(key, { preserveSidebar });
    return;
  }
  view = "journal";
  activePeriod = period;
  selectedDigestKey = key;
  allDigests = await api.listDigests();
  refresh(preserveSidebar, false);
}

async function stepItem(direction: "older" | "newer"): Promise<void> {
  const items = buildSidebarItems(activePeriod);
  const idx = items.findIndex((it) => it.key === currentItemKey());
  if (idx < 0) return;
  const target = direction === "older" ? items[idx + 1] : items[idx - 1];
  if (!target) return;
  await selectPeriodItem(activePeriod, target.key, true);
}

async function lockNow(): Promise<void> {
  unlockShowPassword = false;
  autoBioArmed = false;
  panel.close();
  panel.innerHTML = "";
  overview = await api.lockVault();
  days = [];
  dayEntries = [];
  allDigests = [];
  searchDigestItems = [];
  dayPreviewCache.clear();
  activeSource = "全部";
  activeTag = "";
  sidebarQuery = "";
  rawExpandedOverride = null;
  view = "journal";
  refresh();
}

/* ==========================================================================
   Event Delegation
   ========================================================================== */
document.addEventListener("click", async (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>("button[data-act]");
  if (!b || b.disabled) return;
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
    case "toggle-sidebar": {
      sidebarCollapsed = !sidebarCollapsed;
      localStorage.setItem("km.sidebar", sidebarCollapsed ? "0" : "1");
      refresh(true, true);
      break;
    }
    case "toggle-mode": {
      appearanceMode = isDark ? 1 : 2;
      localStorage.setItem("km.theme", String(appearanceMode));
      applyThemeAndTypography();
      renderBar();
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      break;
    }
    case "cycle-style": {
      const order: StyleTheme[] = ["paper", "native", "darkroom"];
      styleTheme = order[(order.indexOf(styleTheme) + 1) % order.length];
      localStorage.setItem("km.style", styleTheme);
      applyThemeAndTypography();
      renderBar();
      const label = STYLE_META.find((s) => s.id === styleTheme)?.name ?? styleTheme;
      say(`已切换到「${label}」风格`);
      break;
    }
    case "style": {
      if (val === "paper" || val === "native" || val === "darkroom") {
        styleTheme = val;
        localStorage.setItem("km.style", styleTheme);
        applyThemeAndTypography();
        renderBar();
        if (panel.open && panel.className === "prefs") openPreferencesModal();
      }
      break;
    }
    case "mode": {
      appearanceMode = Number(val);
      localStorage.setItem("km.theme", String(appearanceMode));
      applyThemeAndTypography();
      renderBar();
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      break;
    }
    case "font": {
      songFont = val === "1";
      localStorage.setItem("km.song", songFont ? "1" : "0");
      applyThemeAndTypography();
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      break;
    }
    case "size": {
      sizeIdx = Number(val);
      localStorage.setItem("km.size", String(sizeIdx));
      applyThemeAndTypography();
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      break;
    }
    case "expand-raw-default": {
      expandRawDefault = !expandRawDefault;
      localStorage.setItem("km.expandRaw", expandRawDefault ? "1" : "0");
      rawExpandedOverride = null;
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      if (view === "journal" && activePeriod === "day") refresh(true, true);
      break;
    }
    case "draft": {
      showDraft = !showDraft;
      localStorage.setItem("km.draft", showDraft ? "1" : "0");
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      if (view === "journal" && activePeriod === "day") refresh(true, true);
      break;
    }
    case "hide-noise": {
      hideNoise = !hideNoise;
      localStorage.setItem("km.hideNoise", hideNoise ? "1" : "0");
      if (panel.open && panel.className === "prefs") openPreferencesModal();
      if (view === "journal" && activePeriod === "day") refresh(true, true);
      break;
    }
    case "view": {
      view = val === "month" ? "month" : "journal";
      allDigests = await api.listDigests();
      refresh();
      break;
    }
    case "period": {
      activePeriod = val as DigestPeriod;
      activeTag = "";
      allDigests = await api.listDigests();
      const items = buildSidebarItems(activePeriod);
      if (activePeriod === "day") {
        if (items.length && !items.some((i) => i.key === selectedDayKey)) {
          await selectDay(items[0].key, { preserveSidebar: false });
        } else {
          refresh(false, false);
        }
      } else {
        selectedDigestKey = items[0]?.key ?? "";
        refresh(false, false);
      }
      break;
    }
    case "filter-tag": {
      const decoded = val ? decodeURIComponent(val) : "";
      activeTag = activeTag === decoded ? "" : decoded;
      refresh(false, true);
      break;
    }
    case "clear-sidebar-q": {
      sidebarQuery = "";
      const qInput = $("#sidebar-q") as HTMLInputElement | null;
      if (qInput) {
        qInput.value = "";
        qInput.focus();
      }
      $("#sidebar-q-clear")?.classList.remove("show");
      const listEl = $("#sidebar-list");
      if (listEl) listEl.innerHTML = renderSidebarRowsHtml(buildSidebarItems(activePeriod));
      break;
    }
    case "select-item": {
      const sep = val.indexOf(":");
      const p = val.slice(0, sep) as DigestPeriod;
      const k = val.slice(sep + 1);
      await selectPeriodItem(p, k, true);
      break;
    }
    case "jump-day": {
      panel.close();
      activeTag = "";
      sidebarQuery = "";
      await selectDay(val, { preserveSidebar: false });
      break;
    }
    case "jump-digest": {
      const sep = val.indexOf(":");
      const p = val.slice(0, sep) as DigestPeriod;
      const k = val.slice(sep + 1);
      panel.close();
      activeTag = "";
      sidebarQuery = "";
      await selectPeriodItem(p, k, false);
      break;
    }
    case "jump-entry": {
      const sep = val.indexOf(":");
      const dk = val.slice(0, sep);
      const eid = val.slice(sep + 1);
      panel.close();
      activeTag = "";
      sidebarQuery = "";
      await selectDay(dk, { expandRaw: true, focusEntryId: eid, preserveSidebar: false });
      break;
    }
    case "open-cal-month": {
      const [y, m] = val.split("-").map(Number);
      if (y && m) {
        calendarYear = y;
        calendarMonth = m;
        view = "month";
        refresh();
      }
      break;
    }
    case "nav-older":
      await stepItem("older");
      break;
    case "nav-newer":
      await stepItem("newer");
      break;
    case "today": {
      const tk = todayKey();
      const { year, month } = parseDayKey(tk);
      calendarYear = year;
      calendarMonth = month;
      if (view === "month") {
        selectedDayKey = tk;
        renderMonth();
      } else {
        activeTag = "";
        await selectDay(tk, { preserveSidebar: false });
      }
      break;
    }
    case "prev-month": {
      calendarMonth--;
      if (calendarMonth < 1) {
        calendarMonth = 12;
        calendarYear--;
      }
      renderMonth();
      break;
    }
    case "next-month": {
      calendarMonth++;
      if (calendarMonth > 12) {
        calendarMonth = 1;
        calendarYear++;
      }
      renderMonth();
      break;
    }
    case "toggle-raw": {
      const hasDigest = Boolean(findDigest("day", selectedDayKey));
      rawExpandedOverride = !isRawExpanded(hasDigest);
      const slot = $("#raw-section");
      if (slot) slot.outerHTML = renderRawSectionHtml(hasDigest);
      break;
    }
    case "source": {
      activeSource = decodeURIComponent(val);
      const hasDigest = Boolean(findDigest("day", selectedDayKey));
      const slot = $("#raw-section");
      if (slot) slot.outerHTML = renderRawSectionHtml(hasDigest);
      break;
    }
    case "sfilter": {
      searchAppFilter = decodeURIComponent(val);
      await runSearch();
      break;
    }
    case "search":
      await openSearchModal();
      break;
    case "lock":
      await lockNow();
      break;
    case "prefs":
      openPreferencesModal();
      break;
    case "status-sheet":
      openStatusSheet();
      break;
    case "privacy":
      openPrivacySheet();
      break;
    case "passwd-sheet":
      openPasswordSheet();
      break;
    case "bio-unlock":
      await triggerBiometricUnlock();
      break;
    case "use-pw-unlock":
      unlockShowPassword = true;
      autoBioArmed = false;
      renderUnlockCover();
      break;
    case "use-bio-unlock":
      unlockShowPassword = false;
      renderUnlockCover();
      await triggerBiometricUnlock();
      break;
    case "toggle-unlock-bio": {
      unlockEnableBio = !unlockEnableBio;
      const sw = document.querySelector<HTMLButtonElement>('button[data-act="toggle-unlock-bio"]');
      if (sw) {
        sw.classList.toggle("on", unlockEnableBio);
        sw.setAttribute("aria-checked", String(unlockEnableBio));
      } else {
        renderUnlockCover();
      }
      break;
    }
    case "toggle-biometric": {
      if (!overview?.biometricAvailable) break;
      if (overview.biometricEnabled) {
        try {
          overview = await api.disableBiometric();
          openPreferencesModal();
          say("已关闭触控 ID 解锁");
        } catch (err) {
          say(String(err));
        }
      } else {
        openEnableBiometricSheet();
      }
      break;
    }
    case "perm-guide":
      openPermissionGuideSheet();
      break;
    case "close":
      panel.close();
      break;
    case "share":
      openExportModal();
      break;
    case "daymenu": {
      popup(
        `当日操作 · ${selectedDayKey}`,
        `${btn("export-md-copy", "复制当日原记 Markdown", icon("file") + "复制当日原记（Markdown）", "line-btn")}
         ${btn("export-jsonl", "复制给 AI", icon("copy") + "复制给 AI <small>JSONL</small>", "line-btn")}
         ${btn("ask-del-day", "删除这一天的原记", icon("trash") + "删除这一天的全部原记", "line-btn")}`
      );
      break;
    }
    case "entry": {
      const entry = dayEntries.find((r) => r.id === val);
      if (!entry) break;
      popup(
        `${localHM(entry.timestamp)} · ${entry.appName}`,
        `<p class="hint">${esc((entry.editedText || entry.rawText).slice(0, 140))}</p>
         ${btn("copy:" + entry.id, "复制正文", icon("copy") + "复制正文", "line-btn")}
         ${
           entry.hadEdits && entry.rawText
             ? btn("copy-raw:" + entry.id, "复制初稿", icon("file") + "复制原始敲击初稿", "line-btn")
             : ""
         }
         ${btn("ask-del-entry:" + entry.id, "删除这段", icon("trash") + "删除这段原记", "line-btn")}`
      );
      break;
    }
    case "copy": {
      const entry = dayEntries.find((r) => r.id === val);
      if (entry) {
        if (panel.open) panel.close();
        await copyText(entry.editedText || entry.rawText);
      }
      break;
    }
    case "copy-raw": {
      const entry = dayEntries.find((r) => r.id === val);
      if (entry) {
        panel.close();
        await copyText(entry.rawText, "已复制初稿");
      }
      break;
    }
    case "copy-digest": {
      const sep = val.indexOf(":");
      const dg = findDigest(val.slice(0, sep) as DigestPeriod, val.slice(sep + 1));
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
      refresh(true, false);
      say("已删除整理手记");
      break;
    }
    case "copy-digest-cli": {
      await copyText(digestCliSample(), "已复制 CLI 整理命令");
      break;
    }
    case "copy-cli": {
      await copyText(
        `keymemo digest pending --json\nkeymemo export --date ${selectedDayKey} --format jsonl`,
        "已复制 AI 读取命令"
      );
      break;
    }
    case "export-md-copy": {
      const md = await api.exportDay(selectedDayKey, "markdown", false);
      panel.close();
      await copyText(md, "已复制 Markdown");
      break;
    }
    case "export-md-download": {
      const md = await api.exportDay(selectedDayKey, "markdown", false);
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
    case "confirm-del-entry": {
      await api.deleteEntry(selectedDayKey, val);
      panel.close();
      dayPreviewCache.delete(selectedDayKey);
      await syncUnlockedState(selectedDayKey);
      refresh(true, true);
      say("已删除该段原记");
      break;
    }
    case "confirm-del-day": {
      await api.deleteDay(selectedDayKey);
      panel.close();
      dayPreviewCache.delete(selectedDayKey);
      await syncUnlockedState();
      refresh();
      say("已删除这一天的原记");
      break;
    }
    case "toggle-pause": {
      if (!overview) break;
      overview = await api.setPaused(!overview.isPaused);
      renderBar();
      if (panel.open) {
        if (panel.className === "prefs") openPreferencesModal();
        else openStatusSheet();
      }
      say(overview.isPaused ? "已暂停后台记录" : "已恢复后台记录");
      break;
    }
    case "cfg-autostart": {
      if (!overview) break;
      await patchConfig({ autostartEnabled: !overview.config.autostartEnabled });
      break;
    }
    case "cfg-paste": {
      if (!overview) break;
      await patchConfig({ includePasteContent: !overview.config.includePasteContent });
      break;
    }
    case "cfg-lock": {
      await patchConfig({ autoLockMinutes: Number(val) });
      break;
    }
    case "add-rule": {
      if (!overview) break;
      const input = $("#new-rule-input") as HTMLInputElement | null;
      const v = input?.value.trim() || "";
      if (!v) break;
      const id = `custom-${Date.now()}`;
      const isBundle = v.includes(".");
      await patchConfig({
        excludedApps: [
          ...overview.config.excludedApps,
          { id, name: v, bundleId: isBundle ? v : null },
        ],
      });
      break;
    }
    case "rm-rule": {
      if (!overview) break;
      const id = decodeURIComponent(val);
      await patchConfig({
        excludedApps: overview.config.excludedApps.filter((r) => r.id !== id),
      });
      break;
    }
    case "add-title-kw": {
      if (!overview) break;
      const input = $("#new-title-kw-input") as HTMLInputElement | null;
      const v = input?.value.trim() || "";
      if (!v) break;
      const cur = overview.config.excludedTitleKeywords ?? [];
      if (!cur.includes(v)) {
        await patchConfig({ excludedTitleKeywords: [...cur, v] });
      }
      break;
    }
    case "rm-title-kw": {
      if (!overview) break;
      const kw = decodeURIComponent(val);
      const cur = overview.config.excludedTitleKeywords ?? [];
      await patchConfig({ excludedTitleKeywords: cur.filter((x) => x !== kw) });
      break;
    }
    case "open-perm":
      await api.openPermissionSettings(val === "input" ? "input" : "accessibility");
      break;
    case "reveal-vault":
      await api.revealVault();
      break;
    case "reveal-app":
      await api.revealApp();
      break;
    case "retry-capture": {
      overview = await api.retryCapture();
      if (panel.open) panel.close();
      refresh(true, true);
      say(overview.captureStatus.state === "running" ? "已恢复静默记录" : "仍需系统授权，授权后请点重启生效");
      break;
    }
    case "restart-app": {
      say("正在重启 KeyMemo…");
      await api.restartApp();
      break;
    }
  }
});

panel.addEventListener("click", (e) => {
  if (e.target !== panel) return;
  const r = panel.getBoundingClientRect();
  if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) {
    panel.close();
  }
});

document.addEventListener("compositionstart", (e) => {
  if ((e.target as HTMLElement | null)?.id === "sidebar-q") {
    sidebarComposing = true;
  }
});

document.addEventListener("compositionend", (e) => {
  const el = e.target as HTMLInputElement | null;
  if (el?.id === "sidebar-q") {
    sidebarComposing = false;
    sidebarQuery = el.value;
    $("#sidebar-q-clear")?.classList.toggle("show", sidebarQuery.length > 0);
    const listEl = $("#sidebar-list");
    if (listEl) listEl.innerHTML = renderSidebarRowsHtml(buildSidebarItems(activePeriod));
  }
});

document.addEventListener("input", (e) => {
  const el = e.target as HTMLInputElement | null;
  if (el?.id === "sidebar-q" && !sidebarComposing) {
    sidebarQuery = el.value;
    $("#sidebar-q-clear")?.classList.toggle("show", sidebarQuery.length > 0);
    const listEl = $("#sidebar-list");
    if (listEl) listEl.innerHTML = renderSidebarRowsHtml(buildSidebarItems(activePeriod));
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
    if (k === "\\") {
      e.preventDefault();
      sidebarCollapsed = !sidebarCollapsed;
      localStorage.setItem("km.sidebar", sidebarCollapsed ? "0" : "1");
      refresh(true, true);
      return;
    }
  }
  if (panel.open || view !== "journal" || e.metaKey || e.altKey || e.ctrlKey) return;
  const tag = (e.target as HTMLElement | null)?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA") return;
  if (e.key === "ArrowLeft") {
    await stepItem("older");
  } else if (e.key === "ArrowRight") {
    await stepItem("newer");
  }
});

/* ==========================================================================
   Bootstrap & Live Event Listeners
   ========================================================================== */
async function bootstrap(): Promise<void> {
  applyThemeAndTypography();
  overview = await api.getOverview();
  if (overview.unlocked) {
    await syncUnlockedState();
  }
  refresh();

  if (
    overview.vaultState === "initialized" &&
    !overview.unlocked &&
    overview.biometricAvailable &&
    overview.biometricEnabled
  ) {
    window.setTimeout(() => {
      if (autoBioArmed && !unlockShowPassword) {
        void triggerBiometricUnlock();
      }
    }, 160);
  }

  await api.onWindowShown(async () => {
    unlockShowPassword = false;
    autoBioArmed = true;
    overview = await api.getOverview();
    if (
      overview.vaultState === "initialized" &&
      !overview.unlocked &&
      overview.biometricAvailable &&
      overview.biometricEnabled
    ) {
      refresh();
      window.setTimeout(() => {
        if (autoBioArmed && !unlockShowPassword) {
          void triggerBiometricUnlock();
        }
      }, 180);
    }
  });

  await api.onWindowBlurred(() => {
    if (overview && !overview.unlocked && !bioPromptInFlight) {
      autoBioArmed = true;
    }
  });

  await api.onWindowFocusedLocked(async () => {
    if (!autoBioArmed || unlockShowPassword || bioPromptInFlight || busy) return;
    overview = await api.getOverview();
    if (
      overview.vaultState === "initialized" &&
      !overview.unlocked &&
      overview.biometricAvailable &&
      overview.biometricEnabled
    ) {
      window.setTimeout(() => {
        if (autoBioArmed && !unlockShowPassword) {
          void triggerBiometricUnlock();
        }
      }, 120);
    }
  });

  await api.onEntryCaptured(async (dayKey) => {
    overview = await api.getOverview();
    if (isCover()) {
      const statusEl = $("#cover-status");
      if (statusEl) statusEl.outerHTML = coverStatusLine(overview);
      renderBar();
      return;
    }
    dayPreviewCache.delete(dayKey);
    days = await api.getDaySummaries();
    if (view === "journal" && activePeriod === "day" && selectedDayKey === dayKey) {
      dayEntries = await api.getDayEntries(dayKey);
      const slot = $("#raw-section");
      if (slot) slot.outerHTML = renderRawSectionHtml(Boolean(findDigest("day", dayKey)));
    } else if (view === "month") {
      renderMonth();
    }
    renderBar();
  });

  await api.onVaultLocked(async () => {
    overview = await api.getOverview();
    unlockShowPassword = false;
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
    if (view === "month") {
      renderMonth();
    } else {
      refresh(true, true);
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
      if (view === "journal") refresh(true, true);
    }
  };

  await api.onStatusChanged(handleStatusUpdate);
  await api.onOverviewChanged(handleStatusUpdate);
}

bootstrap();
