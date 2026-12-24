<script lang="ts">
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Pencil from "@lucide/svelte/icons/pencil";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import { api, type Track } from "../lib/api";
  import { type Key, t } from "../lib/i18n.svelte";
  import { app, back, refreshLibrary, run, toast } from "../lib/store.svelte";
  import Hero from "../components/Hero.svelte";
  import NameDialog from "../components/NameDialog.svelte";
  import TrackRow from "../components/TrackRow.svelte";

  let { list, playlist }: { list?: "liked" | "local" | "recent"; playlist?: number } = $props();

  const titles: Record<string, Key> = { liked: "liked", local: "localMusic", recent: "recent" };
  const empties: Record<string, Key> = { liked: "emptyLiked", local: "emptyLocal", recent: "emptyHistory" };

  const info = $derived(app.library.playlists.find((p) => p.id === playlist));
  let own = $state<Track[]>([]);
  let scanning = $state(false);
  let renaming = $state(false);
  let confirming = $state(false);

  $effect(() => {
    // Dimuat ulang setiap pustaka berubah, misalnya setelah lagu dihapus.
    void app.library;
    if (playlist !== undefined) void api.playlistTracks(playlist).then((x) => (own = x));
  });

  const tracks = $derived(list ? app.library[list] : own);
  const title = $derived(list ? t(titles[list]) : (info?.name ?? ""));

  async function scan() {
    scanning = true;
    const found = await run(api.scanLocal());
    await refreshLibrary();
    scanning = false;
    if (found !== undefined) toast(t("scanned", { n: found }));
  }

  async function remove() {
    if (!confirming) {
      confirming = true;
      setTimeout(() => (confirming = false), 3000);
      return;
    }
    await run(api.playlistDelete(playlist!));
    await refreshLibrary();
    back();
  }
</script>

<div class="page">
  <Hero {title} subtitle="{tracks.length} {t('songs').toLowerCase()}" artwork={info?.artwork ?? null} {tracks}>
    {#snippet actions()}
      {#if list === "local"}
        <button class="btn" onclick={scan} disabled={scanning}>
          {#if scanning}<LoaderCircle size={17} class="spin" />{t("scanning")}{:else}<RefreshCw size={17} />{t("scan")}{/if}
        </button>
      {/if}
      {#if info}
        <button class="btn" onclick={() => (renaming = true)}><Pencil size={16} />{t("rename")}</button>
        <button class={["btn", { primary: confirming }]} onclick={remove}><Trash2 size={16} />{confirming ? `${t("delete")}?` : t("delete")}</button>
      {/if}
    {/snippet}
  </Hero>
  {#if tracks.length}
  <div class="rows pane">
    {#each tracks as track, i (`${track.source}:${track.id}`)}
      <TrackRow {track} {playlist} onplay={() => run(api.play(tracks, i))} />
    {/each}
  </div>
  {:else}<p class="empty">{t(list ? empties[list] : "emptyPlaylist")}</p>{/if}
</div>

{#if renaming && info}<NameDialog rename={info} onclose={() => (renaming = false)} />{/if}

<style>
  .rows {
    margin-top: 20px;
    padding: 8px;
    border-radius: 28px;
  }
</style>
