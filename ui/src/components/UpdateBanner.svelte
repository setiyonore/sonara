<script lang="ts">
  import Download from "@lucide/svelte/icons/download";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import X from "@lucide/svelte/icons/x";
  import { fly } from "svelte/transition";
  import { formatBytes } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, dismissUpdate, installUpdate, openExternal, restartApp } from "../lib/store.svelte";

  const u = $derived(app.update);
  const visible = $derived(
    !!u.info &&
      !u.dismissed &&
      app.view.name !== "settings" &&
      (u.status === "available" ||
        u.status === "downloading" ||
        u.status === "installing" ||
        u.status === "restart" ||
        u.status === "installer" ||
        u.status === "downloaded" ||
        u.status === "error"),
  );
  const pct = $derived(u.total && u.total > 0 ? Math.min(100, Math.round((u.downloaded / u.total) * 100)) : null);
</script>

{#if visible && u.info}
  <aside
    class="banner glass"
    role="status"
    aria-live="polite"
    transition:fly={{ y: -24, duration: app.settings?.reduceMotion ? 0 : 280 }}
  >
    <div class="head">
      <span class="badge lens"><Sparkles size={16} /></span>
      <div class="title">
        <b>{t("updateAvailable")}</b>
        <span class="pill num">v{u.info.version}</span>
      </div>
      {#if u.status !== "downloading" && u.status !== "installing"}
        <button class="icon close" aria-label={t("updateLater")} onclick={dismissUpdate}><X size={16} /></button>
      {/if}
    </div>

    {#if u.status === "downloading" || u.status === "installing"}
      <p class="dim msg">
        {u.status === "installing" ? t("updateInstalling") : t("updateDownloading")}
        {#if pct !== null}<span class="num"> {pct}%</span>{/if}
      </p>
      <div class="meter" role="progressbar" aria-valuenow={pct ?? undefined} aria-valuemin={0} aria-valuemax={100}>
        <span class={["fill", { indeterminate: pct === null }]} style:width="{pct ?? 40}%"></span>
      </div>
      {#if u.downloaded > 0}
        <small class="dim num">
          {formatBytes(u.downloaded)}{#if u.total}{" / "}{formatBytes(u.total)}{/if}
        </small>
      {/if}
    {:else if u.status === "restart"}
      <p class="dim msg">{t("updateReadyRestart")}</p>
      <div class="actions">
        <button class="btn primary small" onclick={restartApp}><RotateCw size={15} />{t("restartNow")}</button>
        <button class="btn small" onclick={dismissUpdate}>{t("updateLater")}</button>
      </div>
    {:else if u.status === "installer" || u.status === "downloaded"}
      <p class="dim msg">
        {u.status === "installer" ? t("updateInstallerOpened") : t("updateDownloadedTo", { p: u.path ?? "" })}
      </p>
      <div class="actions">
        <button class="btn small" onclick={dismissUpdate}>{t("close")}</button>
      </div>
    {:else}
      {#if u.error}
        <p class="dim msg">{u.error}</p>
      {:else if u.info.notes}
        <p class="dim notes">{u.info.notes}</p>
      {/if}
      <div class="actions">
        <button class="btn primary small" onclick={installUpdate}>
          <Download size={15} />
          {u.info.mode === "browser" ? t("updateDownload") : t("updateNow")}
          {#if u.info.assetSize && u.info.mode !== "browser"}
            <span class="size num">({formatBytes(u.info.assetSize)})</span>
          {/if}
        </button>
        <button class="btn small" onclick={() => openExternal(u.info!.releaseUrl)} title={t("openRelease")}>
          <ExternalLink size={14} />{t("openRelease")}
        </button>
      </div>
    {/if}
  </aside>
{/if}

<style>
  .banner {
    position: fixed;
    top: calc(16px + var(--safe-top));
    right: var(--gutter);
    z-index: 26;
    width: min(396px, calc(100vw - 28px));
    padding: 14px 16px;
    border-radius: 26px;
    display: grid;
    gap: 10px;
    --glass-bg: var(--glass-menu-bg);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .badge {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--accent-text);
    flex: none;
  }
  .title {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .title b {
    font-size: 14.5px;
    font-weight: 700;
  }
  .pill {
    font-size: 12px;
    font-weight: 650;
    padding: 2px 9px;
    border-radius: 99px;
    background: var(--hover);
    color: var(--accent-text);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .close {
    width: 30px;
    height: 30px;
  }
  .msg,
  .notes {
    font-size: 13.5px;
    line-height: 1.4;
  }
  .notes {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    white-space: pre-line;
  }
  .meter {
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
  .indeterminate {
    animation: slide 1.1s ease-in-out infinite alternate;
  }
  @keyframes slide {
    from {
      transform: translateX(-30%);
    }
    to {
      transform: translateX(180%);
    }
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 2px;
  }
  .small {
    min-height: 36px;
    padding: 0 13px;
    font-size: 13px;
    white-space: nowrap;
  }
  .size {
    opacity: 0.78;
    font-weight: 550;
  }
  @media (max-width: 820px) {
    .banner {
      left: 14px;
      right: 14px;
      width: auto;
    }
  }
</style>
