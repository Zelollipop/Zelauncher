// Day/night background and UI styling, chosen in Settings → Appearance:
// "system" follows the OS light/dark setting (live), "day"/"night" force one.
// The user's own picture, when chosen, replaces the art; the day/night choice still picks the
// light or dark styling of the buttons and navbar on top of it.
import { reactive, watch } from "vue";
import { api } from "./api";
import { store } from "./store";

const dark = window.matchMedia("(prefers-color-scheme: dark)");
// The last forced Day/Night, remembered so a forced theme does not flash the other art at startup
// (the settings arrive from the backend a moment after the first paint).
const LAST = "zl-theme";
const last = localStorage.getItem(LAST);
const startLight = last === "day" ? true : last === "night" ? false : !dark.matches;

export const theme = reactive({
  isLight: startLight,
  background: "hov" + (startLight ? " hovLight" : ""),
  /** Data URL of the user's picture, loaded once and refreshed when it changes. */
  customUrl: null as string | null,
});

function apply() {
  const mode = store.config?.theme ?? last ?? "system";
  if (store.config) localStorage.setItem(LAST, mode);
  const isLight = mode === "system" ? !dark.matches : mode === "day";
  theme.isLight = isLight;
  theme.background = "hov" + (isLight ? " hovLight" : "");
  document.body.classList.toggle("light", isLight);
  document.body.classList.toggle("dark", !isLight);
  const url = store.config?.custom_background ? theme.customUrl : null;
  // Set through the CSSOM (allowed by the CSP, unlike inline style attributes).
  document.body.style.backgroundImage = url ? `url("${url}")` : "";
}

/** Reload the user's picture (after choosing a new one). */
export async function reloadBackground() {
  try {
    theme.customUrl = await api.backgroundGet();
  } catch {
    theme.customUrl = null;
  }
  apply();
}

dark.addEventListener("change", apply);
watch(
  () => [store.config?.theme, store.config?.custom_background],
  ([, custom]) => {
    if (custom && !theme.customUrl) void reloadBackground();
    else apply();
  },
);
apply();
