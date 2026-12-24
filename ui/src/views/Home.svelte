<script lang="ts">
  import { api, type Card, type Page, type Track } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, run } from "../lib/store.svelte";
  import Feature from "../components/Feature.svelte";
  import Loadable from "../components/Loadable.svelte";
  import PageTitle from "../components/PageTitle.svelte";
  import ShelfView from "../components/ShelfView.svelte";
  import TrackRow from "../components/TrackRow.svelte";

  const recent = $derived(app.library.recent.slice(0, 6));
  const most = $derived(app.library.mostPlayed.slice(0, 12));

  function featured(page: Page): Card | undefined {
    const cards = page.shelves.flatMap((s) => s.items).filter((i) => i.type === "card") as Card[];
    return cards.find((c) => c.kind === "album") ?? cards.find((c) => c.kind === "playlist");
  }

  const items = (tracks: Track[]) => tracks.map((x) => ({ type: "track" as const, ...x }));
</script>

<div class="page">
  <PageTitle title={t("home")} quiet />
  <Loadable load={api.home} cacheKey="home">
    {#snippet lead(page, failed)}
      {#if page && featured(page)}<Feature card={featured(page)!} />{:else if !page && !failed}<div class="pane wait"></div>{/if}
      {#if recent.length >= 3}
        <section class="pane recent">
          <h2>{t("recent")}</h2>
          <div>{#each recent as track, i (i)}<TrackRow {track} onplay={() => run(track.source === "youtube" ? api.play([track], 0) : api.play(recent, i))} />{/each}</div>
        </section>
      {/if}
    {/snippet}
    {#snippet children(page)}
      {#each page.shelves as shelf, i (i)}
        <ShelfView {shelf} radio />
        {#if i === 0 && most.length >= 4}<ShelfView shelf={{ title: t("mostPlayed"), items: items(most) }} radio />{/if}
      {/each}
    {/snippet}
  </Loadable>
</div>

<style>
  .wait {
    height: clamp(148px, 21vw, 260px);
    border-radius: 36px;
  }
  .recent {
    margin-top: 18px;
    padding: 18px 14px 14px;
    border-radius: 32px;
  }
  h2 {
    margin: 0 0 8px 8px;
  }
  .recent div {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 270px), 1fr));
    gap: 4px 14px;
  }
  @media (max-width: 820px) {
    .wait {
      margin-top: 18px;
    }
    .recent {
      margin-top: 16px;
      padding: 16px 10px 10px;
      border-radius: 30px;
    }
    .recent div > :global(:nth-child(n + 5)) {
      display: none;
    }
  }
</style>
