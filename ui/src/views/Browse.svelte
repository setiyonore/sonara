<script lang="ts">
  import Bookmark from "@lucide/svelte/icons/bookmark";
  import { api, type Card, type Page, type Track } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, refreshLibrary, run } from "../lib/store.svelte";
  import Hero from "../components/Hero.svelte";
  import Loadable from "../components/Loadable.svelte";
  import ShelfView from "../components/ShelfView.svelte";

  let { card }: { card: Card } = $props();
  const saved = $derived(app.library.saved.some((c) => c.id === card.id));
  const savable = $derived(card.kind !== "category");

  const tracksOf = (page: Page) =>
    page.shelves.flatMap((s) => s.items.filter((i) => i.type === "track") as Track[]);

  async function toggleSaved(page: Page) {
    const full = { ...card, title: page.title || card.title, subtitle: card.subtitle || page.subtitle, artwork: page.artwork ?? card.artwork };
    await run(api.setSaved(full, !saved));
    await refreshLibrary();
  }
</script>

<div class="page">
  <Loadable load={() => api.browse(card.id, card.params)} cacheKey={`browse:${card.id}:${card.params ?? ""}`}>
    {#snippet children(page)}
      <Hero title={page.title || card.title} subtitle={page.subtitle} description={page.description}
        artwork={page.artwork} round={card.kind === "artist"} tracks={tracksOf(page)}>
        {#snippet actions()}
          {#if savable}
            <button class="btn" aria-pressed={saved} onclick={() => toggleSaved(page)}>
              <Bookmark size={17} fill={saved ? "currentColor" : "none"} />{saved ? t("saved") : t("save")}</button>
          {/if}
        {/snippet}
      </Hero>
      {#each page.shelves as shelf, i (i)}
        <ShelfView {shelf} list={card.kind !== "artist" || shelf.items.length <= 5}
          numbered={card.kind === "album" && shelf.items[0]?.type === "track"} />
      {/each}
    {/snippet}
  </Loadable>
</div>
