import { api, type Lyrics, type Track, trackKey } from "./api";
import { describe } from "./i18n.svelte";
import { livePosition } from "./store.svelte";

/** Memuat lirik sebuah lagu dan mengikuti barisnya. Dipanggil saat komponen dibuat. */
export function followLyrics(track: () => Track) {
  let lyrics = $state.raw<Lyrics | null>(null);
  let status = $state<"loading" | "ready" | "none" | "error">("loading");
  let message = $state("");
  let now = $state(0);
  const key = $derived(trackKey(track()));

  $effect(() => {
    const wanted = key;
    status = "loading";
    lyrics = null;
    api.lyrics(track()).then(
      (found) => {
        if (wanted !== key) return;
        lyrics = found;
        status = found && (found.instrumental || found.lines.length || found.plain) ? "ready" : "none";
      },
      (e) => {
        if (wanted !== key) return;
        message = describe(e);
        status = "error";
      },
    );
  });

  $effect(() => {
    if (!lyrics?.lines.length) return;
    let frame = 0;
    const tick = () => {
      now = livePosition() * 1000 + 120;
      frame = requestAnimationFrame(tick);
    };
    tick();
    return () => cancelAnimationFrame(frame);
  });

  const active = $derived(lyrics ? lyrics.lines.findLastIndex((l) => l.ms <= now) : -1);

  return {
    get lyrics() { return lyrics; },
    get status() { return status; },
    get message() { return message; },
    get now() { return now; },
    get active() { return active; },
  };
}
