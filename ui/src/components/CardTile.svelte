<script lang="ts">
  import type { Card } from "../lib/api";
  import { go } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";

  let { card }: { card: Card } = $props();
  const open = () => go({ name: "browse", card });
</script>

{#if card.kind === "category"}
  <button class="category pane ellipsis" onclick={open}>{card.title}</button>
{:else}
  <button class={["tile", { artist: card.kind === "artist" }]} onclick={open}>
    <Cover src={card.artwork} round={card.kind === "artist"} />
    <span class="title">{card.title}</span>
    {#if card.subtitle}<span class="dim sub">{card.subtitle}</span>{/if}
  </button>
{/if}

<style>
  .tile {
    width: 100%;
    text-align: left;
    display: grid;
    align-content: start;
    --cover-radius: var(--radius);
    transition: transform 0.32s var(--spring), filter 0.2s var(--ease);
  }
  .tile:hover {
    transform: translateY(-4px);
  }
  .tile:active {
    transform: scale(0.96);
  }
  .artist {
    text-align: center;
  }
  .title,
  .sub {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .title {
    margin: 10px 4px 0;
    font-weight: 650;
    line-height: 1.3;
  }
  .sub {
    font-size: 13.5px;
    line-height: 1.35;
    margin: 2px 4px 0;
  }
  .category {
    width: 100%;
    text-align: left;
    padding: 17px 18px;
    border-radius: 22px;
    font-weight: 650;
  }
  .category:hover {
    filter: brightness(1.12);
  }
</style>
