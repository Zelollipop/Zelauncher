<script setup lang="ts">
import { ref, onMounted } from "vue";
import { api, errorText, type Config } from "./api";
import { store, setConfig, loadRobes } from "./store";
import NavBar, { type View } from "./components/NavBar.vue";
import Setup from "./components/Setup.vue";
import Editor from "./components/Editor.vue";
import Settings from "./components/Settings.vue";
import About from "./components/About.vue";
import TitleBar from "./components/TitleBar.vue";
import "./theme";

const setupNeeded = ref(false);
// Screenshot aid: VITE_ZL_START_VIEW=settings|about opens that page (unset in normal builds).
const startView = import.meta.env.VITE_ZL_START_VIEW;
const view = ref<View>(startView === "settings" || startView === "about" ? startView : "home");
const warnings = ref<string[]>([]);
const fatal = ref("");
const customTitlebar = ref(false);

onMounted(async () => {
  api
    .appInfo()
    .then((i) => {
      customTitlebar.value = i.custom_titlebar;
      document.documentElement.classList.toggle("custom-titlebar", i.custom_titlebar);
    })
    .catch(() => {});
  try {
    const [s, l] = await Promise.all([api.getState(), api.levels()]);
    store.levels = l;
    store.save = { ...s.config.save };
    setConfig(s.config);
    setupNeeded.value = s.setup_needed;
    warnings.value = s.warnings;
    if (!s.setup_needed) void loadRobes();
  } catch (e) {
    fatal.value = errorText(e);
  }
});

function setupDone(c: Config) {
  setConfig(c);
  setupNeeded.value = false;
  view.value = "home";
}
</script>

<template>
  <TitleBar v-if="customTitlebar" />
  <p v-if="fatal" class="panel ui bad">{{ fatal }}</p>
  <template v-else-if="store.config">
    <div class="scrollViewport">
      <Setup v-if="setupNeeded" :config="store.config" @config="setConfig" @done="setupDone" />
      <template v-else>
        <div v-for="w in warnings" :key="w" class="warn panel ui small">{{ w }}</div>
        <Editor v-if="view === 'home'" />
        <Settings v-else-if="view === 'settings'" :config="store.config" @config="setConfig" />
        <About v-else />
      </template>
    </div>
    <NavBar v-if="!setupNeeded" :view="view" @go="view = $event" />
  </template>
</template>

<style scoped>
.scrollViewport {
  margin-top: var(--titlebar);
  height: calc(100vh - var(--titlebar));
  overflow-x: hidden;
  overflow-y: auto;
}

.warn {
  margin: 90px auto 0;
  max-width: 760px;
}
</style>
