import type { Page } from "./api";

const TTL_MS = 180_000;
const MAX_PAGES = 24;

interface Entry {
  page: Page;
  at: number;
}

const pages = new Map<string, Entry>();
const scrolls = new Map<string, number>();

export function getCachedPage(key: string): Page | null {
  const hit = pages.get(key);
  if (!hit) return null;
  if (Date.now() - hit.at > TTL_MS) {
    pages.delete(key);
    return null;
  }
  // Refresh LRU recency.
  pages.delete(key);
  pages.set(key, hit);
  return hit.page;
}

export function setCachedPage(key: string, page: Page) {
  pages.delete(key);
  pages.set(key, { page, at: Date.now() });
  if (pages.size > MAX_PAGES) {
    const oldest = pages.keys().next().value;
    if (oldest !== undefined) pages.delete(oldest);
  }
}

export function clearPageCache() {
  pages.clear();
}

export function saveScroll(key: string, top: number) {
  scrolls.set(key, top);
  if (scrolls.size > 40) {
    const oldest = scrolls.keys().next().value;
    if (oldest !== undefined) scrolls.delete(oldest);
  }
}

export function readScroll(key: string): number {
  return scrolls.get(key) ?? 0;
}
