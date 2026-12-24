<script lang="ts">
  import SearchIcon from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";
  import { t } from "../lib/i18n.svelte";
  import { clear, search, submit, type } from "../lib/search.svelte";

  let field = $state<HTMLInputElement>();
  export const focus = () => field?.focus();
</script>

<form role="search" onsubmit={(e) => { e.preventDefault(); submit(search.input); field?.blur(); }}>
  <SearchIcon size={19} />
  <input bind:this={field} value={search.input} oninput={(e) => type(e.currentTarget.value)} enterkeyhint="search"
    placeholder={t("searchPlaceholder")} aria-label={t("search")} autocomplete="off" spellcheck="false" />
  {#if search.input}
    <button type="button" class="icon" aria-label={t("delete")} onclick={() => { clear(); focus(); }}><X size={18} /></button>
  {/if}
</form>

<style>
  form {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 50px;
    padding: 0 5px 0 18px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    background: none;
    border: 0;
    outline: 0;
    color: var(--text);
    font-size: 16px;
    font-weight: 500;
  }
  input::placeholder {
    color: var(--dim);
    opacity: 1;
  }
</style>
