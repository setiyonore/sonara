<script lang="ts">
  import SearchIcon from "@lucide/svelte/icons/search";
  import { api, type Filter } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { search, submit } from "../lib/search.svelte";
  import Loadable from "../components/Loadable.svelte";
  import PageTitle from "../components/PageTitle.svelte";
  import SearchField from "../components/SearchField.svelte";
  import ShelfView from "../components/ShelfView.svelte";

  const filters: Filter[] = ["all", "songs", "albums", "artists", "playlists"];
</script>

<div class="page">
  <PageTitle title={t("search")} quiet />
  <div class="field pane"><SearchField /></div>

  {#if search.typing && search.suggestions.length}
    <ul class="pane">
      {#each search.suggestions as s (s)}<li><button onclick={() => submit(s)}><SearchIcon size={16} />{s}</button></li>{/each}
    </ul>
  {:else if search.query}
    <div class="filters pane" role="group">
      {#each filters as f}
        <button class={{ lens: search.filter === f }} aria-pressed={search.filter === f} onclick={() => (search.filter = f)}>{t(f)}</button>
      {/each}
    </div>
    {#key `${search.filter} ${search.query}`}
      <Loadable load={() => api.search(search.query, search.filter)} cacheKey={`search:${search.filter}:${search.query}`}>
        {#snippet children(page)}
          {#each page.shelves as shelf, i (i)}
            <ShelfView shelf={{ ...shelf, title: shelf.title || (search.filter === "all" && i === 0 ? t("topResult") : "") }} list radio />
          {:else}<p class="empty">{t("noResults", { q: search.query })}</p>{/each}
        {/snippet}
      </Loadable>
    {/key}
  {/if}
</div>

<style>
  .field {
    display: none;
    margin-top: 16px;
    border-radius: 25px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 8px;
    max-width: 560px;
    border-radius: 28px;
  }
  li button {
    display: flex;
    gap: 13px;
    align-items: center;
    width: 100%;
    padding: 12px 14px;
    border-radius: 20px;
    text-align: left;
  }
  li button:hover {
    background: var(--hover);
  }
  .filters {
    display: flex;
    width: fit-content;
    max-width: 100%;
    padding: 5px;
    border-radius: 99px;
  }
  .filters button {
    padding: 9px 17px;
    border-radius: 99px;
    font-weight: 600;
    white-space: nowrap;
  }
  @media (max-width: 820px) {
    .field {
      display: block;
    }
    ul,
    .filters {
      margin-top: 14px;
    }
    .filters button {
      padding: 9px 11px;
      font-size: 14px;
    }
  }
</style>
