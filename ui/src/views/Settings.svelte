<script lang="ts">
  import Download from "@lucide/svelte/icons/download";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Folder from "@lucide/svelte/icons/folder";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import X from "@lucide/svelte/icons/x";
  import { api, formatBytes } from "../lib/api";
  import { type Key, t } from "../lib/i18n.svelte";
  import PageTitle from "../components/PageTitle.svelte";
  import { ACCENTS, app, checkUpdates, installUpdate, openExternal, refreshLibrary, restartApp, run, toast, updateSettings } from "../lib/store.svelte";

  const s = $derived(app.settings!);
  const u = $derived(app.update);
  const updatePct = $derived(u.total && u.total > 0 ? Math.min(100, Math.round((u.downloaded / u.total) * 100)) : null);
  const bands = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
  const eqPresets: { id: string; label: Key; gains: number[] }[] = [
    { id: "flat", label: "eqFlat", gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
    { id: "bass", label: "eqBass", gains: [6, 5, 4, 2, 0, 0, 0, 0, 1, 1] },
    { id: "pop", label: "eqPop", gains: [-1, 2, 4, 4, 2, 0, -1, 1, 2, 3] },
    { id: "rock", label: "eqRock", gains: [4, 3, 1, -1, -2, 0, 2, 4, 5, 4] },
    { id: "jazz", label: "eqJazz", gains: [3, 2, 1, 2, -1, -1, 0, 2, 3, 4] },
    { id: "classical", label: "eqClassical", gains: [4, 3, 2, 0, -2, -2, 0, 3, 4, 5] },
    { id: "vocal", label: "eqVocal", gains: [-2, -2, -1, 1, 4, 5, 4, 2, 0, -1] },
    { id: "acoustic", label: "eqAcoustic", gains: [3, 2, 1, 1, 2, 1, 2, 3, 2, 1] },
    { id: "electronic", label: "eqElectronic", gains: [5, 4, 1, 0, -2, 1, 2, 3, 4, 5] },
    { id: "night", label: "eqLateNight", gains: [-3, -2, 0, 2, 2, 1, 0, -1, -2, -3] },
  ];
  const activePreset = $derived(
    eqPresets.find((p) => p.gains.every((g, i) => Math.round(s.eqGains[i] ?? 0) === g))?.id ?? "custom",
  );
  const themes: ["system" | "dark" | "light", Key][] = [
    ["system", "themeSystem"],
    ["dark", "themeDark"],
    ["light", "themeLight"],
  ];

  function setBand(i: number, value: number) {
    updateSettings({ eqGains: s.eqGains.map((g, j) => (j === i ? value : g)) });
  }

  async function addFolder() {
    const dir = await run(api.pickFolder());
    if (dir && !s.musicDirs.includes(dir)) updateSettings({ musicDirs: [...s.musicDirs, dir] });
  }

  async function clearHistory() {
    if ((await run(api.clearHistory().then(() => true))) === undefined) return;
    await refreshLibrary();
    toast(t("historyCleared"));
  }
</script>

{#snippet toggle(label: Key, hint: Key | null, on: boolean, change: (v: boolean) => void)}
  <label class="row">
    <span>{t(label)}{#if hint}<small class="dim">{t(hint)}</small>{/if}</span>
    <input type="checkbox" role="switch" checked={on} onchange={(e) => change(e.currentTarget.checked)} />
  </label>
{/snippet}

<div class="page">
  <PageTitle title={t("settings")} gear={false} />

  <h2>{t("appearance")}</h2>
  <div class="group pane">
    <div class="row">
      <span>{t("theme")}</span>
      <div class="segments" role="group" aria-label={t("theme")}>
        {#each themes as [value, label]}
          <button class={{ lens: s.theme === value }} aria-pressed={s.theme === value} onclick={() => updateSettings({ theme: value })}>{t(label)}</button>
        {/each}
      </div>
    </div>
    <div class="row">
      <span>{t("accent")}</span>
      <div class="swatches" role="group" aria-label={t("accent")}>
        {#each Object.entries(ACCENTS) as [name, color]}
          <button style:background={color} class={{ on: s.accent === name }} aria-pressed={s.accent === name} aria-label={name}
            onclick={() => updateSettings({ accent: name })}></button>
        {/each}
      </div>
    </div>
    {@render toggle("glass", "glassHint", s.glass, (glass) => updateSettings({ glass }))}
    {@render toggle("reduceMotion", null, s.reduceMotion, (reduceMotion) => updateSettings({ reduceMotion }))}
    <div class="row">
      <span>{t("language")}</span>
      <div class="segments" role="group" aria-label={t("language")}>
        <button class={{ lens: s.language === "id" }} aria-pressed={s.language === "id"} onclick={() => updateSettings({ language: "id" })}>Indonesia</button>
        <button class={{ lens: s.language === "en" }} aria-pressed={s.language === "en"} onclick={() => updateSettings({ language: "en" })}>English</button>
      </div>
    </div>
  </div>

  <h2>{t("playback")}</h2>
  <div class="group pane">
    <label class="row">
      <span>{t("crossfade")}<small class="dim">{t("crossfadeHint")}</small></span>
      <span class="slider">
        <input type="range" min="0" max="12" step="1" value={s.crossfade} style:--p={s.crossfade / 12}
          oninput={(e) => updateSettings({ crossfade: e.currentTarget.valueAsNumber })} />
        <span class="num">{t("seconds", { n: s.crossfade })}</span>
      </span>
    </label>
    {@render toggle("normalize", null, s.normalize, (normalize) => updateSettings({ normalize }))}
    {#if app.info.online}{@render toggle("autoplay", "autoplayHint", s.autoplay, (autoplay) => updateSettings({ autoplay }))}{/if}
    {@render toggle("equalizer", null, s.eqEnabled, (eqEnabled) => updateSettings({ eqEnabled }))}
    {#if s.eqEnabled}
      <div class="presets-bar" role="group" aria-label={t("eqPresets")}>
        {#each eqPresets as preset (preset.id)}
          <button
            class={["preset", { lens: activePreset === preset.id, active: activePreset === preset.id }]}
            aria-pressed={activePreset === preset.id}
            onclick={() => updateSettings({ eqGains: [...preset.gains] })}
          >{t(preset.label)}</button>
        {/each}
        {#if activePreset === "custom"}
          <span class="preset lens active custom-tag">{t("eqCustom")}</span>
        {/if}
      </div>
      <div class="eq">
        {#each bands as band, i}
          <label>
            <span class="num">{s.eqGains[i] > 0 ? "+" : ""}{s.eqGains[i]}</span>
            <span class="well"><input type="range" min="-12" max="12" step="1" value={s.eqGains[i]} aria-label="{band} Hz"
              style:--p={(s.eqGains[i] + 12) / 24} oninput={(e) => setBand(i, e.currentTarget.valueAsNumber)} /></span>
            <span class="dim">{band}</span>
          </label>
        {/each}
      </div>
      <div class="row end">
        <button class="btn" disabled={activePreset === "flat"} onclick={() => updateSettings({ eqGains: Array(10).fill(0) })}>{t("resetEq")}</button>
      </div>
    {/if}
  </div>

  {#if !app.info.mobile}
    <h2>{t("folders")}</h2>
    <div class="group pane">
      {#each s.musicDirs as dir (dir)}
        <div class="row">
          <span class="ellipsis"><Folder size={16} /> {dir}</span>
          <button class="icon" aria-label="{t('delete')}: {dir}"
            onclick={() => updateSettings({ musicDirs: s.musicDirs.filter((d) => d !== dir) })}><X size={17} /></button>
        </div>
      {/each}
      <div class="row"><small class="dim">{t("foldersHint")}</small><button class="btn" onclick={addFolder}>{t("addFolder")}</button></div>
    </div>
  {/if}

  <h2>{t("privacy")}</h2>
  <div class="group pane"><div class="row"><span>{t("clearHistory")}</span><button class="btn" onclick={clearHistory}>{t("delete")}</button></div></div>

  <h2>{t("updates")}</h2>
  <div class="group pane">
    {@render toggle("autoUpdate", "autoUpdateHint", s.checkUpdates, (checkUpdates) => updateSettings({ checkUpdates }))}
    <div class="row">
      <span>
        {t("currentVersion")}: <b class="num">v{app.info.version}</b>
        {#if u.status === "upToDate"}<small class="dim">{t("upToDate")}</small>
        {:else if u.status === "available" && u.info}<small class="accent-note">{t("updateAvailable")}: v{u.info.version}</small>
        {:else if u.status === "downloading"}<small class="dim">{t("updateDownloading")}{#if updatePct !== null} {updatePct}%{/if}{#if u.downloaded > 0} ({formatBytes(u.downloaded)}{#if u.total} / {formatBytes(u.total)}{/if}){/if}</small>
        {:else if u.status === "installing"}<small class="dim">{t("updateInstalling")}</small>
        {:else if u.status === "restart"}<small class="accent-note">{t("updateReadyRestart")}</small>
        {:else if u.status === "installer"}<small class="dim">{t("updateInstallerOpened")}</small>
        {:else if u.status === "downloaded"}<small class="dim">{t("updateDownloadedTo", { p: u.path ?? "" })}</small>
        {:else if u.status === "error" && u.error}<small class="dim">{u.error}</small>{/if}
      </span>
      <div class="update-actions">
        {#if u.status === "restart"}
          <button class="btn primary" onclick={restartApp}><RotateCw size={16} />{t("restartNow")}</button>
        {:else if u.info && (u.status === "available" || u.status === "error")}
          <button class="btn primary" onclick={installUpdate}>
            <Download size={16} />{u.info.mode === "browser" ? t("updateDownload") : t("updateNow")}
          </button>
          <button class="icon" aria-label={t("openRelease")} title={t("openRelease")} onclick={() => openExternal(u.info!.releaseUrl)}>
            <ExternalLink size={17} />
          </button>
        {:else}
          <button class="btn" onclick={() => checkUpdates(false)} disabled={u.status === "checking" || u.status === "downloading" || u.status === "installing"}>
            {#if u.status === "checking" || u.status === "downloading" || u.status === "installing"}
              <LoaderCircle size={16} class="spin" />{t("checkingUpdates")}
            {:else}
              <RefreshCw size={16} />{t("checkUpdates")}
            {/if}
          </button>
        {/if}
      </div>
    </div>
    {#if u.status === "downloading" || u.status === "installing"}
      <div class="row progress-row">
        <div class="meter"><span class="fill" style:width="{updatePct ?? 35}%"></span></div>
      </div>
    {/if}
  </div>

  <h2>{t("about")}</h2>
  <p class="dim about">{t("aboutText", { v: app.info.version })}</p>
</div>

<style>
  .page {
    max-width: 780px;
  }
  h2 {
    margin: 30px 0 12px 8px;
    font-size: 17px;
  }
  .group {
    border-radius: 28px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 18px;
    padding: 12px 20px;
    min-height: 60px;
  }
  label.row {
    flex-wrap: nowrap;
  }
  .row + :global(.row),
  .eq {
    border-top: 1px solid var(--line);
  }
  .end {
    justify-content: flex-end;
  }
  small {
    display: block;
    font-size: 13px;
  }
  .segments {
    display: flex;
    background: var(--hover);
    box-shadow: inset 0 1px 2px rgb(0 0 0 / 0.16), inset 0 0 0 0.75px var(--line);
    border-radius: 99px;
    padding: 3px;
  }
  .segments button {
    padding: 6px 15px;
    border-radius: 99px;
    font-weight: 600;
    font-size: 14px;
    transition: transform 0.24s var(--spring), background 0.18s var(--ease);
  }
  .segments button:active {
    transform: scale(0.95);
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .swatches button {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    box-shadow: inset 0 1.5px 1px rgb(255 255 255 / 0.55), 0 3px 10px rgb(0 0 0 / 0.22);
    transition: transform 0.24s var(--spring), box-shadow 0.2s var(--ease);
  }
  .swatches button:hover {
    transform: scale(1.1);
  }
  .swatches .on {
    box-shadow:
      inset 0 1.5px 1px rgb(255 255 255 / 0.65),
      inset 0 0 0 2.5px var(--text),
      0 0 0 2.5px var(--text);
  }
  [role="switch"] {
    appearance: none;
    -webkit-appearance: none;
    width: 54px;
    height: 31px;
    margin: 0;
    border-radius: 99px;
    background: var(--line);
    box-shadow: inset 0 1.5px 3px rgb(0 0 0 / 0.24), inset 0 0 0 0.75px rgb(255 255 255 / 0.14);
    position: relative;
    cursor: pointer;
    transition: background 0.24s var(--ease), box-shadow 0.24s var(--ease);
    flex: none;
  }
  [role="switch"]::before {
    content: "";
    position: absolute;
    inset: 3px auto 3px 3px;
    width: 28px;
    border-radius: 99px;
    background: var(--thumb-bg);
    box-shadow: var(--thumb-edge);
    transition: transform 0.3s var(--spring), width 0.2s var(--ease);
  }
  [role="switch"]:active::before {
    width: 33px;
  }
  [role="switch"]:checked {
    background: var(--accent);
    box-shadow:
      inset 0 1.5px 2px rgb(0 0 0 / 0.18),
      0 0 16px color-mix(in oklab, var(--accent) 44%, transparent);
  }
  [role="switch"]:checked::before {
    transform: translateX(20px);
  }
  [role="switch"]:checked:active::before {
    transform: translateX(15px);
  }
  .slider {
    display: grid;
    grid-template-columns: minmax(110px, 200px) 46px;
    gap: 12px;
    align-items: center;
    text-align: right;
  }
  .presets-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 14px 20px 6px;
    border-top: 1px solid var(--line);
  }
  .preset {
    display: inline-flex;
    align-items: center;
    min-height: 34px;
    padding: 0 14px;
    border-radius: 99px;
    font-size: 13.5px;
    font-weight: 600;
    color: var(--dim);
    background: var(--hover);
    box-shadow: inset 0 0 0 0.75px var(--line);
    transition: transform 0.24s var(--spring), background 0.16s var(--ease), color 0.16s var(--ease);
  }
  .preset:hover {
    color: var(--text);
    filter: brightness(1.06);
  }
  .preset:active {
    transform: scale(0.95);
  }
  .preset.active {
    color: var(--text);
    font-weight: 700;
    background: var(--lens);
    box-shadow: var(--lens-edge);
  }
  .custom-tag {
    cursor: default;
  }
  .eq {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    padding: 14px 12px 16px;
    font-size: 12.5px;
    text-align: center;
    border-top: 0;
  }
  .eq label {
    display: grid;
    justify-items: center;
    gap: 6px;
  }
  /* Bilah mendatar yang diputar: bekerja sama di WebKitGTK dan Chromium. */
  .well {
    width: 24px;
    height: 150px;
    display: grid;
    grid-template-columns: 24px;
    place-items: center;
  }
  .well input {
    width: 150px;
    rotate: -90deg;
  }
  .about {
    max-width: 62ch;
  }
  .accent-note {
    color: var(--accent-text);
    font-weight: 600;
  }
  .update-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .progress-row {
    min-height: 0;
    padding-top: 0;
    border-top: 0 !important;
  }
  .meter {
    width: 100%;
    height: 6px;
    border-radius: 99px;
    background: var(--line);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: var(--accent-text);
    transition: width 0.2s var(--ease);
  }
</style>
