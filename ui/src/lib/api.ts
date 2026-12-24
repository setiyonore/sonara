import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export interface Link {
  name: string;
  id: string | null;
}

export interface Track {
  source: "youtube" | "local";
  id: string;
  title: string;
  artists: Link[];
  album: Link | null;
  durationMs: number;
  artwork: string | null;
  explicit: boolean;
}

export interface Card {
  kind: "album" | "playlist" | "artist" | "category";
  id: string;
  params: string | null;
  title: string;
  subtitle: string;
  artwork: string | null;
}

export type Item = ({ type: "track" } & Track) | ({ type: "card" } & Card);

export interface Shelf {
  title: string;
  items: Item[];
}

export interface Page {
  title: string;
  subtitle: string;
  description: string;
  artwork: string | null;
  shelves: Shelf[];
  continuation: string | null;
}

export interface Entry {
  uid: number;
  track: Track;
}

export type Repeat = "off" | "all" | "one";

export interface PlayerState {
  current: Entry | null;
  playing: boolean;
  busy: boolean;
  shuffle: boolean;
  repeat: Repeat;
  liked: boolean;
  sleep: number | null;
}

export interface QueueState {
  entries: Entry[];
  position: number;
}

export interface Progress {
  position: number;
  duration: number;
}

export interface PlaylistInfo {
  id: number;
  name: string;
  count: number;
  artwork: string | null;
}

export interface Library {
  liked: Track[];
  playlists: PlaylistInfo[];
  saved: Card[];
  local: Track[];
  recent: Track[];
  mostPlayed: Track[];
}

export interface LyricLine {
  ms: number;
  text: string;
  words: { ms: number; text: string }[];
}

export interface Lyrics {
  lines: LyricLine[];
  plain: string;
  instrumental: boolean;
  provider: string;
}

export interface Settings {
  theme: "system" | "dark" | "light";
  accent: string;
  glass: boolean;
  reduceMotion: boolean;
  language: "id" | "en";
  region: string;
  crossfade: number;
  normalize: boolean;
  autoplay: boolean;
  eqEnabled: boolean;
  eqGains: number[];
  volume: number;
  musicDirs: string[];
  checkUpdates: boolean;
}

export interface UpdateInfo {
  current: string;
  version: string;
  notes: string;
  publishedAt: string | null;
  releaseUrl: string;
  assetName: string | null;
  assetUrl: string | null;
  assetSize: number | null;
  mode: "self" | "installer" | "browser";
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
  stage: "downloading" | "installing" | "ready";
}

export interface InstallOutcome {
  action: "restart" | "installer" | "permission" | "downloaded" | "browser";
  path: string | null;
}

export interface AppInfo {
  version: string;
  online: boolean;
  mobile: boolean;
}

export interface Failure {
  kind: string;
  message: string;
}

export type Filter = "all" | "songs" | "albums" | "artists" | "playlists";

export const api = {
  info: () => invoke<AppInfo>("app_info"),
  home: () => invoke<Page>("home"),
  explore: () => invoke<Page>("explore"),
  browse: (id: string, params: string | null) => invoke<Page>("browse", { id, params }),
  more: (continuation: string) => invoke<Page>("more", { continuation }),
  search: (query: string, filter: Filter) => invoke<Page>("search", { query, filter }),
  suggestions: (input: string) => invoke<string[]>("suggestions", { input }),
  lyrics: (track: Track) => invoke<Lyrics | null>("track_lyrics", { track }),

  state: () => invoke<PlayerState>("player_state"),
  progress: () => invoke<Progress>("player_progress"),
  queue: () => invoke<QueueState>("player_queue"),
  play: (tracks: Track[], start = 0) => invoke("play", { tracks, start }),
  playRadio: (track: Track) => invoke<number>("play_radio", { track }),
  enqueue: (tracks: Track[], next: boolean) => invoke("enqueue", { tracks, next }),
  toggle: () => invoke("toggle"),
  skip: () => invoke("skip"),
  previous: () => invoke("previous"),
  seek: (to: number) => invoke("seek", { to }),
  setVolume: (volume: number) => invoke("set_volume", { volume }),
  setShuffle: (on: boolean) => invoke("set_shuffle", { on }),
  setRepeat: (mode: Repeat) => invoke("set_repeat", { mode }),
  setSleep: (minutes: number | null) => invoke("set_sleep", { minutes }),
  queueJump: (uid: number) => invoke("queue_jump", { uid }),
  queueRemove: (uid: number) => invoke("queue_remove", { uid }),
  queueMove: (uid: number, to: number) => invoke("queue_move", { uid, to }),
  queueClear: () => invoke("queue_clear"),

  library: () => invoke<Library>("library"),
  setLiked: (track: Track, liked: boolean) => invoke("set_liked", { track, liked }),
  setSaved: (card: Card, saved: boolean) => invoke("set_saved", { card, saved }),
  playlistCreate: (name: string) => invoke<number>("playlist_create", { name }),
  playlistRename: (id: number, name: string) => invoke("playlist_rename", { id, name }),
  playlistDelete: (id: number) => invoke("playlist_delete", { id }),
  playlistTracks: (id: number) => invoke<Track[]>("playlist_tracks", { id }),
  playlistAdd: (id: number, track: Track) => invoke<boolean>("playlist_add", { id, track }),
  playlistRemove: (id: number, track: Track) => invoke("playlist_remove", { id, track }),
  clearHistory: () => invoke("clear_history"),
  scanLocal: () => invoke<number>("scan_local"),
  pickFolder: () => invoke<string | null>("pick_folder"),

  settings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke("save_settings", { settings }),

  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  installUpdate: (info: UpdateInfo) => invoke<InstallOutcome>("install_update", { info }),
  restartApp: () => invoke("restart_app"),
  openUrl: (url: string) => invoke("open_url", { url }),
};

/** Sampul lokal dilayani lewat skema `art`, sisanya alamat web biasa. */
export function artUrl(artwork: string | null): string | null {
  return artwork?.startsWith("art:") ? convertFileSrc(artwork.slice(4), "art") : artwork;
}

export const trackKey = (t: Track) => `${t.source}:${t.id}`;
export const artistLine = (t: Track) => t.artists.map((a) => a.name).join(", ");

export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds || 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor(s / 60) % 60;
  const tail = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${tail}` : `${m}:${tail}`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
