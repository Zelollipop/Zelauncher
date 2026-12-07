<script setup lang="ts">
import { ref, onMounted } from "vue";
import { api, errorText, type Config, type LevelInfo } from "./api";
import Setup from "./components/Setup.vue";
import Home from "./components/Home.vue";
import Settings from "./components/Settings.vue";
import About from "./components/About.vue";

type View = "home" | "settings" | "about";
const config = ref<Config | null>(null);
const levels = ref<LevelInfo[]>([]);
const setupNeeded = ref(false);
const view = ref<View>("home");
const warnings = ref<string[]>([]);
const fatal = ref("");

onMounted(async () => {
  try {
    const [s, l] = await Promise.all([api.getState(), api.levels()]);
    config.value = s.config;
    setupNeeded.value = s.setup_needed;
    warnings.value = s.warnings;
    levels.value = l;
  } catch (e) {
    fatal.value = errorText(e);
  }
});

function setupDone(c: Config) {
  config.value = c;
  setupNeeded.value = false;
  view.value = "home";
}
</script>

<template>
  <p v-if="fatal" class="bad panel">{{ fatal }}</p>
  <template v-else-if="config">
    <Setup v-if="setupNeeded" :config="config" @config="config = $event" @done="setupDone" />
    <template v-else>
      <header class="row topbar">
        <strong class="grow brand">Zelauncher</strong>
        <button v-for="v in ['home', 'settings', 'about'] as View[]" :key="v" type="button" class="link"
          :class="{ active: view === v }" @click="view = v">
          {{ v === "home" ? "Launcher" : v === "settings" ? "Settings" : "About" }}
        </button>
      </header>
      <div v-for="w in warnings" :key="w" class="warn small">{{ w }}</div>
      <Home v-if="view === 'home'" :config="config" :levels="levels" @config="config = $event" />
      <Settings v-else-if="view === 'settings'" :config="config" @config="config = $event" />
      <About v-else />
    </template>
  </template>
</template>

<style scoped>
.topbar { padding: 0.6rem 1.25rem; border-bottom: 1px solid #3a2f28; }
.brand { letter-spacing: 0.08em; color: var(--accent-2); }
.active { color: var(--text); border-bottom: 2px solid var(--accent); border-radius: 0; }
.warn { margin: 0.6rem 1.25rem 0; padding: 0.5rem 0.8rem; background: #3a2a16; border-radius: 8px; }
</style>
