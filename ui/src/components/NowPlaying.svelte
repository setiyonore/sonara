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

  const pick = (panel: "lyrics" | "queue") => (app.panel = app.panel === panel ? "none" : panel);

  function sleep(minutes: number | null) {
    sleeping = false;
    void run(api.setSleep(minutes));
  }
</script>

{#if track}
  <div class="now dark {app.panel}" role="dialog" aria-modal="true" aria-label={t("playingNow")}
    transition:fly={{ y: 500, duration: app.settings?.reduceMotion ? 0 : 420, opacity: 0 }}>
    <Scene src={track.artwork} full />

    <header>
      <div class="glass"><button class="icon" aria-label={t("close")} onclick={back}><ChevronDown size={24} /></button></div>
      <div class="glass">
        <button class={["icon", { lens: app.player.sleep !== null }]} aria-expanded={sleeping}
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
        <div class="controls glass">
          <div class="meta">
            <div class="names">
              <h1 class="ellipsis">{track.title}</h1>
              <p class="ellipsis">
                {#each track.artists as artist, i}{i ? ", " : ""}{#if artist.id}<button class="link"
                      onclick={() => openArtist(artist.id!, artist.name)}>{artist.name}</button>{:else}{artist.name}{/if}{/each}
              </p>
            </div>
            <button class={["icon", { lens: app.player.liked }]} aria-pressed={app.player.liked}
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
        <div class="panel">
          {#if app.panel === "lyrics"}<LyricsView {track} />{:else}<QueueView />{/if}
        </div>
      {/if}
    </div>

    <div class="switch glass" role="group">
      <button class={{ lens: app.panel === "lyrics" }} aria-pressed={app.panel === "lyrics"} onclick={() => pick("lyrics")}>
        <MessageSquareText size={18} />{t("lyrics")}</button>
      <button class={{ lens: app.panel === "queue" }} aria-pressed={app.panel === "queue"} onclick={() => pick("queue")}>
        <ListMusic size={18} />{t("queue")}</button>
    </div>
  </div>
{/if}

<style>
  .now {
    /* Layar ini selalu gelap karena berdiri di atas sampul. */
    --veil: radial-gradient(120% 100% at 50% 0%, rgb(255 255 255 / 0.03), rgb(4 6 14 / 0.42));
    --side: min(500px, 100vh - 316px);
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 12px;
    color: var(--text);
    padding: calc(18px + var(--safe-top)) 24px calc(18px + var(--safe-bottom));
  }
  header {
    display: flex;
    justify-content: space-between;
    z-index: 3;
  }
  header > div {
    display: flex;
    padding: 5px;
    border-radius: 99px;
  }
  .choices {
    position: absolute;
    top: 58px;
    right: 0;
    min-width: 208px;
    padding: 7px;
    border-radius: 26px;
    --glass-bg: var(--glass-menu-bg);
    display: grid;
  }
  .choices button {
    padding: 11px 15px;
    text-align: left;
    border-radius: 18px;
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
    gap: clamp(28px, 5vw, 72px);
    padding: 0 clamp(0px, 3vw, 40px);
  }
  .deck {
    width: max(340px, var(--side));
    max-width: 100%;
    min-width: 0;
    flex: none;
    align-self: center;
  }
  .cover {
    height: min(max(340px, var(--side)), 100vh - 316px);
    display: grid;
    align-items: center;
    overflow: hidden;
    --cover-radius: 0;
    border-radius: 42px;
    box-shadow:
      0 36px 90px rgb(0 2 12 / 0.56),
      0 0 0 1px rgb(255 255 255 / 0.16);
    transition: transform 0.6s var(--spring), box-shadow 0.5s var(--ease);
  }
  .rest {
    transform: scale(0.965);
    box-shadow:
      0 22px 54px rgb(0 2 12 / 0.42),
      0 0 0 1px rgb(255 255 255 / 0.12);
  }
  .controls {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    gap: 12px;
    margin: -112px 20px 0;
    padding: 20px 22px 16px;
    border-radius: 36px;
    --glass-bg:
      linear-gradient(180deg, rgb(255 255 255 / 0.22) 0%, rgb(255 255 255 / 0.04) 30%, rgb(0 0 0 / 0.28) 100%),
      rgb(10 14 20 / 0.2);
    --glass-blur: blur(14px) saturate(2.2) contrast(1.08) brightness(1.1);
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
    font-size: 26px;
    line-height: 1.2;
    letter-spacing: -0.01em;
  }
  .meta .icon {
    width: 46px;
    height: 46px;
  }
  .link:hover {
    text-decoration: underline;
  }
  .panel {
    flex: 1 1 0;
    max-width: 720px;
    min-width: 0;
    min-height: 0;
  }
  .switch {
    align-self: flex-end;
    display: flex;
    padding: 5px;
    border-radius: 27px;
  }
  .switch button {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 44px;
    padding: 0 20px;
    border-radius: 22px;
    font-weight: 650;
  }
  @media (max-width: 820px) {
    .now {
      padding: calc(14px + var(--safe-top)) 12px calc(14px + var(--safe-bottom));
    }
    .stage {
      flex-direction: column-reverse;
      justify-content: flex-start;
      gap: 10px;
      padding: 0;
    }
    .deck {
      width: 100%;
    }
    .cover {
      position: absolute;
      inset: 0 0 auto;
      z-index: -1;
      height: 76%;
      border-radius: 0;
      box-shadow: none;
      transform: none;
      --fade: linear-gradient(#000 72%, transparent);
      mask-image: var(--fade);
      -webkit-mask-image: var(--fade);
    }
    .cover > :global(*) {
      height: 100%;
      width: 100%;
      aspect-ratio: auto;
      box-shadow: none;
    }
    .lyrics .cover,
    .queue .cover {
      display: none;
    }
    .controls {
      margin: 0;
      gap: 12px;
      padding: 18px 18px 14px;
      border-radius: 34px;
    }
    .names h1 {
      font-size: clamp(20px, 5.5vw, 24px);
    }
    .volume {
      display: none;
    }
    .panel {
      width: 100%;
      padding: 0 8px;
    }
    .switch {
      align-self: center;
    }
  }
</style>
