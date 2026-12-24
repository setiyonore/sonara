<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Page } from "../lib/api";
  import { api } from "../lib/api";
  import { getCachedPage, setCachedPage } from "../lib/cache";
  import { describe, t } from "../lib/i18n.svelte";

  /** Memuat halaman, menampilkan kerangka, galat, dan lanjutannya.
   * `lead` selalu tampil di atas, juga saat halaman masih dimuat atau gagal.
   * Jika `cacheKey` diberikan, halaman yang masih segar tampil instan tanpa kedip kerangka. */
  let { load, children, lead, cacheKey }: {
    load: () => Promise<Page>;
    children: Snippet<[Page]>;
    lead?: Snippet<[Page | null, boolean]>;
    cacheKey?: string;
  } = $props();

  let page = $state<Page | null>(null);
  let error = $state<string | null>(null);
  let loadingMore = $state(false);
  let ticket = 0;

  async function fetchPage(source: () => Promise<Page>, key?: string, force = false) {
    const mine = ++ticket;
    if (!force && key) {
      const cached = getCachedPage(key);
      if (cached) {
        page = cached;
        error = null;
        return;
      }
    }
    page = null;
    error = null;
    try {
      const got = await source();
      if (mine === ticket) {
        page = got;
        if (key) setCachedPage(key, got);
      }
    } catch (e) {
      if (mine === ticket) error = describe(e);
    }
  }

  $effect(() => void fetchPage(load, cacheKey));

  async function more() {
    if (!page?.continuation || loadingMore) return;
    loadingMore = true;
    const mine = ticket;
    try {
      const next = await api.more(page.continuation);
      if (mine !== ticket) return;
      page.shelves.push(...next.shelves);
      page.continuation = next.shelves.length ? next.continuation : null;
      if (cacheKey) setCachedPage(cacheKey, page);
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
  <div class="loaded">
    {@render children(page)}
  </div>
  {#if page.continuation}
    <div class="more" {@attach watch}><button class="btn" onclick={more} disabled={loadingMore}>{t("loadMore")}</button></div>
  {/if}
{:else if error}
  <div class="empty" role="alert">
    <p>{error}</p>
    <button class="btn" onclick={() => fetchPage(load, cacheKey, true)}>{t("retry")}</button>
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
  .loaded {
    animation: fadeIn 0.22s var(--ease) both;
  }
  @keyframes fadeIn {
    from {
      opacity: 0;
    }
  }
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
    background: var(--raised);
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
