<script lang="ts">
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import { artistLine, clock, type Track, trackKey } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";

  let {
    track,
    onplay,
    index,
    playlist,
  }: { track: Track; onplay: () => void; index?: number; playlist?: number } = $props();

  const active = $derived(
    !!app.player.current && trackKey(app.player.current.track) === trackKey(track),
  );

  function openMenu(event: MouseEvent) {
    event.preventDefault();
    event.stopPropagation();
    app.menu = { track, x: event.clientX, y: event.clientY, playlist };
  }
</script>

<div class={["row", { active, lens: active }]} role="group" oncontextmenu={openMenu}>
  <button class="main" onclick={onplay} aria-label="{t('play')} {track.title}">
    {#if index !== undefined}
      <span class="index num">
        {#if active}<span class={["bars", { still: !app.player.playing }]}><i></i><i></i><i></i></span>{:else}{index}{/if}
      </span>
    {:else}
      <span class="art">
        <Cover src={track.artwork} />
        {#if active}
          <span class="over"><span class={["bars", { still: !app.player.playing }]}><i></i><i></i><i></i></span></span>
        {/if}
      </span>
    {/if}
    <span class="text">
      <span class="title">
        <span class="ellipsis">{track.title}</span>
        {#if track.explicit}<abbr title={t("explicit")}>E</abbr>{/if}
      </span>
      <span class="dim ellipsis sub">{artistLine(track)}</span>
    </span>
    {#if track.durationMs}<span class="dim num time">{clock(track.durationMs / 1000)}</span>{/if}
  </button>
  <button class="icon" onclick={openMenu} aria-label="{t('more')}: {track.title}"><Ellipsis size={19} /></button>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    border-radius: 18px;
    padding-right: 4px;
    content-visibility: auto;
    contain-intrinsic-height: 60px;
    transition: background 0.12s;
  }
  .row:not(.active):hover {
    background: var(--hover);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 7px 8px;
    text-align: left;
    border-radius: 18px;
  }
  .art {
    position: relative;
    width: 48px;
    --cover-radius: 13px;
  }
  .over {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 0.5);
    border-radius: 13px;
    color: #fff;
  }
  .index {
    width: 26px;
    display: grid;
    place-items: center;
    color: var(--dim);
    min-height: 40px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  .title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-weight: 550;
  }
  .sub {
    font-size: 13.5px;
  }
  .time {
    font-size: 13.5px;
  }
  abbr {
    flex: none;
    font-size: 9.5px;
    font-weight: 750;
    line-height: 1;
    padding: 3px 4px;
    border-radius: 3px;
    background: var(--line);
    color: var(--dim);
    text-decoration: none;
  }
  .bars {
    display: flex;
    align-items: end;
    gap: 2px;
    height: 15px;
    color: inherit;
  }
  .active .index {
    color: var(--text);
  }
  .bars i {
    width: 3px;
    height: 100%;
    border-radius: 2px;
    background: currentColor;
    transform-origin: bottom;
    animation: bounce 0.9s ease-in-out infinite alternate;
  }
  .bars i:nth-child(2) {
    animation-delay: -0.5s;
  }
  .bars i:nth-child(3) {
    animation-delay: -0.25s;
  }
  .still i {
    animation-play-state: paused;
  }
  @keyframes bounce {
    from {
      transform: scaleY(0.25);
    }
    to {
      transform: scaleY(1);
    }
  }
</style>
