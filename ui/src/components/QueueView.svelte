<script lang="ts">
  import GripVertical from "@lucide/svelte/icons/grip-vertical";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Radio from "@lucide/svelte/icons/radio";
  import X from "@lucide/svelte/icons/x";
  import { api, artistLine } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, run, startRadio } from "../lib/store.svelte";
  import Cover from "./Cover.svelte";

  const current = $derived(app.player.current?.track);
  const upcoming = $derived(app.queue.entries.slice(app.queue.position + 1));
  let list = $state<HTMLElement>();
  let drag = $state<{ uid: number; from: number; to: number } | null>(null);

  function begin(event: PointerEvent, uid: number, from: number) {
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    drag = { uid, from, to: from };
  }

  function move(event: PointerEvent) {
    if (!drag || !list) return;
    const rows = [...list.children] as HTMLElement[];
    const over = rows.findIndex((r) => event.clientY < r.getBoundingClientRect().bottom);
    drag.to = over < 0 ? rows.length - 1 : over;
  }

  function drop() {
    if (drag && drag.to !== drag.from) {
      void run(api.queueMove(drag.uid, app.queue.position + 1 + drag.to));
    }
    drag = null;
  }

  function nudge(event: KeyboardEvent, uid: number, i: number) {
    const to = event.key === "ArrowUp" ? i - 1 : event.key === "ArrowDown" ? i + 1 : -1;
    if (to < 0 || to >= upcoming.length) return;
    event.preventDefault();
    event.stopPropagation();
    void run(api.queueMove(uid, app.queue.position + 1 + to));
  }
</script>

<div class="queue">
  <header>
    <h2>{t("upNext")}</h2>
    <div class="head-actions">
      {#if current && current.source === "youtube"}
        <button class="btn" disabled={app.radioBusy} onclick={() => startRadio(current)}>
          {#if app.radioBusy}<LoaderCircle size={15} class="spin" />{t("radioLoading")}{:else}<Radio size={15} />{t("radioButton")}{/if}
        </button>
      {/if}
      {#if upcoming.length}<button class="btn" onclick={() => run(api.queueClear())}>{t("clearQueue")}</button>{/if}
    </div>
  </header>
  <div class="scroll">
    <div bind:this={list}>
      {#each upcoming as entry, i (entry.uid)}
        <div class={["row", { lifted: drag?.uid === entry.uid, before: drag && drag.to === i && drag.to < drag.from, after: drag && drag.to === i && drag.to > drag.from }]}>
          <button class="main" onclick={() => run(api.queueJump(entry.uid))}>
            <span class="art"><Cover src={entry.track.artwork} /></span>
            <span class="text">
              <span class="ellipsis">{entry.track.title}</span>
              <span class="ellipsis sub">{artistLine(entry.track)}</span>
            </span>
          </button>
          <button class="icon" aria-label="{t('delete')}: {entry.track.title}" onclick={() => run(api.queueRemove(entry.uid))}>
            <X size={17} /></button>
          <button class="icon grip" aria-label="↑ ↓ {entry.track.title}" onpointerdown={(e) => begin(e, entry.uid, i)}
            onpointermove={move} onpointerup={drop} onpointercancel={() => (drag = null)}
            onkeydown={(e) => nudge(e, entry.uid, i)}><GripVertical size={17} /></button>
        </div>
      {:else}
        <div class="none-box">
          <p class="none">{t("queueEmpty")}</p>
          {#if current && current.source === "youtube"}
            <button class="btn" disabled={app.radioBusy} onclick={() => startRadio(current)}>
              {#if app.radioBusy}<LoaderCircle size={16} class="spin" />{t("radioLoading")}{:else}<Radio size={16} />{t("startRadio")}{/if}
            </button>
          {/if}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .queue {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    min-height: 42px;
    padding: 0 6px 8px;
  }
  .head-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .none-box {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding: 8px 6px;
  }
  .btn {
    min-height: 34px;
    padding: 0 14px;
    font-size: 14px;
  }
  .scroll {
    overflow-y: auto;
    flex: 1;
    scrollbar-width: none;
  }
  .row {
    display: flex;
    align-items: center;
    border-radius: 16px;
    position: relative;
  }
  .row:hover {
    background: rgb(255 255 255 / 0.08);
  }
  .lifted {
    opacity: 0.45;
  }
  .before::before,
  .after::after {
    content: "";
    position: absolute;
    inset-inline: 4px;
    height: 2px;
    border-radius: 2px;
    background: #fff;
  }
  .before::before {
    top: -1px;
  }
  .after::after {
    bottom: -1px;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    gap: 12px;
    align-items: center;
    text-align: left;
    padding: 6px;
    border-radius: 16px;
    font-weight: 550;
  }
  .art {
    width: 44px;
    --cover-radius: 12px;
  }
  .text {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
  }
  .sub,
  .none {
    color: rgb(255 255 255 / 0.8);
    font-size: 13.5px;
    font-weight: 450;
  }
  .icon {
    width: 34px;
    color: rgb(255 255 255 / 0.8);
  }
  .grip {
    cursor: grab;
    touch-action: none;
  }
</style>
