<script lang="ts">
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import Heart from "@lucide/svelte/icons/heart";
  import ListMusic from "@lucide/svelte/icons/list-music";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Maximize2 from "@lucide/svelte/icons/maximize-2";
  import MessageSquareText from "@lucide/svelte/icons/message-square-text";
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import SkipForward from "@lucide/svelte/icons/skip-forward";
  import { api, artistLine } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, expand, livePosition, run, toggleLike } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";
  import Seek from "./Seek.svelte";
  import Transport from "./Transport.svelte";
  import Volume from "./Volume.svelte";

  const track = $derived(app.player.current?.track);
  let miniNow = $state(0);
  const progress = $derived(app.progress.duration ? Math.min(1, miniNow / app.progress.duration) : 0);

  // Gestur geser kiri/kanan pada mini player ponsel untuk lewati/kembali lagu.
  let dragX = $state(0);
  let dragging = $state(false);
  let touchStart: { x: number; y: number; locked: "h" | "v" | null } | null = null;
  let suppressClick = false;

  $effect(() => {
    void [app.progress, app.player.playing, app.player.busy];
    miniNow = livePosition();
    if (!app.player.playing || app.player.busy) return;
    const timer = setInterval(() => (miniNow = livePosition()), 500);
    return () => clearInterval(timer);
  });

  function open(panel: "lyrics" | "queue") {
    app.panel = panel;
    expand();
  }

  function onTouchStart(event: TouchEvent) {
    if (innerWidth > 820 || event.touches.length !== 1) return;
    const touch = event.touches[0];
    touchStart = { x: touch.clientX, y: touch.clientY, locked: null };
    suppressClick = false;
  }

  function onTouchMove(event: TouchEvent) {
    if (!touchStart || event.touches.length !== 1) return;
    const touch = event.touches[0];
    const dx = touch.clientX - touchStart.x;
    const dy = touch.clientY - touchStart.y;
    if (!touchStart.locked && (Math.abs(dx) > 10 || Math.abs(dy) > 10)) {
      touchStart.locked = Math.abs(dx) > Math.abs(dy) * 1.25 ? "h" : "v";
    }
    if (touchStart.locked === "h") {
      dragging = true;
      suppressClick = true;
      dragX = Math.max(-72, Math.min(72, dx * 0.5));
    }
  }

  function onTouchEnd() {
    if (!touchStart) return;
    const moved = dragX;
    touchStart = null;
    dragging = false;
    dragX = 0;
    if (moved < -28) void run(api.skip());
    else if (moved > 28) void run(api.previous());
  }

  function openExpanded() {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    expand();
  }
</script>

{#if track}
  <div
    class={["bar glass", { dragging }]}
    role="region"
    aria-label={t("playingNow")}
    ontouchstart={onTouchStart}
    ontouchmove={onTouchMove}
    ontouchend={onTouchEnd}
    ontouchcancel={onTouchEnd}
  >
    <div class="left" style:transform={dragX ? `translateX(${dragX}px)` : undefined}>
      <button class="now" onclick={openExpanded} title={t("playingNow")}>
        <span class="art">
          <Cover src={track.artwork} eager />
          <span class="peek" aria-hidden="true"><ChevronUp size={18} /></span>
        </span>
        <span class="text">
          <span class="ellipsis title">{track.title}</span>
          <span class="ellipsis dim sub">{artistLine(track)}</span>
        </span>
      </button>
      <button
        class={["icon like wide", { on: app.player.liked }]}
        aria-pressed={app.player.liked}
        aria-label={app.player.liked ? t("unlike") : t("like")}
        title={app.player.liked ? t("unlike") : t("like")}
        onclick={() => toggleLike(track)}
      ><Heart size={18} fill={app.player.liked ? "currentColor" : "none"} /></button>
    </div>

    <div class="center wide">
      <Transport size="bar" />
      <div class="seek-wrap"><Seek times="beside" slim /></div>
    </div>

    <div class="right wide">
      <button class="icon util" aria-label={t("lyrics")} title={t("lyrics")} onclick={() => open("lyrics")}>
        <MessageSquareText size={18} /></button>
      <button class="icon util" aria-label={t("queue")} title={t("queue")} onclick={() => open("queue")}>
        <ListMusic size={18} /></button>
      <div class="vol"><Volume compact /></div>
      <button class="icon util" aria-label={t("playingNow")} title={t("playingNow")} onclick={expand}>
        <Maximize2 size={17} /></button>
    </div>

    <div class="mini">
      <button class="icon play-pill" aria-label={app.player.playing ? t("pause") : t("play")} onclick={() => run(api.toggle())}>
        {#if app.player.busy && app.player.playing}<LoaderCircle size={20} class="spin" />
        {:else if app.player.playing}<Pause size={20} fill="currentColor" strokeWidth={1} />
        {:else}<Play size={20} fill="currentColor" />{/if}
      </button>
      <button class="icon" aria-label={t("next")} onclick={() => run(api.skip())}>
        <SkipForward size={20} fill="currentColor" /></button>
    </div>

    <span class="mini-line" style:--p={progress} aria-hidden="true"></span>
  </div>
{/if}

<style>
  .bar {
    display: grid;
    grid-template-columns: minmax(200px, 1fr) minmax(300px, 520px) minmax(200px, 1fr);
    align-items: center;
    gap: 18px;
    width: 100%;
    max-width: 1120px;
    height: 82px;
    margin: 0 auto;
    padding: 10px 16px 10px 12px;
    border-radius: 24px;
    transition: transform 0.28s var(--spring), box-shadow 0.25s var(--ease);
  }
  .left {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    transition: transform 0.26s var(--spring);
  }
  .dragging .left {
    transition: none;
  }
  .now {
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    min-width: 0;
    flex: 0 1 auto;
    padding: 4px 6px 4px 2px;
    border-radius: 14px;
    transition: background 0.16s var(--ease), transform 0.22s var(--spring);
  }
  .now:hover {
    background: var(--hover);
  }
  .now:active {
    transform: scale(0.98);
  }
  .art {
    position: relative;
    width: 54px;
    flex: none;
    --cover-radius: 12px;
    border-radius: 12px;
  }
  .peek {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: 12px;
    background: rgb(0 0 0 / 0.48);
    color: #fff;
    opacity: 0;
    transition: opacity 0.16s var(--ease);
  }
  .now:hover .peek {
    opacity: 1;
  }
  .text {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
  }
  .title {
    font-size: 14.5px;
    font-weight: 650;
    line-height: 1.25;
  }
  .sub {
    font-size: 13px;
    line-height: 1.25;
  }
  .like {
    width: 34px;
    height: 34px;
    color: var(--dim);
  }
  .like:hover,
  .like.on {
    color: var(--accent-text);
  }
  .center {
    display: grid;
    gap: 4px;
    justify-items: center;
    width: 100%;
    min-width: 0;
  }
  .seek-wrap {
    width: 100%;
  }
  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
    min-width: 0;
  }
  .util {
    width: 34px;
    height: 34px;
    color: var(--dim);
  }
  .util:hover {
    color: var(--text);
  }
  .vol {
    width: 112px;
    margin: 0 4px;
  }
  .mini,
  .mini-line {
    display: none;
  }
  @media (max-width: 1080px) {
    .bar {
      grid-template-columns: minmax(160px, 1fr) minmax(260px, 440px) minmax(150px, 1fr);
      gap: 12px;
    }
    .vol {
      width: 92px;
    }
  }
  @media (max-width: 940px) {
    .bar {
      grid-template-columns: minmax(150px, 1fr) minmax(240px, 400px) auto;
    }
    .vol {
      display: none;
    }
  }
  @media (max-width: 820px) {
    .bar {
      display: flex;
      justify-content: space-between;
      gap: 8px;
      height: 62px;
      padding: 0 8px 0 8px;
      border-radius: 20px;
      overflow: hidden;
    }
    .wide {
      display: none;
    }
    .left {
      flex: 1;
      min-width: 0;
    }
    .now {
      flex: 1;
      padding: 2px 4px;
      gap: 10px;
    }
    .now:hover {
      background: none;
    }
    .peek {
      display: none;
    }
    .art {
      width: 44px;
      --cover-radius: 11px;
      border-radius: 11px;
    }
    .mini {
      display: flex;
      align-items: center;
      gap: 2px;
    }
    .play-pill {
      background: var(--accent-soft);
      color: var(--accent-text);
      width: 38px;
      height: 38px;
    }
    .mini-line {
      display: block;
      position: absolute;
      inset: auto 16px 0;
      height: 2.5px;
      border-radius: 99px;
      background: linear-gradient(
        to right,
        var(--accent-text) calc(var(--p, 0) * 100%),
        var(--line) calc(var(--p, 0) * 100%)
      );
      pointer-events: none;
    }
  }
</style>
