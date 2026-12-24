<script lang="ts">
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import Play from "@lucide/svelte/icons/play";
  import Shuffle from "@lucide/svelte/icons/shuffle";
  import type { Snippet } from "svelte";
  import { api, type Track } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { back, run } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";

  let {
    title,
    subtitle = "",
    description = "",
    artwork = null,
    round = false,
    tracks,
    actions,
  }: {
    title: string;
    subtitle?: string;
    description?: string;
    artwork?: string | null;
    round?: boolean;
    tracks: Track[];
    actions?: Snippet;
  } = $props();

  let open = $state(false);

  async function shuffled() {
    await run(api.setShuffle(true));
    await run(api.play(tracks, Math.floor(Math.random() * tracks.length)));
  }
</script>

<div class="hero pane">
  <button class="icon lens back" aria-label={t("back")} onclick={back}><ChevronLeft size={22} /></button>
  <div class="body">
    {#if artwork}<div class={["art", { round }]}><Cover src={artwork} {round} eager /></div>{/if}
    <div class="text">
      <h1>{title}</h1>
      {#if subtitle}<p class="dim">{subtitle}</p>{/if}
      {#if description}
        <button class={["about dim", { open }]} aria-expanded={open} onclick={() => (open = !open)}>{description}</button>
      {/if}
      <div class="actions">
        {#if tracks.length}
          <button class="btn primary" onclick={() => run(api.play(tracks, 0))}><Play size={18} fill="currentColor" />{t("play")}</button>
          <button class="btn" onclick={shuffled}><Shuffle size={17} />{t("shuffle")}</button>
        {/if}
        {@render actions?.()}
      </div>
    </div>
  </div>
</div>

<style>
  .hero {
    padding: clamp(14px, 1.6vw, 20px);
    border-radius: 36px;
  }
  .back {
    display: none;
  }
  .body {
    display: flex;
    align-items: center;
    gap: clamp(18px, 2.4vw, 30px);
  }
  .art {
    width: clamp(150px, 17vw, 220px);
    flex: none;
    --cover-radius: 22px;
    border-radius: 22px;
    box-shadow: 0 16px 36px rgb(0 0 0 / 0.3);
  }
  .art.round {
    border-radius: 50%;
  }
  .text {
    min-width: 0;
    flex: 1;
    padding: 6px 8px;
  }
  .text h1 {
    font-size: clamp(28px, 3.5vw, 48px);
    line-height: 1.06;
  }
  .text p {
    margin-top: 8px;
  }
  .about {
    margin-top: 10px;
    text-align: left;
    max-width: 68ch;
    white-space: pre-line;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .about.open {
    display: block;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 20px;
  }
  @media (max-width: 820px) {
    .back {
      display: inline-grid;
      position: absolute;
      left: 14px;
      top: 14px;
      width: 46px;
      height: 46px;
    }
    .body {
      flex-direction: column;
      text-align: center;
      padding-top: 10px;
    }
    .art {
      width: min(52vw, 230px);
    }
    .body > .text:first-child {
      padding: 0 50px;
    }
    .about {
      text-align: center;
    }
    .actions {
      justify-content: center;
    }
  }
</style>
