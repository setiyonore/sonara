<script lang="ts">
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Compass from "@lucide/svelte/icons/compass";
  import Heart from "@lucide/svelte/icons/heart";
  import House from "@lucide/svelte/icons/house";
  import LibraryIcon from "@lucide/svelte/icons/library";
  import ListMusic from "@lucide/svelte/icons/list-music";
  import Plus from "@lucide/svelte/icons/plus";
  import SearchIcon from "@lucide/svelte/icons/search";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import { onMount, tick } from "svelte";
  import { fade } from "svelte/transition";
  import NameDialog from "./components/NameDialog.svelte";
  import NowPlaying from "./components/NowPlaying.svelte";
  import PlayerBar from "./components/PlayerBar.svelte";
  import Scene from "./components/Scene.svelte";
  import SearchField from "./components/SearchField.svelte";
  import TrackMenu from "./components/TrackMenu.svelte";
  import UpdateBanner from "./components/UpdateBanner.svelte";
  import { api } from "./lib/api";
  import { readScroll, saveScroll } from "./lib/cache";
  import { t } from "./lib/i18n.svelte";
  import { app, back, forward, go, livePosition, run, seek, start } from "./lib/store.svelte";
  import Browse from "./views/Browse.svelte";
  import Explore from "./views/Explore.svelte";
  import Home from "./views/Home.svelte";
  import Library from "./views/Library.svelte";
  import Search from "./views/Search.svelte";
  import Settings from "./views/Settings.svelte";
  import TrackList from "./views/TrackList.svelte";

  let main = $state<HTMLElement>();
  let field = $state<SearchField>();
  let naming = $state(false);

  onMount(() => void start());

  const places = $derived(
    [
      { name: "home" as const, icon: House, online: true },
      { name: "explore" as const, icon: Compass, online: true },
      { name: "library" as const, icon: LibraryIcon, online: false },
      { name: "settings" as const, icon: SettingsIcon, online: false },
    ].filter((x) => app.info.online || !x.online),
  );
  /** Di ponsel, Pengaturan dibuka dari pojok halaman kalau tempatnya penuh. */
  const tabs = $derived(app.info.online ? places.slice(0, 3) : places);

  const viewKey = $derived(JSON.stringify(app.view));
  const current = $derived(app.view.name === "list" || app.view.name === "playlist" ? "library" : app.view.name);
  const activeTabIdx = $derived(tabs.findIndex((item) => item.name === current));

  $effect(() => {
    const key = viewKey;
    const restore = app.navDir === "back";
    void tick().then(() => {
      requestAnimationFrame(() => {
        if (!main) return;
        main.scrollTop = restore ? readScroll(key) : 0;
      });
    });
  });

  function onScroll() {
    if (main) saveScroll(viewKey, main.scrollTop);
  }

  function shortcut(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (target.closest("input, select, textarea, dialog") || event.altKey) return;
    if (event.ctrlKey || event.metaKey) {
      if (event.key === "k" && app.info.online) {
        event.preventDefault();
        go({ name: "search" });
        void tick().then(() => field?.focus());
      }
      return;
    }
    if (event.key === " " && !target.closest("button")) {
      event.preventDefault();
      void run(api.toggle());
    } else if (event.key === "ArrowRight") seek(livePosition() + 10);
    else if (event.key === "ArrowLeft") seek(Math.max(0, livePosition() - 10));
    else if (event.key === "Escape" && app.expanded && !app.menu) history.back();
  }
</script>

<svelte:window onkeydown={shortcut} />

{#if app.ready}
  <div class={["shell", { covered: app.expanded }]} inert={app.expanded}>
    <Scene src={app.player.current?.track.artwork ?? null} light={app.light} />
    <nav class="side pane" aria-label={t("home")}>
      <div class="brand"><img src="/ikon.png" alt="" width="34" height="34" /><b>Sonara</b></div>
      {#each places as { name, icon: Icon } (name)}
        <button class={{ lens: current === name }} aria-current={current === name ? "page" : undefined} onclick={() => go({ name })}>
          <Icon size={20} />{t(name)}</button>
      {/each}
      <div class="label dim">{t("playlists")}
        <button class="icon" aria-label={t("newPlaylist")} onclick={() => (naming = true)}><Plus size={18} /></button></div>
      <div class="lists">
        <button class={{ lens: app.view.name === "list" && app.view.list === "liked" }} onclick={() => go({ name: "list", list: "liked" })}>
          <Heart size={19} /><span class="ellipsis">{t("liked")}</span></button>
        {#each app.library.playlists as p (p.id)}
          <button class={{ lens: app.view.name === "playlist" && app.view.id === p.id }} onclick={() => go({ name: "playlist", id: p.id })}>
            <ListMusic size={19} /><span class="ellipsis">{p.name}</span></button>
        {/each}
      </div>
    </nav>

    <main bind:this={main} onscroll={onScroll}>
      {#key viewKey}
        <div class={["view-stage", `dir-${app.navDir}`]}>
          {#if app.view.name === "home"}<Home />
          {:else if app.view.name === "explore"}<Explore />
          {:else if app.view.name === "search"}<Search />
          {:else if app.view.name === "library"}<Library />
          {:else if app.view.name === "settings"}<Settings />
          {:else if app.view.name === "browse"}<Browse card={app.view.card} />
          {:else if app.view.name === "list"}<TrackList list={app.view.list} />
          {:else if app.view.name === "playlist"}<TrackList playlist={app.view.id} />{/if}
        </div>
      {/key}
    </main>

    <div class="top">
      <div class="glass">
        <button class="icon" aria-label={t("back")} onclick={back}><ChevronLeft size={21} /></button>
        <button class="icon" aria-label={t("forward")} onclick={forward}><ChevronRight size={21} /></button>
      </div>
      {#if app.info.online}<div class="glass find"><SearchField bind:this={field} /></div>{/if}
    </div>

    <div class="dock">
      <PlayerBar />
      <div class="foot">
        <nav class="tabs glass" aria-label={t("home")} style:--tabs={tabs.length}>
          {#if activeTabIdx >= 0}
            <span class="tab-slider" style:--idx={activeTabIdx} aria-hidden="true"></span>
          {/if}
          {#each tabs as { name, icon: Icon } (name)}
            <button class={{ active: current === name }} aria-current={current === name ? "page" : undefined} onclick={() => go({ name })}>
              <Icon size={21} /><span>{t(name)}</span></button>
          {/each}
        </nav>
        {#if app.info.online}
          <div class="glass round"><button class={["icon", { active: current === "search" }]} aria-label={t("search")}
            onclick={() => go({ name: "search" })}><SearchIcon size={22} /></button></div>
        {/if}
      </div>
    </div>
  </div>

  {#if app.expanded}<NowPlaying />{/if}
  {#if app.menu}<TrackMenu menu={app.menu} />{/if}
  {#if naming}<NameDialog onclose={() => (naming = false)} />{/if}
  <UpdateBanner />
{/if}

<div class="toasts" role="status" aria-live="polite">
  {#if app.toast}{#key app.toast.id}<div class="glass" transition:fade={{ duration: 160 }}>{app.toast.text}</div>{/key}{/if}
</div>

<style>
  .shell {
    height: 100%;
    display: grid;
    grid-template-columns: 248px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    position: relative;
    isolation: isolate;
  }
  /* Tertutup pemutar layar penuh: tidak perlu digambar lagi. */
  .covered {
    visibility: hidden;
    transition: visibility 0s 0.38s;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 14px 0 14px 14px;
    padding: 18px 12px;
    border-radius: 26px;
    min-height: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 2px 10px 16px;
    font-size: 20px;
    letter-spacing: -0.02em;
  }
  .brand img {
    border-radius: 9px;
    box-shadow: 0 3px 10px rgb(0 0 0 / 0.2);
  }
  .side button:not(.icon) {
    display: flex;
    align-items: center;
    gap: 13px;
    width: 100%;
    min-height: 44px;
    padding: 0 14px;
    border-radius: 15px;
    font-weight: 550;
    text-align: left;
    flex: none;
    transition: background 0.16s var(--ease), transform 0.22s var(--spring), color 0.16s var(--ease);
  }
  .side button:not(.lens):hover {
    background: var(--hover);
  }
  .side button:not(.icon):active {
    transform: scale(0.98);
  }
  .side .lens {
    font-weight: 650;
    color: var(--accent-text);
  }
  .label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 4px 0 14px;
    font-size: 13px;
    font-weight: 650;
  }
  .lists {
    display: grid;
    gap: 4px;
    align-content: start;
    overflow-y: auto;
    min-height: 0;
    margin: 0 -12px -18px;
    padding: 2px 12px 18px;
    scrollbar-width: none;
  }
  main {
    overflow-y: auto;
    overflow-x: hidden;
    padding-bottom: 128px;
    scroll-behavior: auto;
  }
  .view-stage {
    min-height: 100%;
    will-change: transform, opacity;
  }
  .dir-tab {
    animation: viewTab 0.21s var(--ease) both;
  }
  .dir-forward {
    animation: viewForward 0.26s var(--ease) both;
  }
  .dir-back {
    animation: viewBack 0.26s var(--ease) both;
  }
  @keyframes viewTab {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }
  @keyframes viewForward {
    from {
      opacity: 0;
      transform: translateX(18px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }
  @keyframes viewBack {
    from {
      opacity: 0;
      transform: translateX(-18px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }
  .top {
    position: absolute;
    left: calc(248px + var(--gutter));
    top: 14px;
    z-index: 5;
    display: flex;
    gap: 10px;
    width: min(560px, 100% - 248px - 2 * var(--gutter));
  }
  .top > div {
    border-radius: 24px;
    padding: 0 5px;
    display: flex;
    align-items: center;
    height: 48px;
  }
  .top .find {
    display: block;
    padding: 0;
    flex: 1;
    min-width: 0;
  }
  .dock {
    position: absolute;
    left: calc(248px + var(--gutter));
    right: var(--gutter);
    bottom: 14px;
    z-index: 5;
  }
  .foot {
    display: none;
  }
  .toasts {
    position: fixed;
    inset: auto 0 112px;
    z-index: 40;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .toasts div {
    grid-area: 1 / 1;
    padding: 11px 20px;
    border-radius: 99px;
    max-width: calc(100vw - 40px);
    font-weight: 550;
    background: var(--glass-menu-bg);
  }
  @media (max-width: 820px) {
    .shell {
      grid-template-columns: minmax(0, 1fr);
    }
    .side,
    .top {
      display: none;
    }
    main {
      padding-bottom: calc(184px + var(--safe-bottom));
    }
    /* Scrim gradien halus di bawah mencegah teks/kartu bertabrakan di balik bilah bawah. */
    .dock {
      left: 0;
      right: 0;
      bottom: 0;
      padding: 22px 12px calc(12px + var(--safe-bottom));
      background: linear-gradient(
        180deg,
        transparent 0%,
        color-mix(in oklab, var(--bg) 88%, transparent) 24%,
        var(--bg) 48%
      );
      display: grid;
      gap: 9px;
    }
    .foot {
      display: flex;
      gap: 9px;
    }
    .tabs {
      position: relative;
      flex: 1;
      min-width: 0;
      display: grid;
      grid-template-columns: repeat(var(--tabs, 3), minmax(0, 1fr));
      border-radius: 22px;
      padding: 5px;
    }
    .tab-slider {
      position: absolute;
      top: 5px;
      bottom: 5px;
      left: 5px;
      width: calc((100% - 10px) / var(--tabs, 3));
      border-radius: 17px;
      background: var(--tab-lens);
      box-shadow: var(--tab-lens-edge);
      transform: translateX(calc(var(--idx, 0) * 100%));
      transition: transform 0.28s var(--ease);
      pointer-events: none;
      z-index: 0;
    }
    .tabs button {
      position: relative;
      z-index: 1;
      min-width: 0;
      height: 52px;
      display: grid;
      place-content: center;
      justify-items: center;
      gap: 2px;
      border-radius: 17px;
      font-size: 11.5px;
      font-weight: 600;
      color: var(--dim);
      transition: transform 0.2s var(--spring), color 0.18s var(--ease);
    }
    .tabs button:active {
      transform: scale(0.94);
    }
    .tabs button.active {
      color: var(--accent-text);
    }
    .round {
      flex: none;
      border-radius: 22px;
      padding: 5px;
      display: grid;
      place-items: center;
    }
    .round .icon {
      width: 52px;
      height: 52px;
      border-radius: 17px;
      color: var(--dim);
    }
    .round .icon.active {
      background: var(--tab-lens);
      box-shadow: var(--tab-lens-edge);
      color: var(--accent-text);
    }
    .toasts {
      bottom: calc(168px + var(--safe-bottom));
    }
  }
</style>
