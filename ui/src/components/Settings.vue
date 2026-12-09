<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { api, errorText, type Config, type DirCheck, type SaveMode, type ThemeMode } from "../api";
import { theme, reloadBackground } from "../theme";
import DirField from "./DirField.vue";
import AccountList from "./AccountList.vue";
import VanillaPanel from "./VanillaPanel.vue";
import SaveBackups from "./SaveBackups.vue";
import { store, loadRobes } from "../store";

const props = defineProps<{ config: Config }>();
const emit = defineEmits<{ config: [c: Config] }>();

const game = ref<DirCheck | null>(null);
const error = ref("");

async function run(p: Promise<Config>) {
  error.value = "";
  try {
    emit("config", await p);
  } catch (e) {
    error.value = errorText(e);
  }
}
const setMode = (m: SaveMode) => run(api.setPreferences({ save_mode: m }));

const themes: { v: ThemeMode; label: string }[] = [
  { v: "system", label: "Follow system" },
  { v: "day", label: "Day" },
  { v: "night", label: "Night" },
];
const setTheme = (t: ThemeMode) => run(api.setPreferences({ theme: t }));
const useArt = () => run(api.setPreferences({ custom_background: false }));
const useCustom = () => run(api.setPreferences({ custom_background: true }));

// The picture is only loaded at startup when shown; load it here so it can be switched back on.
onMounted(() => {
  if (!theme.customUrl) void reloadBackground();
  void loadRobes(); // for the bundled robes the user removed
});

const removedRobes = computed(() => store.robes?.removed_bundled ?? []);
async function restoreRobes() {
  error.value = "";
  try {
    await api.robesRestoreBundled();
    await loadRobes();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function pickBackground() {
  error.value = "";
  try {
    const c = await api.backgroundPick();
    if (!c) return; // cancelled
    await reloadBackground(); // load the new picture before the config switches to it
    emit("config", c);
  } catch (e) {
    error.value = errorText(e);
  }
}

async function clearBackground() {
  await run(api.backgroundClear());
  theme.customUrl = null;
}
</script>

<template>
  <div class="settings stack ui solidButtons">
    <section class="panel stack">
      <h2>Appearance</h2>
      <label>Day or night</label>
      <div class="row">
        <button
          v-for="t in themes"
          :key="t.v"
          type="button"
          class="choice"
          :class="{ primary: props.config.theme === t.v }"
          @click="setTheme(t.v)"
        >
          {{ t.label }}
        </button>
      </div>
      <label>Background</label>
      <div class="row">
        <button
          type="button"
          class="choice"
          :class="{ primary: !props.config.custom_background || !theme.customUrl }"
          @click="useArt"
        >
          Journey art
        </button>
        <button
          v-if="theme.customUrl"
          type="button"
          class="choice"
          :class="{ primary: props.config.custom_background && theme.customUrl }"
          @click="useCustom"
        >
          My picture
        </button>
        <button type="button" @click="pickBackground">{{ theme.customUrl ? "Change picture…" : "Choose a picture…" }}</button>
        <button v-if="theme.customUrl" type="button" @click="clearBackground">Remove picture</button>
      </div>
      <p class="small muted">
        PNG, JPEG or WebP, up to 12 MB; 1920×1080 or larger looks best. The picture is copied into the
        launcher's data folder. Day or night still sets the light or dark styling on top of it.
      </p>
    </section>

    <section class="panel stack">
      <h2>Journey folder</h2>
      <DirField kind="game" label="Game folder" :initial="props.config.game_dir" @change="game = $event" />
      <button
        type="button"
        :disabled="!game?.ok || game.path === props.config.game_dir"
        @click="game && run(api.setGameDir(game.path))"
      >
        Use this folder
      </button>
    </section>

    <section class="panel stack">
      <h2>Save targets</h2>
      <AccountList :config="props.config" @config="emit('config', $event)" />
    </section>

    <section class="panel stack">
      <h2>Save backups</h2>
      <SaveBackups />
    </section>

    <section class="panel stack">
      <h2>Bundled robes</h2>
      <p v-if="removedRobes.length" class="small">
        Removed: {{ removedRobes.map((r) => r.name).join(", ") }}.
      </p>
      <p v-else class="small muted">
        Zelo Nebula and Zelo Pink come with the launcher. To remove one, open its menu (⋯) in the robe list.
      </p>
      <div v-if="removedRobes.length" class="row">
        <button type="button" @click="restoreRobes">Bring them back</button>
      </div>
    </section>

    <section class="panel stack">
      <h2>Original robe textures</h2>
      <VanillaPanel />
    </section>

    <section class="panel stack">
      <h2>Advanced</h2>
      <label>How saves are written</label>
      <div class="row">
        <button type="button" class="choice" :class="{ primary: props.config.save_mode === 'full' }" @click="setMode('full')">
          Full (recommended)
        </button>
        <button type="button" class="choice" :class="{ primary: props.config.save_mode === 'arckoor' }" @click="setMode('arckoor')">
          Editor-identical
        </button>
      </div>
      <p class="small muted">
        Full also updates the fields real saves keep in step (scarf mirrors, furthest level, symbol count).
        Editor-identical writes exactly the four values JourneySaveParserHtml writes.
      </p>
    </section>
    <p v-if="error" class="bad">{{ error }}</p>
  </div>
</template>

<style scoped>
.settings { max-width: 820px; margin: 0 auto; padding: 90px 1.25rem 2rem; }
</style>
