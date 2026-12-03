import { useSyncExternalStore } from 'react';

/**
 * "No spoilers": one choice for the whole journal. The map, the checklist and the secrets page show only what
 * the player has already found. Remembered in this browser, like the other view choices.
 */
const key = 'hyrule-tracker.noSpoilers';
// Before 2.0.8 the switch lived on the map only.
const mapKey = 'hyrule-tracker.map.noSpoilers';
const listeners = new Set<() => void>();

function read() {
  try {
    const raw = localStorage.getItem(key) ?? localStorage.getItem(mapKey);
    return raw ? JSON.parse(raw) === true : false;
  } catch { return false; }
}

let current = read();

export function setNoSpoilers(next: boolean) {
  current = next;
  try {
    localStorage.setItem(key, JSON.stringify(next));
    localStorage.removeItem(mapKey);
  } catch { /* storage may be unavailable */ }
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  // Another window of the app (the browser second screen in another tab) changed it.
  const storage = (e: StorageEvent) => { if (e.key === key) { current = read(); listener(); } };
  addEventListener('storage', storage);
  return () => { listeners.delete(listener); removeEventListener('storage', storage); };
}

export function useNoSpoilers() {
  return useSyncExternalStore(subscribe, () => current, () => false);
}
