<script lang="ts">
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { refreshLibrary, run } from "../lib/store.svelte";

  /** Membuat playlist baru, atau mengganti nama kalau `rename` diisi. */
  let { onclose, rename }: { onclose: () => void; rename?: { id: number; name: string } } = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(rename?.name ?? "");
  let dialog = $state<HTMLDialogElement>();

  $effect(() => dialog?.showModal());

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    await run(rename ? api.playlistRename(rename.id, name) : api.playlistCreate(name));
    await refreshLibrary();
    onclose();
  }
</script>

<dialog class="glass" bind:this={dialog} {onclose}>
  <form onsubmit={submit}>
    <h2>{rename ? t("rename") : t("newPlaylist")}</h2>
    <input bind:value={name} placeholder={t("playlistName")} aria-label={t("playlistName")} maxlength="80" />
    <div>
      <button type="button" class="btn" onclick={onclose}>{t("cancel")}</button>
      <button class="btn primary" disabled={!name.trim()}>{rename ? t("save") : t("create")}</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    border: 0;
    border-radius: 32px;
    --glass-bg: var(--glass-menu-bg);
    color: var(--text);
    padding: 24px;
    width: min(390px, calc(100vw - 32px));
    overflow: visible;
  }
  dialog::backdrop {
    background: var(--shade);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
  }
  form {
    display: grid;
    gap: 16px;
  }
  input {
    height: 46px;
    padding: 0 15px;
    border-radius: 23px;
    border: 1px solid var(--line);
    background: var(--hover);
    font-size: 16px;
  }
  div {
    display: flex;
    justify-content: flex-end;
    gap: 9px;
  }
</style>
