<script lang="ts">
  import Music from "@lucide/svelte/icons/music";
  import { artUrl } from "../lib/api";

  let { src, round = false, eager = false }: { src: string | null; round?: boolean; eager?: boolean } = $props();
  let failed = $state<string | null>(null);
  let loaded = $state<string | null>(null);
  const url = $derived(artUrl(src));

  function trackReady(img: HTMLImageElement) {
    if (img.complete && img.naturalWidth > 0) loaded = url;
  }
</script>

<div class={["cover", { round }]}>
  {#if url && failed !== url}
    {#key url}
      <img
        src={url}
        alt=""
        class={{ ready: loaded === url }}
        loading={eager ? "eager" : "lazy"}
        decoding="async"
        {@attach trackReady}
        onload={() => (loaded = url)}
        onerror={() => (failed = url)}
      />
    {/key}
  {:else}
    <Music size="36%" strokeWidth={1.6} />
  {/if}
</div>

<style>
  .cover {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: var(--cover-radius, 12px);
    overflow: hidden;
    display: grid;
    place-items: center;
    flex: none;
    color: var(--dim);
    background: var(--raised);
    box-shadow:
      0 6px 18px rgb(0 0 0 / 0.18),
      inset 0 0 0 1px var(--line);
  }
  .round {
    border-radius: 50%;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    opacity: 0;
    transition: opacity 0.24s var(--ease);
  }
  img.ready {
    opacity: 1;
  }
</style>
