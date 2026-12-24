<script lang="ts">
  import Music from "@lucide/svelte/icons/music";
  import { artUrl } from "../lib/api";

  let { src, round = false, eager = false }: { src: string | null; round?: boolean; eager?: boolean } = $props();
  let failed = $state<string | null>(null);
  const url = $derived(artUrl(src));
</script>

<div class={["cover", { round }]}>
  {#if url && failed !== url}
    <img src={url} alt="" loading={eager ? "eager" : "lazy"} decoding="async" onerror={() => (failed = url)} />
  {:else}
    <Music size="36%" strokeWidth={1.6} />
  {/if}
</div>

<style>
  .cover {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: var(--cover-radius, 10px);
    overflow: hidden;
    display: grid;
    place-items: center;
    flex: none;
    color: var(--dim);
    background: var(--raised);
    box-shadow:
      0 10px 26px rgb(0 2 12 / 0.22),
      inset 0 0 0 1px rgb(255 255 255 / 0.16);
  }
  .cover::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow:
      inset 0 1px 0.5px rgb(255 255 255 / 0.34),
      inset 0 -1px 1px rgb(0 0 0 / 0.18);
    pointer-events: none;
  }
  .round {
    border-radius: 50%;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
</style>
