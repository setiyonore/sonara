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

  $effect(() => {
    void viewKey;
    main?.scrollTo(0, 0);
  });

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

  /** Menggeser pantulan spekular halus mengikuti posisi kursor di atas kaca. */
  function glint(event: PointerEvent) {
    if (event.pointerType === "touch" || !app.settings?.glass || app.settings.reduceMotion) return;
    const surface = (event.target as HTMLElement | null)?.closest(".glass, .pane") as HTMLElement | null;
    if (!surface) return;
    const r = surface.getBoundingClientRect();
    surface.style.setProperty("--gx", `${event.clientX - r.left}px`);
    surface.style.setProperty("--gy", `${event.clientY - r.top}px`);
  }
</script>

<svelte:window onkeydown={shortcut} onpointermove={glint} />

{#if app.ready}
  <div class={["shell", { covered: app.expanded }]} inert={app.expanded}>
    <Scene src={app.player.current?.track.artwork ?? null} light={app.light} />
    <nav class="side pane" aria-label={t("home")}>
      <div class="brand"><img src="/ikon.svg" alt="" width="32" height="32" /><b>Sonara</b></div>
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

    <main bind:this={main}>
      {#key viewKey}
        {#if app.view.name === "home"}<Home />
        {:else if app.view.name === "explore"}<Explore />
        {:else if app.view.name === "search"}<Search />
        {:else if app.view.name === "library"}<Library />
        {:else if app.view.name === "settings"}<Settings />
        {:else if app.view.name === "browse"}<Browse card={app.view.card} />
        {:else if app.view.name === "list"}<TrackList list={app.view.list} />
        {:else if app.view.name === "playlist"}<TrackList playlist={app.view.id} />{/if}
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
      <nav class="tabs glass" aria-label={t("home")}>
        {#each tabs as { name, icon: Icon } (name)}
          <button class={{ lens: current === name }} aria-current={current === name ? "page" : undefined} onclick={() => go({ name })}>
            <Icon size={21} /><span>{t(name)}</span></button>
        {/each}
      </nav>
      {#if app.info.online}
        <div class="glass round"><button class={["icon", { lens: current === "search" }]} aria-label={t("search")}
          onclick={() => go({ name: "search" })}><SearchIcon size={23} /></button></div>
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
    grid-template-columns: 252px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    position: relative;
    isolation: isolate;
  }
  /* Tertutup pemutar layar penuh: tidak perlu digambar lagi. */
  .covered {
    visibility: hidden;
    transition: visibility 0s 0.45s;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 16px 0 16px 16px;
    padding: 20px 14px;
    border-radius: 32px;
    min-height: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 0 10px 16px;
    font-size: 20px;
    letter-spacing: -0.02em;
  }
  .side button:not(.icon) {
    display: flex;
    align-items: center;
    gap: 13px;
    width: 100%;
    min-height: 46px;
    padding: 0 15px;
    border-radius: 18px;
    font-weight: 550;
    text-align: left;
    flex: none;
    transition: background 0.16s var(--ease), transform 0.24s var(--spring), box-shadow 0.2s var(--ease);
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
    padding: 14px 4px 0 15px;
    font-size: 13.5px;
    font-weight: 600;
  }
  .lists {
    display: grid;
    gap: 4px;
    align-content: start;
    overflow-y: auto;
    min-height: 0;
    /* Ruang supaya bayangan pilihan aktif tidak terpotong. */
    margin: 0 -14px -20px;
    padding: 2px 14px 20px;
    scrollbar-width: none;
  }
  main {
    overflow-y: auto;
    overflow-x: hidden;
    padding-bottom: 128px;
  }
  .top {
    position: absolute;
    left: calc(252px + var(--gutter));
    top: 16px;
    z-index: 5;
    display: flex;
    gap: 12px;
    width: min(570px, 100% - 252px - 2 * var(--gutter));
  }
  .top > div {
    border-radius: 25px;
    padding: 0 5px;
    display: flex;
    align-items: center;
    height: 50px;
  }
  .top .find {
    display: block;
    padding: 0;
    flex: 1;
    min-width: 0;
  }
  .dock {
    position: absolute;
    left: calc(252px + var(--gutter));
    right: var(--gutter);
    bottom: 16px;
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
    padding: 12px 22px;
    border-radius: 99px;
    max-width: calc(100vw - 40px);
    font-weight: 550;
    --glass-bg: var(--glass-menu-bg);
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
      padding-bottom: calc(176px + var(--safe-bottom));
    }
    .dock {
      left: 14px;
      right: 14px;
      bottom: calc(14px + var(--safe-bottom));
      display: grid;
      gap: 10px;
    }
    .foot {
      display: flex;
      gap: 10px;
    }
    .tabs {
      flex: 1;
      min-width: 0;
      display: flex;
      border-radius: 999px;
      padding: 5px;
    }
    .tabs button {
      flex: 1;
      min-width: 0;
      height: 54px;
      display: grid;
      place-content: center;
      justify-items: center;
      gap: 2px;
      border-radius: 999px;
      font-size: 11.5px;
      font-weight: 600;
      transition: transform 0.22s var(--spring), color 0.16s var(--ease);
    }
    .tabs button:active {
      transform: scale(0.94);
    }
    .tabs .lens {
      background: var(--tab-lens);
      box-shadow: var(--tab-lens-edge);
      color: var(--accent-text);
    }
    .round {
      flex: none;
      border-radius: 50%;
      padding: 5px;
    }
    .round .icon {
      width: 54px;
      height: 54px;
    }
    .round .lens {
      background: var(--tab-lens);
      box-shadow: var(--tab-lens-edge);
      color: var(--accent-text);
    }
    .toasts {
      bottom: calc(166px + var(--safe-bottom));
    }
  }
</style>
