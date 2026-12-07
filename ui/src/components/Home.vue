<script setup lang="ts">
// Main view (M4 functional version; Arckoor's editor components replace the controls in M5).
import { ref, computed, watch } from "vue";
import { api, errorText, maxScarf, robeInfo, type Config, type LevelInfo, type SaveChoice } from "../api";

const props = defineProps<{ config: Config; levels: LevelInfo[] }>();
const emit = defineEmits<{ config: [c: Config] }>();

const save = ref<SaveChoice>({ ...props.config.save });
const status = ref<{ text: string; kind: "ok" | "bad" | "muted" } | null>(null);
const max = computed(() => maxScarf(props.levels, save.value.level, save.value.robe));
const ROBES = [0, 1, 2, 3, 4, 5, 6].map((r) => {
  const i = robeInfo(r);
  return { value: r, label: `${i.color === "red" ? "Red" : "White"} · tier ${i.tier}` };
});

// Persist choices (debounced) so they survive restarts.
let timer: ReturnType<typeof setTimeout> | undefined;
watch(
  save,
  (s) => {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try {
        emit("config", await api.setPreferences({ save: { ...s } }));
      } catch (e) {
        status.value = { text: errorText(e), kind: "bad" };
      }
    }, 300);
  },
  { deep: true },
);

// Changing level or robe moves the scarf to the longest length possible there.
watch(
  () => [save.value.level, save.value.robe],
  () => {
    save.value.scarf = max.value;
  },
);

async function selectAccount(id: string) {
  try {
    emit("config", await api.accountSelect(id));
  } catch (e) {
    status.value = { text: errorText(e), kind: "bad" };
  }
}

async function exportSave() {
  status.value = null;
  try {
    const r = await api.exportSave({ ...save.value });
    if (!r) return;
    status.value = {
      text: `Saved to ${r.path}` + (r.scarf_reachable ? "" : " (scarf longer than the game allows at this level)"),
      kind: "ok",
    };
  } catch (e) {
    status.value = { text: errorText(e), kind: "bad" };
  }
}
</script>

<template>
  <div class="home">
    <section class="panel stack">
      <h2>Save</h2>
      <div>
        <label>Level</label>
        <select v-model.number="save.level">
          <optgroup label="Chapters">
            <option v-for="l in levels.filter((l) => l.standard)" :key="l.level" :value="l.level">{{ l.name }}</option>
          </optgroup>
          <optgroup label="Other">
            <option v-for="l in levels.filter((l) => !l.standard)" :key="l.level" :value="l.level">{{ l.name }}</option>
          </optgroup>
        </select>
      </div>
      <div>
        <label>Robe</label>
        <select v-model.number="save.robe">
          <option v-for="r in ROBES" :key="r.value" :value="r.value">{{ r.label }}</option>
        </select>
      </div>
      <div>
        <label>
          Scarf length: <strong>{{ save.scarf }}</strong>
          <span class="muted"> · longest possible when entering this level: {{ max }}</span>
        </label>
        <input type="range" min="0" max="30" v-model.number="save.scarf" />
        <p v-if="save.scarf > max" class="bad small">
          Longer than the game allows at the start of this level. Other players can still lend you glyphs during
          the level, but the save will not match a natural playthrough.
        </p>
      </div>
      <div>
        <label>Wayfarer symbol: {{ save.symbol }}</label>
        <input type="range" min="0" max="20" v-model.number="save.symbol" />
      </div>
    </section>

    <section class="panel stack side">
      <h2>Launch</h2>
      <div>
        <label>Save target</label>
        <select :value="config.active_account ?? ''" @change="selectAccount(($event.target as HTMLSelectElement).value)">
          <option v-for="a in config.accounts" :key="a.id" :value="a.id">{{ a.label }}</option>
        </select>
      </div>
      <button type="button" class="primary big" disabled title="Arrives with the launch pipeline (M7)">
        Launch Journey
      </button>
      <button type="button" @click="exportSave">Export SAVE.BIN…</button>
      <p v-if="status" class="small" :class="status.kind">{{ status.text }}</p>
    </section>
  </div>
</template>

<style scoped>
.home { display: grid; grid-template-columns: 1fr 320px; gap: 1rem; padding: 1rem 1.25rem; }
.side { align-self: start; }
.big { width: 100%; padding: 0.8em; font-size: 1.05rem; }
.side > button { width: 100%; }
</style>
