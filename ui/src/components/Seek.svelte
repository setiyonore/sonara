<script lang="ts">
  import { clock } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, livePosition, seek } from "../lib/store.svelte";

  let { times = "below", slim = false }: { times?: "below" | "beside"; slim?: boolean } = $props();

  let now = $state(0);
  let dragging = $state<number | null>(null);
  let remaining = $state(false);
  const duration = $derived(app.progress.duration);
  const shown = $derived(dragging ?? Math.min(now, duration || now));

  $effect(() => {
    // Dibaca supaya penghitung mulai ulang saat keadaan pemutar berubah.
    void [app.progress, app.player.playing, app.player.busy];
    now = livePosition();
    if (!app.player.playing || app.player.busy) return;
    const timer = setInterval(() => (now = livePosition()), 250);
    return () => clearInterval(timer);
  });

  function commit() {
    if (dragging === null) return;
    now = dragging;
    seek(dragging);
    dragging = null;
  }
</script>

<div class={["seek", times, { slim }]}>
  <span class="num">{clock(shown)}</span>
  <input
    class={{ slim }}
    type="range"
    min="0"
    max={duration || 1}
    step="0.1"
    value={shown}
    disabled={!duration}
    style:--p={duration ? shown / duration : 0}
    aria-label={t("position")}
    aria-valuetext={clock(shown)}
    oninput={(e) => (dragging = e.currentTarget.valueAsNumber)}
    onchange={commit}
  />
  <button
    type="button"
    class="num end"
    onclick={() => (remaining = !remaining)}
    aria-label={t("position")}
  >{duration ? (remaining ? `-${clock(duration - shown)}` : clock(duration)) : "0:00"}</button>
</div>

<style>
  .seek {
    display: grid;
    align-items: center;
    font-size: 12px;
    color: var(--seek-dim, var(--dim));
  }
  .end {
    color: inherit;
    font-size: inherit;
    justify-self: end;
    transition: color 0.14s;
  }
  .end:hover {
    color: var(--text);
  }
  .beside {
    grid-template-columns: 38px 1fr 42px;
    gap: 10px;
  }
  .beside .end {
    text-align: right;
  }
  .below {
    grid-template-columns: 1fr 1fr;
  }
  .below input {
    grid-row: 1;
    grid-column: 1 / -1;
  }
  .below .end {
    text-align: right;
  }
</style>
