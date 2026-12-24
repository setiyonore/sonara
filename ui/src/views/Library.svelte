<script lang="ts">
  import Clock from "@lucide/svelte/icons/clock";
  import Folder from "@lucide/svelte/icons/folder";
  import Heart from "@lucide/svelte/icons/heart";
  import Plus from "@lucide/svelte/icons/plus";
  import { t } from "../lib/i18n.svelte";
  import { app, go } from "../lib/store.svelte";
  import CardTile from "../components/CardTile.svelte";
  import Cover from "../components/Cover.svelte";
  import NameDialog from "../components/NameDialog.svelte";
  import PageTitle from "../components/PageTitle.svelte";

  let naming = $state(false);
  const lists = $derived([
    { list: "liked" as const, icon: Heart, title: t("liked"), count: app.library.liked.length },
    { list: "local" as const, icon: Folder, title: t("localMusic"), count: app.library.local.length },
    { list: "recent" as const, icon: Clock, title: t("recent"), count: app.library.recent.length },
  ]);
</script>

<div class="page">
  <PageTitle title={t("library")} />
  <div class="lists">
    {#each lists as { list, icon: Icon, title, count } (list)}
      <button class="pane" onclick={() => go({ name: "list", list })}>
        <span class="badge lens"><Icon size={20} /></span><b>{title}</b><span class="dim num">{count}</span>
      </button>
    {/each}
  </div>

  <header>
    <h2>{t("playlists")}</h2>
    <button class="icon" aria-label={t("newPlaylist")} onclick={() => (naming = true)}><Plus size={21} /></button>
  </header>
  <div class="grid">
    {#each app.library.playlists as p (p.id)}
      <button class="tile" onclick={() => go({ name: "playlist", id: p.id })}>
        <Cover src={p.artwork} /><b class="ellipsis">{p.name}</b><span class="dim">{p.count} {t("songs").toLowerCase()}</span>
      </button>
    {:else}
      <button class="btn" onclick={() => (naming = true)}><Plus size={18} />{t("newPlaylist")}</button>
    {/each}
  </div>

  {#if app.library.saved.length}
    <header><h2>{t("saved")}</h2></header>
    <div class="grid">{#each app.library.saved as card (card.id)}<CardTile {card} />{/each}</div>
  {/if}
</div>

{#if naming}<NameDialog onclose={() => (naming = false)} />{/if}

<style>
  .lists {
    margin-top: 20px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 12px;
  }
  .lists button {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 13px;
    text-align: left;
    padding: 12px 16px 12px 12px;
    border-radius: 26px;
    transition: filter 0.15s;
  }
  .lists button:hover {
    filter: brightness(1.12);
  }
  .badge {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 15px;
  }
  b {
    font-weight: 600;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 30px 0 12px;
    padding-left: 8px;
  }
  .grid {
    display: grid;
    gap: 22px 18px;
    grid-template-columns: repeat(auto-fill, minmax(145px, 1fr));
    justify-items: start;
  }
  .tile {
    display: grid;
    width: 100%;
    text-align: left;
    --cover-radius: var(--radius);
  }
  .tile b {
    margin-top: 10px;
  }
  .btn {
    white-space: nowrap;
  }
</style>
