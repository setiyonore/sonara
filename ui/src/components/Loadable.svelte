<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Page } from "../lib/api";
  import { api } from "../lib/api";
  import { describe, t } from "../lib/i18n.svelte";

  /** Memuat halaman, menampilkan kerangka, galat, dan lanjutannya.
   * `lead` selalu tampil di atas, juga saat halaman masih dimuat atau gagal. */
  let { load, children, lead }: {
    load: () => Promise<Page>;
    children: Snippet<[Page]>;
    lead?: Snippet<[Page | null, boolean]>;
  } = $props();

  let page = $state<Page | null>(null);
  let error = $state<string | null>(null);
  let loadingMore = $state(false);
  let ticket = 0;

  async function fetchPage(source: () => Promise<Page>) {
    const mine = ++ticket;
    page = null;
    error = null;
    try {
      const got = await source();
      if (mine === ticket) page = got;
    } catch (e) {
      if (mine === ticket) error = describe(e);
    }
  }

  $effect(() => void fetchPage(load));

  async function more() {
    if (!page?.continuation || loadingMore) return;
    loadingMore = true;
    const mine = ticket;
    try {
      const next = await api.more(page.continuation);
      if (mine !== ticket) return;
      page.shelves.push(...next.shelves);
      page.continuation = next.shelves.length ? next.continuation : null;
    } catch {
      // Tombol muat lagi tetap ada untuk dicoba ulang.
    } finally {
      loadingMore = false;
    }
  }

  function watch(node: HTMLElement) {
    const seen = new IntersectionObserver((e) => e[0].isIntersecting && void more(), { rootMargin: "500px" });
    seen.observe(node);
    return () => seen.disconnect();
  }
</script>

{@render lead?.(page, error !== null)}
{#if page}
  {@render children(page)}
  {#if page.continuation}
    <div class="more" {@attach watch}><button class="btn" onclick={more} disabled={loadingMore}>{t("loadMore")}</button></div>
  {/if}
{:else if error}
  <div class="empty" role="alert">
    <p>{error}</p>
    <button class="btn" onclick={() => fetchPage(load)}>{t("retry")}</button>
  </div>
{:else}
  <div class="skeleton" aria-busy="true">
    {#each { length: 2 } as _}
      <span class="line"></span>
      <div>{#each { length: 7 } as _}<span class="box"></span>{/each}</div>
    {/each}
  </div>
{/if}

<style>
  .more {
    display: grid;
    place-items: center;
    padding: 30px;
  }
  .empty {
    display: grid;
    gap: 16px;
    justify-items: start;
  }
  .skeleton {
    margin-top: 34px;
    overflow: hidden;
    animation: pulse 1.3s ease-in-out infinite alternate;
  }
  .skeleton div {
    display: flex;
    gap: 18px;
    margin: 14px 0 40px;
  }
  .line,
  .box {
    display: block;
    background: var(--hover);
    border-radius: var(--radius);
  }
  .line {
    width: 170px;
    height: 22px;
    border-radius: 7px;
  }
  .box {
    width: 165px;
    aspect-ratio: 1;
    flex: none;
  }
  @keyframes pulse {
    to {
      opacity: 0.45;
    }
  }
</style>
