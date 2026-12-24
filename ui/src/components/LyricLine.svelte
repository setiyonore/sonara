<script lang="ts">
  import type { Track } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { followLyrics } from "../lib/lyrics.svelte";

  let { track, onopen }: { track: Track; onopen: () => void } = $props();
  const song = followLyrics(() => track);
</script>

{#if song.lyrics?.lines.length}
  <button aria-label={t("lyrics")} onclick={onopen}>{song.lyrics.lines[song.active]?.text || "♪"}</button>
{/if}

<style>
  button {
    width: 100%;
    min-height: 2.5em;
    text-align: left;
    font-size: 20px;
    line-height: 1.25;
    font-weight: 700;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
