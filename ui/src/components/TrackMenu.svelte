<script lang="ts">
  import Bookmark from "@lucide/svelte/icons/bookmark";
  import Disc3 from "@lucide/svelte/icons/disc-3";
  import Heart from "@lucide/svelte/icons/heart";
  import ListPlus from "@lucide/svelte/icons/list-plus";
  import ListStart from "@lucide/svelte/icons/list-start";
  import Plus from "@lucide/svelte/icons/plus";
  import Radio from "@lucide/svelte/icons/radio";
  import User from "@lucide/svelte/icons/user";
  import X from "@lucide/svelte/icons/x";
  import { api, artistLine, type Track } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { addToPlaylist, app, enqueue, isLiked, openAlbum, openArtist, refreshLibrary, run, startRadio, toggleLike } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";

  type MenuState = NonNullable<typeof app.menu>;
  let { menu }: { menu: MenuState } = $props();
  const track = $derived(menu.track);
  const artist = $derived(track.artists.find((a) => a.id));
  let picking = $state(false);
  let box = $state<HTMLElement>();
  let place = $state({ left: 0, top: 0 });

  $effect(() => {
    void picking;
    if (!box) return;
    const { offsetWidth: w, offsetHeight: h } = box;
    place = {
      left: Math.max(8, Math.min(menu.x - w / 2, innerWidth - w - 8)),
      top: Math.max(8, Math.min(menu.y + 8, innerHeight - h - 8)),
    };
    box.querySelector("button")?.focus({ preventScroll: true });
  });

  const close = () => (app.menu = null);

  function act(work: (picked: MenuState) => unknown) {
    const picked = $state.snapshot(menu) as MenuState;
    close();
    void work(picked);
  }

  async function removeFrom(id: number, target: Track) {
    await run(api.playlistRemove(id, target));
    await refreshLibrary();
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />
<button class="shade" aria-label={t("close")} onclick={close} tabindex="-1"></button>
<div class="menu glass" role="menu" bind:this={box} style:left="{place.left}px" style:top="{place.top}px">
  <div class="head">
    <span class="art"><Cover src={track.artwork} /></span>
    <span class="text"><b class="ellipsis">{track.title}</b><span class="dim ellipsis">{artistLine(track)}</span></span>
  </div>
  {#if picking}
    <div class="scroll">
      {#each app.library.playlists as p (p.id)}
        <button role="menuitem" onclick={() => act((m) => addToPlaylist(p.id, m.track))}><Bookmark size={18} /><span class="ellipsis">{p.name}</span></button>
      {/each}
    </div>
    <form onsubmit={(e) => {
      e.preventDefault();
      const name = String(new FormData(e.currentTarget).get("name") ?? "").trim();
      if (!name) return;
      act(async (m) => {
        const id = await run(api.playlistCreate(name));
        if (id === undefined) return;
        await refreshLibrary();
        await addToPlaylist(id, m.track);
      });
    }}>
      <input name="name" placeholder={t("newPlaylist")} aria-label={t("playlistName")} maxlength="80" />
      <button class="icon" aria-label={t("create")}><Plus size={18} /></button>
    </form>
  {:else}
    <button role="menuitem" onclick={() => act((m) => enqueue([m.track], true))}><ListStart size={18} />{t("playNext")}</button>
    <button role="menuitem" onclick={() => act((m) => enqueue([m.track], false))}><ListPlus size={18} />{t("addToQueue")}</button>
    {#if track.source === "youtube"}
      <button role="menuitem" onclick={() => act((m) => startRadio(m.track))}><Radio size={18} />{t("startRadio")}</button>
    {/if}
    <button role="menuitem" onclick={() => (picking = true)}><Plus size={18} />{t("addToPlaylist")}</button>
    <button role="menuitem" onclick={() => act((m) => toggleLike(m.track))}>
      <Heart size={18} fill={isLiked(track) ? "currentColor" : "none"} />{isLiked(track) ? t("unlike") : t("like")}</button>
    {#if track.album?.id}
      <button role="menuitem" onclick={() => act((m) => openAlbum(m.track.album!.id!, m.track.album!.name))}><Disc3 size={18} />{t("goToAlbum")}</button>
    {/if}
    {#if artist?.id}
      <button role="menuitem" onclick={() => act((m) => {
        const target = m.track.artists.find((a) => a.id);
        if (target?.id) openArtist(target.id, target.name);
      })}><User size={18} />{t("goToArtist")}</button>
    {/if}
    {#if menu.playlist !== undefined}
      <button role="menuitem" onclick={() => act((m) => removeFrom(m.playlist!, m.track))}><X size={18} />{t("removeFromPlaylist")}</button>
    {/if}
  {/if}
</div>

<style>
  .shade {
    position: fixed;
    inset: 0;
    z-index: 30;
    cursor: default;
  }
  .menu {
    position: fixed;
    z-index: 31;
    width: 268px;
    padding: 7px;
    border-radius: 26px;
    --glass-bg: var(--glass-menu-bg);
    color: var(--text);
  }
  .head {
    display: flex;
    gap: 11px;
    align-items: center;
    padding: 6px 7px 10px;
    margin-bottom: 6px;
    border-bottom: 1px solid var(--line);
  }
  .art {
    width: 42px;
    --cover-radius: 12px;
  }
  .text {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    font-size: 14px;
  }
  .menu [role="menuitem"] {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 42px;
    padding: 0 11px;
    border-radius: 18px;
    text-align: left;
  }
  .menu [role="menuitem"]:hover,
  .menu [role="menuitem"]:focus-visible {
    background: var(--hover);
    outline: none;
  }
  .scroll {
    max-height: 240px;
    overflow-y: auto;
  }
  form {
    display: flex;
    gap: 6px;
    padding: 6px 4px 2px;
  }
  input {
    flex: 1;
    min-width: 0;
    border: 1px solid var(--line);
    background: var(--hover);
    border-radius: 18px;
    padding: 0 14px;
  }
  @media (max-width: 820px) {
    .shade {
      background: var(--shade);
    }
    .menu {
      inset: auto 10px calc(10px + var(--safe-bottom)) !important;
      width: auto;
      border-radius: 32px;
      animation: rise 0.3s var(--ease);
    }
    .menu [role="menuitem"] {
      min-height: 48px;
    }
  }
  @keyframes rise {
    from {
      transform: translateY(60%);
      opacity: 0;
    }
  }
</style>
