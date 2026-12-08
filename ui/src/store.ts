// App state shared by the views. The save choice is persisted through the backend (see persist()).
import { reactive } from "vue";
import { api, errorText, maxScarf, type Config, type LevelInfo, type SaveChoice } from "./api";

export const store = reactive({
  config: null as Config | null,
  levels: [] as LevelInfo[],
  save: { level: 1, robe: 0, scarf: 7, symbol: 0 } as SaveChoice,
  error: "",
});

export function setConfig(c: Config) {
  store.config = c;
}

// Choices are saved right away; only scarf dragging is debounced (many input events), and any pending
// save is flushed when the window goes away.
let timer: ReturnType<typeof setTimeout> | undefined;
let pending = false;

async function saveNow() {
  clearTimeout(timer);
  pending = false;
  try {
    setConfig(await api.setPreferences({ save: { ...store.save } }));
  } catch (e) {
    store.error = errorText(e);
  }
}

function persist(debounce = false) {
  if (!debounce) {
    void saveNow();
    return;
  }
  pending = true;
  clearTimeout(timer);
  timer = setTimeout(saveNow, 150);
}

window.addEventListener("pagehide", () => {
  if (pending) void saveNow();
});

/** Longest scarf possible when entering the current level with the current robe. */
export function currentMax(): number {
  return maxScarf(store.levels, store.save.level, store.save.robe);
}

/**
 * Change level/robe. The scarf follows the maximum when it was at the maximum (the usual case),
 * and is lowered when it would exceed the new maximum; otherwise the user's choice is kept.
 */
function changeKeepingScarf(apply: () => void) {
  const before = currentMax();
  const wasAtMax = store.save.scarf === before;
  apply();
  const after = currentMax();
  if (wasAtMax || store.save.scarf > after) store.save.scarf = after;
  persist();
}

export const setLevel = (level: number) => changeKeepingScarf(() => (store.save.level = level));
export const setRobe = (robe: number) => changeKeepingScarf(() => (store.save.robe = robe));
export function setScarf(scarf: number) {
  store.save.scarf = scarf;
  persist(true);
}
export function setSymbol(symbol: number) {
  store.save.symbol = symbol;
  persist();
}

export function levelName(level: number): string {
  return store.levels.find((l) => l.level === level)?.name ?? `Level ${level}`;
}
