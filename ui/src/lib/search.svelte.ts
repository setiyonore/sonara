import { api, type Filter } from "./api";
import { app, go } from "./store.svelte";

/** Pencarian dipakai bersama oleh kolom di bilah atas dan halaman Cari. */
export const search = $state({
  input: "",
  query: "",
  filter: "all" as Filter,
  typing: false,
  suggestions: [] as string[],
});

let timer: ReturnType<typeof setTimeout> | undefined;

const show = () => {
  if (app.view.name !== "search") go({ name: "search" });
};

export function type(input: string) {
  search.input = input;
  search.typing = true;
  clearTimeout(timer);
  const wanted = input.trim();
  if (wanted) show();
  if (wanted.length < 2) {
    search.suggestions = [];
    return;
  }
  timer = setTimeout(async () => {
    const found = await api.suggestions(wanted).catch(() => []);
    if (search.typing && search.input.trim() === wanted) search.suggestions = found.slice(0, 7);
  }, 180);
}

export function submit(query: string) {
  clearTimeout(timer);
  Object.assign(search, { input: query, query: query.trim(), typing: false, suggestions: [] });
  if (search.query) show();
}

export function clear() {
  clearTimeout(timer);
  Object.assign(search, { input: "", query: "", typing: false, suggestions: [] });
}
