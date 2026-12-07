<script setup lang="ts">
import { ref } from "vue";
import { api, errorText, type Config, type DirCheck, type LevelArt, type SaveMode } from "../api";
import DirField from "./DirField.vue";
import AccountList from "./AccountList.vue";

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
const setArt = (a: LevelArt) => run(api.setPreferences({ level_art: a }));
const setMode = (m: SaveMode) => run(api.setPreferences({ save_mode: m }));
</script>

<template>
  <div class="settings stack">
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
      <h2>Appearance</h2>
      <label>Level artwork</label>
      <div class="row">
        <button type="button" :class="{ primary: props.config.level_art === 'arckoor' }" @click="setArt('arckoor')">
          Arckoor's style
        </button>
        <button type="button" :class="{ primary: props.config.level_art === 'original' }" @click="setArt('original')">
          Original Zelauncher art
        </button>
      </div>
    </section>

    <section class="panel stack">
      <h2>Advanced</h2>
      <label>How saves are written</label>
      <div class="row">
        <button type="button" :class="{ primary: props.config.save_mode === 'full' }" @click="setMode('full')">
          Full (recommended)
        </button>
        <button type="button" :class="{ primary: props.config.save_mode === 'arckoor' }" @click="setMode('arckoor')">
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
.settings { max-width: 820px; margin: 0 auto; padding: 1rem 1.25rem 2rem; }
</style>
