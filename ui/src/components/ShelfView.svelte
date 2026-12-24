<script lang="ts">
  import { api, type Card, type Shelf, type Track } from "../lib/api";
  import { run } from "../lib/store.svelte";
  import CardTile from "./CardTile.svelte";
  import TrackRow from "./TrackRow.svelte";

  /** `list`: lagu ditulis penuh ke bawah. `radio`: ketuk lagu memulai antrean
   *  dari lagu itu saja lalu diisi otomatis dengan rekomendasi serupa. */
  let {
    shelf,
    list = false,
    numbered = false,
    radio = false,
  }: { shelf: Shelf; list?: boolean; numbered?: boolean; radio?: boolean } = $props();

  const tracks = $derived(shelf.items.filter((i) => i.type === "track") as Track[]);
  const cards = $derived(shelf.items.filter((i) => i.type === "card") as Card[]);
  const categories = $derived(cards.length > 0 && cards.every((c) => c.kind === "category"));
</script>

<section>
  {#if shelf.title}<h2>{shelf.title}</h2>{/if}
  {#if tracks.length}
    <div class={list ? "list pane" : "rail songs"}>
      {#each tracks as track, i (i)}
        <TrackRow
          {track}
          index={numbered ? i + 1 : undefined}
          onplay={() =>
            run(
              radio && track.source === "youtube"
                ? api.play([track], 0)
                : api.play(tracks, i),
            )}
        />
      {/each}
    </div>
  {/if}
  {#if cards.length}
    <div class={categories ? "categories" : list ? "grid" : "rail cards"}>
      {#each cards as card, i (i)}<CardTile {card} />{/each}
    </div>
  {/if}
</section>

<style>
  section {
    margin-top: 30px;
  }
  h2 {
    margin: 0 0 14px 8px;
  }
  .list {
    padding: 8px;
    border-radius: 28px;
  }
  .rail {
    display: grid;
    grid-auto-flow: column;
    overflow-x: auto;
    scrollbar-width: none;
    scroll-snap-type: x proximity;
    margin: 0 calc(var(--gutter) * -1);
    padding: 0 var(--gutter);
    scroll-padding: 0 var(--gutter);
    --edge: linear-gradient(to right, transparent, #000 var(--gutter), #000 calc(100% - var(--gutter)), transparent);
    mask-image: var(--edge);
    -webkit-mask-image: var(--edge);
  }
  .rail::-webkit-scrollbar {
    display: none;
  }
  .rail > :global(*) {
    scroll-snap-align: start;
  }
  .cards {
    gap: 18px;
    grid-auto-columns: clamp(142px, 15vw, 178px);
  }
  .songs {
    grid-template-rows: repeat(4, auto);
    grid-auto-columns: min(86%, 350px);
    column-gap: 14px;
  }
  .grid {
    display: grid;
    gap: 24px 18px;
    grid-template-columns: repeat(auto-fill, minmax(145px, 1fr));
  }
  .categories {
    display: grid;
    gap: 10px;
    grid-template-columns: repeat(auto-fill, minmax(155px, 1fr));
  }
</style>
