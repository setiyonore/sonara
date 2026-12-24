<script lang="ts">
  import type { Track } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { followLyrics } from "../lib/lyrics.svelte";
  import { app, seek } from "../lib/store.svelte";

  let { track }: { track: Track } = $props();

  let box = $state<HTMLElement>();
  /** Setelah pengguna menggulir sendiri, jangan ditarik balik dulu. */
  let holdUntil = 0;

  const song = followLyrics(() => track);
  const lyrics = $derived(song.lyrics);
  const status = $derived(song.status);
  const active = $derived(song.active);

  $effect(() => {
    const line = box?.children[Math.max(active, 0)] as HTMLElement | undefined;
    if (!line || !box || performance.now() < holdUntil) return;
    const top = line.offsetTop - box.clientHeight * 0.32;
    box.scrollTo({ top, behavior: app.settings?.reduceMotion ? "auto" : "smooth" });
  });

  const hold = () => (holdUntil = performance.now() + 3500);
</script>

{#if status === "ready" && lyrics?.lines.length}
  <div class="lines" role="group" aria-label={t("lyrics")} bind:this={box} onwheel={hold} ontouchmove={hold}>
    {#each lyrics.lines as line, i (i)}
      <button class={["line", { active: i === active, past: i < active }]}
        onclick={() => { holdUntil = 0; seek(line.ms / 1000); }}>
        {#if i === active && line.words.length}
          {#each line.words as word}<span class={["word", { sung: word.ms <= song.now }]}>{word.text}</span>{/each}
        {:else}{line.text || "♪"}{/if}
      </button>
    {/each}
    <p class="credit">{t("lyricsFrom", { p: lyrics.provider })}</p>
  </div>
{:else if status === "ready" && lyrics?.plain}
  <div class="plain">
    <p class="credit">{t("unsynced")}</p>
    <p class="body">{lyrics.plain}</p>
    <p class="credit">{t("lyricsFrom", { p: lyrics.provider })}</p>
  </div>
{:else}
  <div class="note" aria-busy={status === "loading"}>
    {#if status === "ready"}{t("instrumental")}{:else if status === "none"}{t("noLyrics")}{:else if status === "error"}{song.message}{/if}
  </div>
{/if}

<style>
  .lines,
  .plain {
    height: 100%;
    overflow-y: auto;
    position: relative;
    scrollbar-width: none;
    padding: 8px 4px 45vh;
    mask-image: linear-gradient(transparent, #000 9%, #000 80%, transparent);
    -webkit-mask-image: linear-gradient(transparent, #000 9%, #000 80%, transparent);
  }
  .lines::-webkit-scrollbar,
  .plain::-webkit-scrollbar {
    display: none;
  }
  .line {
    display: block;
    width: 100%;
    text-align: left;
    padding: 11px 6px;
    font-size: clamp(24px, 2.8vw, 38px);
    font-weight: 750;
    line-height: 1.22;
    letter-spacing: -0.02em;
    text-wrap: balance;
    color: rgb(255 255 255 / 0.62);
    transform-origin: left center;
    transform: scale(0.97);
    transition: color 0.35s, transform 0.5s var(--ease);
  }
  .line:hover {
    color: rgb(255 255 255 / 0.85);
  }
  .past {
    color: rgb(255 255 255 / 0.5);
  }
  .active {
    color: #fff;
    transform: none;
  }
  .word {
    white-space: pre-wrap;
    color: rgb(255 255 255 / 0.6);
    transition: color 0.2s;
  }
  .sung {
    color: #fff;
  }
  .credit {
    color: rgb(255 255 255 / 0.72);
    font-size: 13.5px;
    padding: 18px 6px;
  }
  .body {
    white-space: pre-wrap;
    font-size: 18px;
    line-height: 1.7;
    font-weight: 550;
    padding: 0 6px;
  }
  .note {
    height: 100%;
    display: grid;
    place-items: center;
    text-align: center;
    color: rgb(255 255 255 / 0.65);
  }
</style>
