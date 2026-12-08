<script setup lang="ts">
// First-run setup: auto-detection first, guided manual choice with live validation as fallback.
import { ref, onMounted, computed } from "vue";
import { api, errorText, type Config, type Detection, type DirCheck } from "../api";
import DirField from "./DirField.vue";
import AccountList from "./AccountList.vue";

const props = defineProps<{ config: Config }>();
const emit = defineEmits<{ config: [c: Config]; done: [c: Config] }>();

const detecting = ref(true);
const detection = ref<Detection | null>(null);
const game = ref<DirCheck | null>(null);
const error = ref("");
const config = computed(() => props.config);

onMounted(async () => {
  try {
    const r = await api.detect();
    detection.value = r.detection;
    emit("config", r.config);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    detecting.value = false;
  }
});

const initialGame = computed(() => props.config.game_dir ?? detection.value?.game?.dir ?? "");
const canFinish = computed(() => !!game.value?.ok && props.config.accounts.length > 0);

async function finish() {
  if (!game.value?.ok) return;
  error.value = "";
  try {
    emit("done", await api.completeSetup(game.value.path));
  } catch (e) {
    error.value = errorText(e);
  }
}
</script>

<template>
  <div class="setup stack ui">
    <h1>Welcome to Zelauncher 2.0</h1>
    <p class="muted">Let's find Journey and your save folders. Setup only reads the game and save folders; it changes nothing there.</p>

    <div v-if="detecting" class="panel">Looking for Steam and Journey…</div>
    <template v-else>
      <section class="panel stack">
        <h2>1 · Journey folder</h2>
        <p v-if="detection?.game" class="small ok">
          Found automatically{{ detection.steam ? ` in your ${detection.steam.kind} Steam` : "" }}.
        </p>
        <p v-else class="small muted">
          Journey was not found automatically. Choose the folder that contains <span class="mono">Journey.exe</span>
          (usually <span class="mono">steamapps/common/Journey</span>).
        </p>
        <DirField kind="game" label="Game folder" :initial="initialGame" @change="game = $event" />
      </section>

      <section class="panel stack">
        <h2>2 · Save targets</h2>
        <p class="small muted">
          Steam accounts found on this computer are listed. Generated saves are written to the
          selected one. You can add other save folders by hand.
        </p>
        <AccountList :config="config" @config="emit('config', $event)" />
      </section>

      <p v-if="error" class="bad">{{ error }}</p>
      <div class="row">
        <span class="grow muted small">You can change all of this later in Settings.</span>
        <button type="button" class="primary" :disabled="!canFinish" @click="finish">Finish setup</button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.setup { max-width: 760px; margin: 0 auto; padding: 90px 1.5rem 2rem; }
</style>
