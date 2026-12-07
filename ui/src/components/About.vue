<script setup lang="ts">
import { ref, onMounted } from "vue";
import { api, type AppInfo } from "../api";

const info = ref<AppInfo | null>(null);
onMounted(async () => (info.value = await api.appInfo()));
</script>

<template>
  <div class="about stack">
    <section class="panel stack">
      <h2>Zelauncher {{ info?.version }}</h2>
      <p>A local launcher for <em>Journey</em>. No telemetry, no network access.</p>
      <p class="small muted">License: {{ info?.license }}</p>
    </section>
    <section class="panel stack">
      <h2>Credits</h2>
      <p>
        <strong>arckoor</strong> — JourneySaveParserHtml: the save editor design, styling, animations and the
        <span class="mono">SAVE.BIN</span> format research this launcher is built on (GPL-3.0).
      </p>
      <p class="small">
        Also from that project: <strong>Coldknife2</strong> (original parser), <strong>zackmichaels5</strong>
        (Journey-Save-Editor), <strong>nathanj</strong> (scarf length tables), Peksa, Banj, Lovely Flight, Paleologos,
        aravshetikolava.
      </p>
      <p class="small"><strong>Zelauncher</strong> (original) — level artwork. <strong>Galaxy</strong> — sample robe.</p>
      <p class="small muted">Journey is © thatgamecompany / Annapurna Interactive. Unofficial, not affiliated.</p>
    </section>
    <section v-if="info" class="panel stack">
      <h3>Folders</h3>
      <p class="small">Settings: <span class="mono">{{ info.config_dir }}</span></p>
      <p class="small">Data (robe backups, robes, save backups): <span class="mono">{{ info.data_dir }}</span></p>
    </section>
  </div>
</template>

<style scoped>
.about { max-width: 760px; margin: 0 auto; padding: 1rem 1.25rem 2rem; }
</style>
