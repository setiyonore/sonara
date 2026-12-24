<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Heart from "@lucide/svelte/icons/heart";
  import ListMusic from "@lucide/svelte/icons/list-music";
  import MessageSquareText from "@lucide/svelte/icons/message-square-text";
  import Moon from "@lucide/svelte/icons/moon";
  import { MediaQuery } from "svelte/reactivity";
  import { fly } from "svelte/transition";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, back, openArtist, run, toggleLike } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";
  import LyricLine from "./LyricLine.svelte";
  import LyricsView from "./LyricsView.svelte";
  import QueueView from "./QueueView.svelte";
  import Scene from "./Scene.svelte";
  import Seek from "./Seek.svelte";
  import Transport from "./Transport.svelte";
  import Volume from "./Volume.svelte";

  const track = $derived(app.player.current?.track);
  const narrow = new MediaQuery("(max-width: 820px)");
  let sleeping = $state(false);

  // Gestur tarik ke bawah di ponsel untuk menutup layar Sedang Diputar secara alami.
  let dragY = $state(0);
  let pulling = $state(false);
  let swipeStart: { x: number; y: number; at: number } | null = null;

  const pick = (panel: "lyrics" | "queue") => (app.panel = app.panel === panel ? "none" : panel);

  function sleep(minutes: number | null) {
    sleeping = false;
    void run(api.setSleep(minutes));
  }

  function onTouchStart(event: TouchEvent) {
    if (!narrow.current || event.touches.length !== 1) return;
    const target = event.target as HTMLElement | null;
    // Jangan mengganggu geser daftar lirik/antrean atau slider seek.
    if (target?.closest("input, .panel")) return;
    const touch = event.touches[0];
    swipeStart = { x: touch.clientX, y: touch.clientY, at: performance.now() };
  }

  function onTouchMove(event: TouchEvent) {
    if (!swipeStart || event.touches.length !== 1) return;
    const touch = event.touches[0];
    const dx = touch.clientX - swipeStart.x;
    const dy = touch.clientY - swipeStart.y;
    if (!pulling) {
      if (dy > 12 && dy > Math.abs(dx) * 1.25) {
        pulling = true;
      } else if (Math.abs(dx) > 14 || dy < -10) {
        swipeStart = null;
        return;
      }
    }
    if (pulling) {
      dragY = Math.max(0, dy);
    }
  }

  function onTouchEnd() {
    if (!swipeStart) return;
    const elapsed = Math.max(1, performance.now() - swipeStart.at);
    const velocity = dragY / elapsed;
    const shouldClose = pulling && (dragY > 96 || (dragY > 42 && velocity > 0.45));
    swipeStart = null;
    pulling = false;
    dragY = 0;
    if (shouldClose) back();
  }
</script>

{#if track}
  <div
    class={["now dark", app.panel, { pulling }]}
    role="dialog"
    aria-modal="true"
    aria-label={t("playingNow")}
    tabindex="-1"
    style:transform={dragY ? `translateY(${dragY}px)` : undefined}
    style:border-radius={dragY ? `${Math.min(28, dragY * 0.25)}px` : undefined}
    ontouchstart={onTouchStart}
    ontouchmove={onTouchMove}
    ontouchend={onTouchEnd}
    ontouchcancel={onTouchEnd}
    transition:fly={{ y: 420, duration: app.settings?.reduceMotion ? 0 : 340, opacity: 0.2 }}
  >
    <Scene src={track.artwork} full />

    <div class="grabber" aria-hidden="true"><span></span></div>

    <header>
      <div class="pill-group"><button class="icon" aria-label={t("close")} onclick={back}><ChevronDown size={24} /></button></div>
      <div class="pill-group">
        <button class={["icon", { active: app.player.sleep !== null }]} aria-expanded={sleeping}
          aria-label={t("sleepTimer")} onclick={() => (sleeping = !sleeping)}><Moon size={20} /></button>
        <button class="icon" aria-label={t("more")}
          onclick={(e) => (app.menu = { track, x: e.clientX, y: e.clientY })}><Ellipsis size={21} /></button>
        {#if sleeping}
          <div class="choices glass" role="menu" aria-label={t("sleepTimer")}>
            {#each [15, 30, 45, 60] as n}<button role="menuitem" onclick={() => sleep(n)}>{t("minutes", { n })}</button>{/each}
            <button role="menuitem" onclick={() => sleep(0)}>{t("sleepEnd")}</button>
            {#if app.player.sleep !== null}<button role="menuitem" onclick={() => sleep(null)}>{t("off")}</button>{/if}
          </div>
        {/if}
      </div>
    </header>

    <div class="stage">
      <div class="deck">
        <div class={["cover", { rest: !app.player.playing }]}><Cover src={track.artwork} eager /></div>
        <div class="controls">
          <div class="meta">
            <div class="names">
              <h1 class="ellipsis">{track.title}</h1>
              <p class="ellipsis dim">
                {#each track.artists as artist, i}{i ? ", " : ""}{#if artist.id}<button class="link"
                      onclick={() => openArtist(artist.id!, artist.name)}>{artist.name}</button>{:else}{artist.name}{/if}{/each}
              </p>
            </div>
            <button class={["icon like-btn", { active: app.player.liked }]} aria-pressed={app.player.liked}
              aria-label={app.player.liked ? t("unlike") : t("like")} onclick={() => toggleLike(track)}>
              <Heart size={22} fill={app.player.liked ? "currentColor" : "none"} /></button>
          </div>
          {#if narrow.current && app.panel === "none"}<LyricLine {track} onopen={() => pick("lyrics")} />{/if}
          <Seek />
          <Transport size="large" />
          {#if !app.info.mobile}<div class="volume"><Volume /></div>{/if}
        </div>
      </div>

      {#if app.panel !== "none"}
        {#key app.panel}
          <div class="panel">
            {#if app.panel === "lyrics"}<LyricsView {track} />{:else}<QueueView />{/if}
          </div>
        {/key}
      {/if}
    </div>

    <div class="switch" role="group">
      <button class={{ active: app.panel === "lyrics" }} aria-pressed={app.panel === "lyrics"} onclick={() => pick("lyrics")}>
        <MessageSquareText size={18} />{t("lyrics")}</button>
      <button class={{ active: app.panel === "queue" }} aria-pressed={app.panel === "queue"} onclick={() => pick("queue")}>
        <ListMusic size={18} />{t("queue")}</button>
    </div>
  </div>
{/if}

<style>
  .now {
    /* Layar Sedang Diputar selalu gelap hangat agar nyaman fokus pada musik & lirik. */
    --veil: linear-gradient(180deg, rgb(14 16 20 / 0.24) 0%, rgb(14 16 20 / 0.74) 56%, #0e1014 96%);
    --side: min(410px, 100vh - 380px);
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 12px;
    color: var(--text);
    background: #0e1014;
    padding: calc(16px + var(--safe-top)) 24px calc(18px + var(--safe-bottom));
    transition: transform 0.28s var(--spring), border-radius 0.2s var(--ease);
    overflow: hidden;
  }
  .now.pulling {
    transition: none;
  }
  .grabber {
    display: none;
  }
  header {
    display: flex;
    justify-content: space-between;
    z-index: 3;
  }
  .pill-group {
    position: relative;
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 99px;
    background: rgb(255 255 255 / 0.08);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.08);
  }
  .pill-group .active {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .choices {
    position: absolute;
    top: 56px;
    right: 0;
    min-width: 208px;
    padding: 7px;
    border-radius: 22px;
    background: var(--glass-menu-bg);
    display: grid;
  }
  .choices button {
    padding: 11px 14px;
    text-align: left;
    border-radius: 15px;
    transition: background 0.14s var(--ease);
  }
  .choices button:hover {
    background: var(--hover);
  }
  .stage {
    flex: 1;
    min-height: 0;
    display: flex;
    justify-content: center;
    align-items: center;
    gap: clamp(28px, 5vw, 72px);
    padding: 0 clamp(0px, 3vw, 40px);
  }
  .deck {
    width: max(340px, var(--side));
    max-width: 100%;
    min-width: 0;
    flex: none;
    display: grid;
    gap: 18px;
  }
  .cover {
    width: min(max(280px, var(--side)), 100%);
    margin: 0 auto;
    display: grid;
    align-items: center;
    overflow: hidden;
    --cover-radius: 26px;
    border-radius: 26px;
    box-shadow:
      0 26px 64px rgb(0 0 0 / 0.52),
      0 0 0 1px rgb(255 255 255 / 0.1);
    transition: transform 0.5s var(--spring), box-shadow 0.4s var(--ease);
  }
  .rest {
    transform: scale(0.95);
    box-shadow:
      0 16px 38px rgb(0 0 0 / 0.36),
      0 0 0 1px rgb(255 255 255 / 0.08);
  }
  .controls {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    gap: 12px;
    padding: 18px 20px 16px;
    border-radius: 24px;
    background: rgb(22 25 32 / 0.86);
    box-shadow:
      0 0 0 1px rgb(255 255 255 / 0.08),
      0 16px 40px rgb(0 0 0 / 0.32);
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .names {
    flex: 1;
    min-width: 0;
  }
  .names h1 {
    font-size: 24px;
    line-height: 1.2;
    letter-spacing: -0.015em;
  }
  .like-btn {
    width: 44px;
    height: 44px;
    color: var(--dim);
  }
  .like-btn.active {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .link:hover {
    text-decoration: underline;
  }
  .panel {
    flex: 1 1 0;
    align-self: stretch;
    max-width: 720px;
    min-width: 0;
    min-height: 0;
    animation: panelIn 0.24s var(--ease) both;
  }
  @keyframes panelIn {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }
  .switch {
    align-self: flex-end;
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 22px;
    background: rgb(255 255 255 / 0.08);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.08);
  }
  .switch button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 42px;
    padding: 0 18px;
    border-radius: 18px;
    font-weight: 650;
    color: var(--dim);
    transition: background 0.18s var(--ease), color 0.16s var(--ease), transform 0.2s var(--spring);
  }
  .switch button:active {
    transform: scale(0.96);
  }
  .switch button.active {
    background: rgb(255 255 255 / 0.14);
    color: #fff;
  }
  @media (max-width: 820px) {
    .now {
      padding: calc(8px + var(--safe-top)) 14px calc(14px + var(--safe-bottom));
      gap: 10px;
    }
    .grabber {
      display: grid;
      place-items: center;
      padding: 2px 0 0;
    }
    .grabber span {
      width: 38px;
      height: 4px;
      border-radius: 99px;
      background: rgb(255 255 255 / 0.24);
    }
    .stage {
      flex-direction: column-reverse;
      justify-content: flex-start;
      align-items: stretch;
      gap: 12px;
      padding: 0;
    }
    .deck {
      width: 100%;
      flex: 1;
      display: flex;
      flex-direction: column;
      justify-content: flex-end;
      gap: 16px;
    }
    .lyrics .deck,
    .queue .deck {
      flex: none;
    }
    .cover {
      width: min(74vw, 310px);
      margin: auto;
      --cover-radius: 24px;
      border-radius: 24px;
    }
    .lyrics .cover,
    .queue .cover {
      display: none;
    }
    .controls {
      gap: 12px;
      padding: 16px 16px 14px;
      border-radius: 24px;
    }
    .names h1 {
      font-size: clamp(20px, 5.2vw, 23px);
    }
    .volume {
      display: none;
    }
    .panel {
      flex: 1;
      width: 100%;
      padding: 0 4px;
    }
    .switch {
      align-self: center;
    }
  }
</style>
