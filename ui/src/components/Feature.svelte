<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import Shuffle from "@lucide/svelte/icons/shuffle";
  import { api, type Card, type Track } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { go, run } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";

  let { card }: { card: Card } = $props();
  let busy = $state(false);

  async function play(shuffle: boolean) {
    busy = true;
    const page = await run(api.browse(card.id, card.params));
    const tracks = (page?.shelves.flatMap((s) => s.items).filter((i) => i.type === "track") ?? []) as Track[];
    if (tracks.length) {
      if (shuffle) await run(api.setShuffle(true));
      await run(api.play(tracks, shuffle ? Math.floor(Math.random() * tracks.length) : 0));
    }
    busy = false;
  }
</script>

<section class="pane feature">
  <button class="art" aria-label={card.title} onclick={() => go({ name: "browse", card })}><Cover src={card.artwork} eager /></button>
  <div class="text">
    <h2>{card.title}</h2>
    {#if card.subtitle}<p class="dim">{card.subtitle}</p>{/if}
    <div class="actions">
      <button class="btn primary" disabled={busy} onclick={() => play(false)}><Play size={18} fill="currentColor" />{t("play")}</button>
      <button class="btn second" disabled={busy} onclick={() => play(true)}><Shuffle size={17} />{t("shuffle")}</button>
    </div>
  </div>
</section>

<style>
  .feature {
    display: flex;
    align-items: center;
    gap: clamp(16px, 2.4vw, 30px);
    padding: clamp(14px, 1.6vw, 20px);
    border-radius: 36px;
  }
  .art {
    width: clamp(116px, 17vw, 220px);
    flex: none;
    border-radius: 22px;
    --cover-radius: 22px;
    box-shadow: 0 16px 36px rgb(0 0 0 / 0.3);
  }
  .text {
    min-width: 0;
  }
  h2 {
    font-size: clamp(23px, 3.7vw, 50px);
    font-weight: 800;
    line-height: 1.06;
    letter-spacing: -0.02em;
    text-wrap: balance;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    padding-bottom: 0.08em;
  }
  p {
    margin-top: 6px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .actions {
    display: flex;
    gap: 10px;
    margin-top: clamp(12px, 1.6vw, 22px);
  }
  @media (max-width: 820px) {
    .feature {
      margin-top: 18px;
      border-radius: 32px;
    }
    .second {
      display: none;
    }
  }
</style>
