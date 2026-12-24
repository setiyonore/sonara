<script lang="ts">
  import { fade } from "svelte/transition";
  import { artUrl } from "../lib/api";
  import { app } from "../lib/store.svelte";

  /** Latar ambien dari sampul lagu yang sedang diputar.
   *
   * Warna asli sampul dipertahankan dan diperkaya saturasinya supaya panel
   * Liquid Glass di atasnya membiaskan pendaran warna yang hidup. */
  let { src, light = false }: { src: string | null; light?: boolean } = $props();

  const START = 10;
  const END = START * 32;
  const url = $derived(artUrl(src));
  let shown = $state.raw<{ image: HTMLImageElement; light: boolean } | null>(null);

  $effect(() => {
    const theme = light;
    if (!url) {
      shown = null;
      return;
    }
    let stale = false;
    const image = new Image();
    image.onload = () => {
      if (!stale) shown = { image, light: theme };
    };
    image.onerror = () => {
      if (!stale) shown = null;
    };
    image.src = url;
    return () => {
      stale = true;
    };
  });

  function layer(size: number) {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = size;
    const c = canvas.getContext("2d")!;
    c.imageSmoothingQuality = "high";
    return { canvas, c };
  }

  function paint(target: HTMLCanvasElement) {
    if (!shown) return;
    // Blur bertahap lewat downscale -> upscale berulang: sangat mulus dan ringan di GPU.
    let from: CanvasImageSource = shown.image;
    for (let size = START; size <= END; size *= 2) {
      const { canvas, c } = layer(size);
      c.drawImage(from, 0, 0, size, size);
      from = canvas;
    }
    const c = target.getContext("2d")!;
    const fill = (mode: GlobalCompositeOperation, alpha: number, style: string | CanvasGradient) => {
      c.globalCompositeOperation = mode;
      c.globalAlpha = alpha;
      c.fillStyle = style;
      c.fillRect(0, 0, END, END);
    };

    c.drawImage(from, 0, 0);
    // Angkat kekayaan warna asli sampul agar refraksi Liquid Glass tampak berkilau.
    fill("saturation", shown.light ? 0.55 : 0.72, "hsl(0 100% 50%)");

    if (shown.light) {
      // Mode terang: pastel jernih dengan warna sampul tetap terasa untuk dibiaskan kaca.
      fill("screen", 0.48, "#dfe7f5");
      const lift = c.createRadialGradient(END * 0.25, END * 0.15, 0, END * 0.5, END * 0.5, END * 0.9);
      lift.addColorStop(0, "rgb(255 255 255 / 0.38)");
      lift.addColorStop(1, "rgb(232 239 252 / 0.12)");
      fill("source-over", 1, lift);
    } else {
      // Mode gelap: kontras gelap-terang organik supaya kaca tampak menangkap cahaya.
      fill("multiply", 0.52, "#7e859c");
      const vignette = c.createRadialGradient(END * 0.45, END * 0.3, END * 0.08, END * 0.5, END * 0.5, END * 0.85);
      vignette.addColorStop(0, "rgb(255 255 255 / 0.08)");
      vignette.addColorStop(1, "rgb(4 6 14 / 0.62)");
      fill("source-over", 1, vignette);
    }
  }
</script>

<div class="scene" aria-hidden="true">
  <div class="orbs"></div>
  {#if app.settings?.glass && shown}
    {#key shown}
      <canvas width={END} height={END} {@attach paint} transition:fade={{ duration: app.settings.reduceMotion ? 0 : 750 }}></canvas>
    {/key}
  {/if}
</div>

<style>
  .scene {
    position: absolute;
    inset: 0;
    z-index: -1;
    overflow: hidden;
    pointer-events: none;
    background: var(--scene);
  }
  .orbs {
    position: absolute;
    inset: -14%;
    background: var(--scene);
    animation: breathe 22s ease-in-out infinite alternate;
    will-change: transform;
  }
  canvas {
    position: absolute;
    inset: -6%;
    width: 112%;
    height: 112%;
    object-fit: cover;
    animation: breathe 26s ease-in-out infinite alternate;
  }
  .scene::after {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--veil);
  }
  @keyframes breathe {
    0% {
      transform: scale(1) translate3d(0, 0, 0);
    }
    50% {
      transform: scale(1.06) translate3d(1.5%, -1.2%, 0);
    }
    100% {
      transform: scale(1.03) translate3d(-1.4%, 1.5%, 0);
    }
  }
  @media (max-width: 820px) {
    /* Hentikan animasi latar penuh di ponsel agar WebView tidak merender ulang blur 60fps. */
    .orbs,
    canvas {
      animation: none;
      will-change: auto;
    }
  }
  :global(:root[data-glass="off"]) .scene {
    background: var(--bg);
  }
  :global(:root[data-glass="off"]) .orbs,
  :global(:root[data-glass="off"]) .scene::after {
    display: none;
  }
</style>
