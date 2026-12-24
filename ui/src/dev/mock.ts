/** Data contoh untuk mengerjakan antarmuka di peramban biasa. Semua lagu di
 * sini fiktif dan sampulnya digambar sendiri. Tidak ikut ke build produksi. */
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { Card, Entry, Item, Library, Lyrics, Page, PlayerState, Settings, Track } from "../lib/api";

const hues = [18, 200, 150, 280, 340, 48, 225, 95];

function art(seed: number): string {
  const h = hues[seed % hues.length];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="hsl(${h} 75% 62%)"/><stop offset="1" stop-color="hsl(${h + 50} 65% 28%)"/></linearGradient></defs><rect width="400" height="400" fill="url(#g)"/><circle cx="${120 + (seed % 4) * 50}" cy="${150 + (seed % 3) * 45}" r="${70 + (seed % 5) * 14}" fill="hsl(${h + 25} 90% 80% / .75)"/><path d="M0 ${290 - (seed % 3) * 20}Q100 230 200 ${280}T400 ${265}V400H0z" fill="hsl(${h + 60} 60% 16% / .8)"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const names: [string, string][] = [
  ["Lampu Jalan", "Rana Senja"], ["Peron Terakhir", "Kala Hujan"], ["Kopi Dingin", "Rana Senja"],
  ["Surat untuk Laut", "Tepi Kota"], ["Jendela Lantai Dua", "Nada Rima"], ["Pulang Lewat Utara", "Kala Hujan"],
  ["Angin Muson", "Tepi Kota"], ["Setelah Reda", "Nada Rima"], ["Peta yang Salah", "Rana Senja"], ["Menit ke Enam", "Orkes Pagi"],
];

const track = (i: number): Track => {
  const [title, artist] = names[i % names.length];
  return {
    source: "youtube", id: `contoh${i}`, title, artists: [{ name: artist, id: `UC${artist}` }],
    album: { name: "Kota Kecil", id: "MPREb_contoh" }, durationMs: (170 + ((i * 37) % 120)) * 1000, artwork: art(i), explicit: i % 7 === 3,
  };
};

const songs = Array.from({ length: 12 }, (_, i) => track(i));
const asItems = (list: Track[]): Item[] => list.map((x) => ({ type: "track", ...x }));
const card = (kind: Card["kind"], i: number, title: string, subtitle: string): Item => ({
  type: "card", kind, id: `${kind}${i}`, params: null, title, subtitle, artwork: art(i + 3),
});
const page = (extra: Partial<Page>): Page => ({ title: "", subtitle: "", description: "", artwork: null, shelves: [], continuation: null, ...extra });

const albums = ["Kota Kecil", "Rumah di Tikungan", "Setengah Terang", "Musim Kering", "Bising", "Halaman Belakang", "Kapal Kertas"].map((x, i) => card("album", i, x, `Album • ${names[i][1]}`));
const mixes = ["Fokus sore", "Akustik pelan", "Lari pagi", "Hujan di luar", "Pop lama", "Malam panjang"].map((x, i) => card("playlist", i + 2, x, "Playlist • 50 lagu"));
const singers = ["Rana Senja", "Kala Hujan", "Tepi Kota", "Nada Rima", "Orkes Pagi"].map((x, i) => card("artist", i + 4, x, ""));

const settings: Settings = {
  theme: "dark", accent: "jingga", glass: true, reduceMotion: false, language: "id", region: "ID", crossfade: 4, normalize: true,
  autoplay: true, eqEnabled: true, eqGains: [4, 3, 1, 0, -1, 0, 1, 2, 3, 3], volume: 0.8, musicDirs: ["/home/contoh/Musik"], checkUpdates: true,
};
const library: Library = {
  liked: songs.slice(0, 7), playlists: [{ id: 1, name: "Pagi", count: 5, artwork: art(1) }, { id: 2, name: "Perjalanan jauh", count: 8, artwork: art(5) }],
  saved: albums.slice(0, 3) as unknown as Card[], local: songs.slice(3, 9), recent: songs.slice(0, 8), mostPlayed: songs.slice(4, 9),
};
const lyrics: Lyrics = {
  lines: ["Lampu jalan menyala satu per satu", "Aku menghitung langkah ke rumahmu", "", "Kota ini kecil untuk bersembunyi", "Tapi cukup luas untuk sendiri", "Tunggu aku di tikungan itu", "Sebelum hujan menghapus namamu"]
    .map((text, i) => ({ ms: i * 5000, text, words: [] })),
  plain: "", instrumental: false, provider: "contoh",
};

export function install() {
  let entries: Entry[] = songs.map((x, i) => ({ uid: i + 1, track: x }));
  let at = 0;
  let base = 12;
  let since = performance.now();
  const player: PlayerState = { current: entries[0], playing: false, busy: false, shuffle: false, repeat: "off", liked: true, sleep: null };
  const position = () => base + (player.playing ? (performance.now() - since) / 1000 : 0);
  const { listeners } = { listeners: new Map<string, number[]>() };
  const emit = (event: string, payload: unknown) =>
    listeners.get(event)?.forEach((id) => (window as any).__TAURI_INTERNALS__.runCallback(id, { event, id, payload }));
  const push = () => { emit("player", { ...player }); emit("queue", { entries, position: at }); };
  const jump = (i: number) => { at = (i + entries.length) % entries.length; player.current = entries[at]; player.playing = true; base = 0; since = performance.now(); push(); };

  mockWindows("main");
  mockIPC((cmd, raw) => {
    const a = (raw ?? {}) as any;
    switch (cmd) {
      case "plugin:event|listen": listeners.set(a.event, [...(listeners.get(a.event) ?? []), a.handler]); return a.handler;
      case "app_info": return { version: "0.1.0", online: true, mobile: innerWidth < 700 };
      case "get_settings": return settings;
      case "library": return structuredClone(library);
      case "player_state": return player;
      case "player_queue": return { entries, position: at };
      case "player_progress": return { position: position(), duration: entries[at].track.durationMs / 1000 };
      case "home": return page({ shelves: [{ title: "Mix untukmu", items: mixes }, { title: "Lagu pilihan", items: asItems(songs) }, { title: "Rilis baru", items: albums }] });
      case "explore": return page({ shelves: [{ title: "Suasana", items: ["Fokus", "Santai", "Olahraga", "Perjalanan", "Tidur", "Pesta"].map((x, i) => card("category", i, x, "")) }, { title: "Penyanyi", items: singers }, { title: "Album baru", items: albums }] });
      case "search": return page({ shelves: [{ title: "", items: asItems(songs.slice(0, 1)) }, { title: "Lagu", items: asItems(songs.slice(1, 6)) }, { title: "Album", items: albums }] });
      case "suggestions": return ["lampu jalan", "lampu kota", "lampu merah"].filter((x) => x.includes(a.input));
      case "browse": return page({ title: "Kota Kecil", subtitle: "Rana Senja • Album • 2026 • 10 lagu", description: "Album contoh untuk mencoba tampilan. Semua nama di sini karangan.", artwork: art(0), shelves: [{ title: "", items: asItems(songs.slice(0, 10)) }] });
      case "track_lyrics": return lyrics;
      case "playlist_tracks": return songs.slice(2, 8);
      case "toggle": base = position(); since = performance.now(); player.playing = !player.playing; push(); return;
      case "play": entries = a.tracks.map((x: Track, i: number) => ({ uid: Date.now() + i, track: x })); jump(a.start); return;
      case "enqueue": {
        const incoming = (a.tracks as Track[]).map((x, i) => ({ uid: Date.now() + Math.floor(Math.random() * 1000) + i, track: x }));
        if (!entries.length) {
          entries = incoming;
          jump(0);
          return;
        }
        if (a.next) {
          entries = [...entries.slice(0, at + 1), ...incoming, ...entries.slice(at + 1)];
        } else {
          entries = [...entries, ...incoming];
        }
        push();
        return;
      }
      case "set_liked": {
        const target = a.track as Track;
        const key = `${target.source}:${target.id}`;
        library.liked = a.liked
          ? [target, ...library.liked.filter((x) => `${x.source}:${x.id}` !== key)]
          : library.liked.filter((x) => `${x.source}:${x.id}` !== key);
        if (player.current && `${player.current.track.source}:${player.current.track.id}` === key) {
          player.liked = !!a.liked;
        }
        push();
        return;
      }
      case "play_radio": {
        const seed = a.track as Track;
        const recs = songs.filter((x) => x.id !== seed.id).slice(0, 8);
        const cur = entries[at]?.track;
        if (cur && cur.id === seed.id) {
          entries = [entries[at], ...recs.map((x, i) => ({ uid: Date.now() + i + 1, track: x }))];
          at = 0;
          push();
        } else {
          entries = [seed, ...recs].map((x, i) => ({ uid: Date.now() + i, track: x }));
          jump(0);
        }
        return recs.length;
      }
      case "skip": jump(at + 1); return;
      case "previous": jump(at - 1); return;
      case "queue_jump": jump(entries.findIndex((e) => e.uid === a.uid)); return;
      case "queue_remove": entries = entries.filter((e) => e.uid !== a.uid); push(); return;
      case "queue_move": { const from = entries.findIndex((e) => e.uid === a.uid); entries.splice(a.to, 0, ...entries.splice(from, 1)); push(); return; }
      case "queue_clear": entries = entries.slice(0, at + 1); push(); return;
      case "seek": base = a.to; since = performance.now(); return;
      case "set_shuffle": player.shuffle = a.on; push(); return;
      case "set_repeat": player.repeat = a.mode; push(); return;
      case "set_sleep": player.sleep = a.minutes; push(); return;
      case "check_update":
        return {
          current: "0.1.0",
          version: "0.2.0",
          notes: "• Tampilan Apple Liquid Glass baru\n• PlayerBar 3-zona ala Spotify\n• Pembaruan otomatis langsung di aplikasi",
          publishedAt: "2026-12-24T00:00:00Z",
          releaseUrl: "https://github.com/setiyonore/sonara/releases/tag/v0.2.0",
          assetName: "Sonara_0.2.0_amd64.AppImage",
          assetUrl: "https://github.com/setiyonore/sonara/releases/download/v0.2.0/Sonara_0.2.0_amd64.AppImage",
          assetSize: 21_400_000,
          mode: "self",
        };
      case "install_update":
        return new Promise((resolve) => {
          const total = 21_400_000;
          let step = 0;
          const timer = setInterval(() => {
            step += 1;
            const downloaded = Math.min(total, Math.round((total * step) / 6));
            emit("update-progress", { downloaded, total, stage: step < 6 ? "downloading" : "installing" });
            if (step >= 6) {
              clearInterval(timer);
              emit("update-progress", { downloaded: total, total, stage: "ready" });
              resolve({ action: "restart", path: "/home/contoh/Sonara.AppImage" });
            }
          }, 220);
        });
      case "restart_app":
      case "open_url":
        return null;
      default: return null;
    }
  });
}
