import { listen } from "@tauri-apps/api/event";
import {
  api,
  type AppInfo,
  type Card,
  type Failure,
  type Library,
  type PlayerState,
  type QueueState,
  type Settings,
  type Track,
  type UpdateInfo,
  type UpdateProgress,
  trackKey,
} from "./api";
import { describe, setLanguage, t } from "./i18n.svelte";
import { clearPageCache } from "./cache";

export type NavDir = "tab" | "forward" | "back";

export type View =
  | { name: "home" | "explore" | "library" | "search" | "settings" }
  | { name: "browse"; card: Card }
  | { name: "list"; list: "liked" | "local" | "recent" }
  | { name: "playlist"; id: number };

export const ACCENTS: Record<string, string> = {
  jingga: "#f0803c",
  merah: "#ef5350",
  mawar: "#ec5f8f",
  ungu: "#a57bf0",
  biru: "#4b9bf5",
  toska: "#2fb8a6",
  hijau: "#58b368",
  kuning: "#e0a526",
};

export const app = $state({
  ready: false,
  light: false,
  info: { version: "", online: true, mobile: false } as AppInfo,
  settings: null as Settings | null,
  player: {
    current: null,
    playing: false,
    busy: false,
    shuffle: false,
    repeat: "off",
    liked: false,
    sleep: null,
  } as PlayerState,
  queue: { entries: [], position: 0 } as QueueState,
  library: {
    liked: [],
    playlists: [],
    saved: [],
    local: [],
    recent: [],
    mostPlayed: [],
  } as Library,
  progress: { position: 0, duration: 0, at: 0 },
  view: { name: "home" } as View,
  navDir: "tab" as NavDir,
  expanded: false,
  panel: "none" as "none" | "lyrics" | "queue",
  menu: null as { track: Track; x: number; y: number; playlist?: number } | null,
  toast: null as { text: string; id: number } | null,
  radioBusy: false,
  update: {
    status: "idle" as "idle" | "checking" | "available" | "upToDate" | "downloading" | "installing" | "restart" | "installer" | "downloaded" | "error",
    info: null as UpdateInfo | null,
    downloaded: 0,
    total: null as number | null,
    path: null as string | null,
    error: null as string | null,
    dismissed: false,
  },
});

// Navigasi memakai riwayat peramban supaya tombol kembali Android ikut bekerja.

interface HistoryState {
  view: View;
  expanded: boolean;
  idx: number;
}

const TOP_LEVEL = new Set(["home", "explore", "library", "search", "settings"]);
let historyIdx = 0;

function record(replace = false) {
  if (!replace) historyIdx += 1;
  const state: HistoryState = { view: $state.snapshot(app.view) as View, expanded: app.expanded, idx: historyIdx };
  history[replace ? "replaceState" : "pushState"](state, "");
}

export function go(view: View) {
  const prevTop = TOP_LEVEL.has(app.view.name);
  const nextTop = TOP_LEVEL.has(view.name);
  app.navDir = prevTop && nextTop ? "tab" : "forward";
  app.menu = null;
  app.view = view;
  app.expanded = false;
  record();
}

export function expand() {
  if (app.expanded || !app.player.current) return;
  app.expanded = true;
  record();
}

export const back = () => history.back();
export const forward = () => history.forward();

export const openArtist = (id: string, title: string) =>
  go({ name: "browse", card: { kind: "artist", id, params: null, title, subtitle: "", artwork: null } });

export const openAlbum = (id: string, title: string) =>
  go({ name: "browse", card: { kind: "album", id, params: null, title, subtitle: "", artwork: null } });

let toastId = 0;

export function toast(text: string) {
  const id = ++toastId;
  app.toast = { text, id };
  setTimeout(() => {
    if (app.toast?.id === id) app.toast = null;
  }, 3200);
}

/** Menjalankan perintah dan menampilkan pesan kalau gagal. */
export async function run<T>(work: Promise<T>): Promise<T | undefined> {
  try {
    return await work;
  } catch (error) {
    console.error(error);
    toast(describe(error));
    return undefined;
  }
}

export async function refreshLibrary() {
  const fresh = await run(api.library());
  if (fresh) app.library = fresh;
}

export const isLiked = (track: Track) => {
  const key = trackKey(track);
  return app.library.liked.some((x) => trackKey(x) === key);
};

export async function toggleLike(track: Track) {
  const plain = $state.snapshot(track) as Track;
  const next = !isLiked(plain);
  if ((await run(api.setLiked(plain, next).then(() => true))) === undefined) return;
  if (app.player.current && trackKey(app.player.current.track) === trackKey(plain)) {
    app.player.liked = next;
  }
  await refreshLibrary();
  toast(t(next ? "likedAdded" : "likedRemoved"));
}

export async function addToPlaylist(id: number, track: Track) {
  const plain = $state.snapshot(track) as Track;
  const name = app.library.playlists.find((p) => p.id === id)?.name ?? "";
  const added = await run(api.playlistAdd(id, plain));
  if (added === undefined) return;
  toast(t(added ? "added" : "alreadyAdded", { p: name }));
  await refreshLibrary();
}

export async function enqueue(tracks: Track[], next: boolean) {
  const plain = $state.snapshot(tracks) as Track[];
  if ((await run(api.enqueue(plain, next).then(() => true))) !== undefined) {
    toast(t(next ? "queuedNext" : "queued"));
  }
}

export async function startRadio(track: Track) {
  if (app.radioBusy) return;
  app.radioBusy = true;
  try {
    const plain = $state.snapshot(track) as Track;
    const added = await run(api.playRadio(plain));
    if (added !== undefined) {
      toast(added > 0 ? t("radioStarted", { n: added }) : t("radioEmpty"));
    }
  } finally {
    app.radioBusy = false;
  }
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;

export function updateSettings(change: Partial<Settings>) {
  if (!app.settings) return;
  const localeChanged =
    (change.language !== undefined && change.language !== app.settings.language) ||
    (change.region !== undefined && change.region !== app.settings.region);
  Object.assign(app.settings, change);
  if (localeChanged) clearPageCache();
  applySettings();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    void run(api.saveSettings($state.snapshot(app.settings) as Settings));
  }, 150);
}

const prefersLight = matchMedia("(prefers-color-scheme: light)");

function applySettings() {
  const s = app.settings;
  if (!s) return;
  const root = document.documentElement;
  const light = s.theme === "light" || (s.theme === "system" && prefersLight.matches);
  app.light = light;
  root.dataset.theme = light ? "light" : "dark";
  root.dataset.glass = s.glass ? "on" : "off";
  root.dataset.motion = s.reduceMotion ? "off" : "on";
  root.style.setProperty("--accent", ACCENTS[s.accent] ?? ACCENTS.jingga);
  setLanguage(s.language);
}

export async function pollProgress() {
  if (!app.player.current) return;
  const p = await api.progress();
  app.progress = { ...p, at: performance.now() };
}

/** Posisi saat ini, dihaluskan di antara dua kabar dari mesin. */
export function livePosition(): number {
  const { position, duration, at } = app.progress;
  if (!app.player.playing || app.player.busy) return position;
  const now = position + (performance.now() - at) / 1000;
  return duration ? Math.min(now, duration) : now;
}

export function seek(to: number) {
  app.progress = { ...app.progress, position: to, at: performance.now() };
  void run(api.seek(to));
}

const DISMISSED_KEY = "sonara.dismissedUpdate";

function readDismissed(): string | null {
  try {
    return localStorage.getItem(DISMISSED_KEY);
  } catch {
    return null;
  }
}

export function dismissUpdate() {
  app.update.dismissed = true;
  if (app.update.info) {
    try {
      localStorage.setItem(DISMISSED_KEY, app.update.info.version);
    } catch {
      // Abaikan bila penyimpanan peramban tidak tersedia.
    }
  }
}

export async function checkUpdates(silent = false) {
  if (app.update.status === "checking" || app.update.status === "downloading" || app.update.status === "installing") {
    return;
  }
  app.update.status = "checking";
  app.update.error = null;
  try {
    const info = await api.checkUpdate();
    if (info) {
      app.update.info = info;
      app.update.status = "available";
      app.update.dismissed = silent && readDismissed() === info.version;
    } else {
      app.update.info = null;
      app.update.status = silent ? "idle" : "upToDate";
    }
  } catch (error) {
    if (silent) {
      app.update.status = "idle";
    } else {
      app.update.status = "error";
      app.update.error = describe(error);
    }
  }
}

export async function installUpdate() {
  const info = app.update.info;
  if (!info || app.update.status === "downloading" || app.update.status === "installing") return;
  if (info.mode === "browser" || !info.assetUrl) {
    await openExternal(info.assetUrl ?? info.releaseUrl);
    return;
  }
  app.update.dismissed = false;
  app.update.status = "downloading";
  app.update.downloaded = 0;
  app.update.total = info.assetSize;
  app.update.error = null;
  try {
    const outcome = await api.installUpdate($state.snapshot(info) as UpdateInfo);
    app.update.path = outcome.path;
    if (outcome.action === "restart") {
      app.update.status = "restart";
    } else if (outcome.action === "installer") {
      app.update.status = "installer";
      toast(t("updateInstallerOpened"));
    } else if (outcome.action === "permission") {
      app.update.status = "available";
      toast(t("updateInstallPermission"));
    } else if (outcome.action === "downloaded") {
      app.update.status = "downloaded";
      if (outcome.path) toast(t("updateDownloadedTo", { p: outcome.path }));
    } else {
      app.update.status = "available";
    }
  } catch (error) {
    app.update.status = "error";
    app.update.error = describe(error);
    toast(app.update.error);
  }
}

export async function restartApp() {
  await run(api.restartApp());
}

export async function openExternal(url: string) {
  await run(api.openUrl(url));
}

export async function start() {
  prefersLight.addEventListener("change", applySettings);
  addEventListener("popstate", (event) => {
    const state = event.state as HistoryState | null;
    if (!state) return;
    const targetIdx = typeof state.idx === "number" ? state.idx : historyIdx - 1;
    app.navDir = targetIdx < historyIdx ? "back" : "forward";
    historyIdx = targetIdx;
    app.menu = null;
    app.view = state.view;
    app.expanded = state.expanded && !!app.player.current;
  });

  let playing: number | undefined;
  await Promise.all([
    listen<PlayerState>("player", ({ payload }) => {
      app.player = payload;
      if (payload.current?.uid !== playing) {
        playing = payload.current?.uid;
        app.progress = { position: 0, duration: 0, at: performance.now() };
      }
      void pollProgress();
    }),
    listen<QueueState>("queue", ({ payload }) => {
      app.queue = payload;
    }),
    listen<[Failure, string]>("player-error", ({ payload: [error, title] }) => {
      toast(`${title}: ${describe(error)}`);
    }),
    listen<UpdateProgress>("update-progress", ({ payload }) => {
      app.update.downloaded = payload.downloaded;
      app.update.total = payload.total;
      if (payload.stage === "downloading" || payload.stage === "installing") {
        app.update.status = payload.stage;
      }
    }),
  ]);

  [app.info, app.settings, app.player, app.queue] = await Promise.all([
    api.info(),
    api.settings(),
    api.state(),
    api.queue(),
  ]);
  playing = app.player.current?.uid;
  applySettings();
  if (innerWidth > 820) app.panel = "lyrics";
  if (!app.info.online) app.view = { name: "library" };
  record(true);
  await Promise.all([refreshLibrary(), pollProgress()]);
  setInterval(() => {
    if (!document.hidden && app.player.playing) void pollProgress();
  }, 1000);
  app.ready = true;
  if (app.settings?.checkUpdates) {
    setTimeout(() => void checkUpdates(true), 2500);
  }
}
