import "@fontsource-variable/figtree";
import "./app.css";

async function start() {
  // Di peramban biasa (npm run dev tanpa Tauri) antarmuka memakai data contoh.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    (await import("./dev/mock")).install();
  }
  const [{ mount }, { default: App }] = await Promise.all([import("svelte"), import("./App.svelte")]);
  mount(App, { target: document.getElementById("app")! });
}

void start();
