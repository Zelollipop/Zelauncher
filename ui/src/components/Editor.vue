<script setup lang="ts">
// The launcher's main view: Arckoor's editor flow (overview → one selector at a time, Back),
// with Export / Launch instead of Download, and the account marker under them.
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { api, errorText } from "../api";
import { store, setConfig } from "../store";
import { theme } from "../theme";
import EditorOverview from "./editor/Overview.vue";
import EditorLevelSelect from "./editor/LevelSelect.vue";
import EditorRobeSelect from "./editor/RobeSelect.vue";
import EditorScarfSelect from "./editor/ScarfSelect.vue";
import EditorSymbolSelect from "./editor/SymbolSelect.vue";
import LaunchSteps from "./LaunchSteps.vue";

// Screenshot aid: VITE_ZL_START_VIEW=level|robe|scarf|symbol opens that selector (unset in normal builds).
// `import` opens the robe screen with the import wizard.
const START_NAME = import.meta.env.VITE_ZL_START_VIEW === "import" ? "robe" : import.meta.env.VITE_ZL_START_VIEW;
const START = ["level", "robe", "scarf", "symbol"].indexOf(START_NAME ?? "");
const active = ref<number | null>(START >= 0 ? START : null);
const status = ref<{ text: string; kind: "ok" | "bad" } | null>(null);
const launching = ref(false);
const steps = ref<InstanceType<typeof LaunchSteps> | null>(null);

async function launch() {
  status.value = null;
  launching.value = true;
  await nextTick();
  steps.value?.start();
}

// Save target: a small marker under the buttons, only when more than one account is registered.
const accounts = computed(() => store.config?.accounts ?? []);
const activeAccount = computed(() => accounts.value.find((a) => a.id === store.config?.active_account));
const pickerOpen = ref(false);
const pickerEl = ref<HTMLElement | null>(null);

function onDocClick(e: MouseEvent) {
  if (pickerOpen.value && pickerEl.value && !pickerEl.value.contains(e.target as Node)) pickerOpen.value = false;
}
function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") pickerOpen.value = false;
}
onMounted(() => {
  // Screenshot aid: VITE_ZL_START_VIEW=launch runs Launch at start (unset in normal builds).
  if (import.meta.env.VITE_ZL_START_VIEW === "launch") void launch();
  document.addEventListener("click", onDocClick);
  document.addEventListener("keydown", onKey);
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocClick);
  document.removeEventListener("keydown", onKey);
});

async function selectAccount(id: string) {
  pickerOpen.value = false;
  try {
    setConfig(await api.accountSelect(id));
  } catch (e) {
    status.value = { text: errorText(e), kind: "bad" };
  }
}

async function exportSave() {
  status.value = null;
  try {
    const r = await api.exportSave({ ...store.save });
    if (!r) return;
    status.value = {
      text: `Saved to ${r.path}` + (r.scarf_reachable ? "" : " — scarf longer than possible at this level start"),
      kind: "ok",
    };
  } catch (e) {
    status.value = { text: errorText(e), kind: "bad" };
  }
}
</script>

<template>
  <div class="editZone">
    <div class="content">
      <EditorOverview v-if="active === null" @enable="active = $event" />
      <EditorLevelSelect v-else-if="active === 0" />
      <EditorRobeSelect v-else-if="active === 1" />
      <EditorScarfSelect v-else-if="active === 2" />
      <EditorSymbolSelect v-else-if="active === 3" @return-to-overview="active = null" />
    </div>

    <div class="footer">
      <div class="flex-container">
        <div v-if="active !== null" :class="theme.background + ' flex-item cursorPointer'" @click="active = null">Back</div>
        <div :class="theme.background + ' flex-item cursorPointer'" @click="exportSave">Export</div>
        <div :class="theme.background + ' flex-item cursorPointer'" title="Install the robe, write the save and start Journey" @click="launch">Launch</div>
      </div>
      <div v-if="accounts.length > 1" ref="pickerEl" class="picker">
        <ul v-if="pickerOpen" class="menu" role="listbox" aria-label="Save target">
          <li
            v-for="a in accounts"
            :key="a.id"
            role="option"
            :aria-selected="a.id === activeAccount?.id"
            :class="{ current: a.id === activeAccount?.id }"
            class="cursorPointer"
            @click="selectAccount(a.id)"
          >
            {{ a.label }}
          </li>
        </ul>
        <button type="button" class="marker cursorPointer" title="Choose the account to play on" @click="pickerOpen = !pickerOpen">
          ✦ {{ activeAccount?.label ?? "Choose account" }}
        </button>
      </div>
      <LaunchSteps v-if="launching" ref="steps" @done="launching = false" />
      <p v-if="status" class="status ui enableSelection" :class="status.kind">{{ status.text }}</p>
      <p v-if="store.error" class="status ui bad">{{ store.error }}</p>
    </div>
  </div>
</template>

<style scoped>
/* Full-window layout: room for the navbar arrow, the current view centred, a compact footer. */
.editZone {
  display: flex;
  flex-direction: column;
  align-items: center;
  height: calc(100vh - var(--titlebar));
  min-height: 520px;
  padding: max(70px, 10vh) 0 6vh;
  font-size: var(--font-size--heading);
}

.content {
  flex: 1;
  min-height: 0;
  width: 100%;
  display: flex;
  flex-direction: column;
  justify-content: center;
  align-items: center;
}

/* Above the views, so nothing of theirs (a tile list, the cloth's canvas) can take the buttons' clicks. */
.footer {
  position: relative;
  z-index: 2;
  width: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
}

.flex-container {
  display: flex;
  justify-content: space-evenly;
  align-items: center;
  width: 60%;
  font-size: var(--font-size--section);
  @media (max-width: 1160px) {
    width: 90%;
  }
}

.flex-item {
  flex-basis: 350px;
  width: fit-content;
  text-align: center;
  padding: 0 10px;
}

.picker {
  position: relative;
  margin-top: 0.6vh;
  white-space: nowrap;
}

.marker {
  background: none;
  border: none;
  color: inherit;
  font: inherit;
  font-size: var(--font-size--subscript);
  opacity: 0.8;
  padding: 0.2em 0.5em;
}

.marker:hover,
.marker:focus-visible {
  opacity: 1;
}

.menu {
  position: absolute;
  bottom: 100%;
  left: 50%;
  transform: translateX(-50%);
  margin: 0 0 0.4em;
  padding: 0.3em 0;
  list-style: none;
  min-width: 12em;
  background: #191b26;
  border: 2px dashed #ffffff;
  border-radius: 6px;
  font-size: var(--font-size--subscript);
  text-align: center;
  z-index: 10;
}

.menu li {
  padding: 0.25em 1em;
  white-space: nowrap;
  opacity: 0.75;
}

.menu li:hover,
.menu li.current {
  opacity: 1;
}

.menu li.current::before {
  content: "✦ ";
}

.status {
  max-width: 80%;
  text-align: center;
  margin: 0.6vh 0 0;
}
</style>
