<script lang="ts">
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import Repeat from "@lucide/svelte/icons/repeat";
  import Repeat1 from "@lucide/svelte/icons/repeat-1";
  import Shuffle from "@lucide/svelte/icons/shuffle";
  import SkipBack from "@lucide/svelte/icons/skip-back";
  import SkipForward from "@lucide/svelte/icons/skip-forward";
  import { api, type Repeat as Mode } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, run } from "../lib/store.svelte";

  let { size = "small" }: { size?: "small" | "bar" | "large" } = $props();
  const p = $derived(app.player);
  const order: Record<Mode, Mode> = { off: "all", all: "one", one: "off" };
  const names = { off: "repeatOff", all: "repeatAll", one: "repeatOne" } as const;
  const big = $derived(size === "large");
  const bar = $derived(size === "bar");
  const full = $derived(big || bar);
</script>

<div class="transport {size}">
  {#if full}
    <button
      class={["icon mode", { lens: big && p.shuffle, on: bar && p.shuffle, dot: bar && p.shuffle }]}
      aria-pressed={p.shuffle}
      aria-label={t("shuffle")}
      title={t("shuffle")}
      onclick={() => run(api.setShuffle(!p.shuffle))}
    ><Shuffle size={big ? 21 : 17} /></button>
  {/if}
  <button class="icon" aria-label={t("previous")} title={t("previous")} onclick={() => run(api.previous())}>
    <SkipBack size={big ? 30 : 19} fill="currentColor" /></button>
  <button
    class={["icon play", bar || big ? "solid-play" : "lens"]}
    aria-label={p.playing ? t("pause") : t("play")}
    title={p.playing ? t("pause") : t("play")}
    onclick={() => run(api.toggle())}
  >
    {#if p.busy && p.playing}<LoaderCircle size={big ? 32 : 19} class="spin" />
    {:else if p.playing}<Pause size={big ? 32 : 19} fill="currentColor" strokeWidth={1} />
    {:else}<Play size={big ? 32 : 19} fill="currentColor" class="nudge" />{/if}
  </button>
  <button class="icon" aria-label={t("next")} title={t("next")} onclick={() => run(api.skip())}>
    <SkipForward size={big ? 30 : 19} fill="currentColor" /></button>
  {#if full}
    <button
      class={["icon mode", { lens: big && p.repeat !== "off", on: bar && p.repeat !== "off", dot: bar && p.repeat !== "off" }]}
      aria-label={t(names[p.repeat])}
      title={t(names[p.repeat])}
      onclick={() => run(api.setRepeat(order[p.repeat]))}
    >
      {#if p.repeat === "one"}<Repeat1 size={big ? 21 : 17} />{:else}<Repeat size={big ? 21 : 17} />{/if}
    </button>
  {/if}
</div>

<style>
  .transport {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
  }
  .icon {
    width: 44px;
    height: 44px;
    position: relative;
  }
  .play {
    width: 54px;
    height: 54px;
  }
  .play:hover {
    background: var(--lens);
    filter: brightness(1.1);
    transform: scale(1.05);
  }
  .play:active {
    transform: scale(0.92);
  }
  .play :global(.nudge) {
    transform: translateX(1px);
  }
  /* Tata letak ringkas di PlayerBar desktop (ala Spotify/Apple Music). */
  .bar {
    gap: 8px;
  }
  .bar .icon {
    width: 34px;
    height: 34px;
  }
  .bar .mode:not(.on) {
    color: var(--dim);
  }
  .bar .mode:not(.on):hover {
    color: var(--text);
  }
  .bar .dot::after {
    content: "";
    position: absolute;
    bottom: 2px;
    left: 50%;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--accent-text);
    transform: translateX(-50%);
  }
  .bar .solid-play,
  .large .solid-play {
    background: var(--primary-bg);
    color: var(--on-invert);
    box-shadow: var(--primary-edge);
  }
  .bar .solid-play {
    width: 40px;
    height: 40px;
  }
  .bar .solid-play:hover,
  .large .solid-play:hover {
    background: var(--primary-bg);
    filter: brightness(1.06);
    transform: scale(1.06);
  }
  .bar .solid-play:active,
  .large .solid-play:active {
    transform: scale(0.93);
  }
  .large {
    justify-content: space-between;
  }
  .large .play {
    width: 68px;
    height: 68px;
  }
</style>
