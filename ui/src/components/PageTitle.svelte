<script lang="ts">
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import { t } from "../lib/i18n.svelte";
  import { go } from "../lib/store.svelte";

  /** `quiet`: di layar lebar judulnya hanya untuk pembaca layar. */
  let { title, quiet = false, gear = true }: { title: string; quiet?: boolean; gear?: boolean } = $props();
</script>

<div class={["head", { quiet }]}>
  <h1>{title}</h1>
  {#if gear}<button class="icon pane gear" aria-label={t("settings")} onclick={() => go({ name: "settings" })}>
    <SettingsIcon size={21} /></button>{/if}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .gear {
    display: none;
    width: 48px;
    height: 48px;
  }
  @media (min-width: 821px) {
    .head:not(.quiet) {
      padding: 8px 0 0 8px;
    }
    .quiet {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
  @media (max-width: 820px) {
    .gear {
      display: inline-grid;
    }
  }
</style>
