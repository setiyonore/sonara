<script lang="ts">
  import Volume1 from "@lucide/svelte/icons/volume-1";
  import Volume2 from "@lucide/svelte/icons/volume-2";
  import VolumeX from "@lucide/svelte/icons/volume-x";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app } from "../lib/store.svelte";

  let { compact = false }: { compact?: boolean } = $props();

  const volume = $derived(app.settings?.volume ?? 1);
  let saved = 0.8;

  function set(value: number) {
    if (value > 0) saved = value;
    if (app.settings) app.settings.volume = value;
    void api.setVolume(value);
  }

  function toggleMute() {
    if (volume > 0) {
      saved = volume;
      set(0);
    } else {
      set(saved || 0.8);
    }
  }
</script>

<div class={["volume", { compact }]}>
  <button class="mute" type="button" aria-label={t("volume")} title={t("volume")} onclick={toggleMute}>
    {#if volume <= 0.001}<VolumeX size={18} />
    {:else if volume < 0.5}<Volume1 size={18} />
    {:else}<Volume2 size={18} />{/if}
  </button>
  <input
    class={{ slim: compact }}
    type="range"
    min="0"
    max="1"
    step="0.01"
    value={volume}
    style:--p={volume}
    aria-label={t("volume")}
    oninput={(e) => set(e.currentTarget.valueAsNumber)}
  />
  {#if !compact}<Volume2 size={17} />{/if}
</div>

<style>
  .volume {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 10px;
    color: var(--seek-dim, var(--dim));
  }
  .compact {
    grid-template-columns: auto 1fr;
    gap: 6px;
  }
  .mute {
    display: inline-grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    color: inherit;
    transition: color 0.14s, background 0.15s, transform 0.22s var(--spring);
  }
  .mute:hover {
    color: var(--text);
    background: var(--hover);
  }
  .mute:active {
    transform: scale(0.9);
  }
</style>
