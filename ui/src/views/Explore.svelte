<script lang="ts">
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import Loadable from "../components/Loadable.svelte";
  import PageTitle from "../components/PageTitle.svelte";
  import ShelfView from "../components/ShelfView.svelte";
</script>

<div class="page">
  <PageTitle title={t("explore")} />
  <Loadable load={api.explore} cacheKey="explore">
    {#snippet children(page)}
      {#each page.shelves as shelf, i (i)}<ShelfView {shelf} radio />{/each}
    {/snippet}
  </Loadable>
</div>
