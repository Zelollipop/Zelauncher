<script setup lang="ts">
// Settings: the backup of the game's original robe textures, and putting them back.
import { onMounted, ref } from "vue";
import { api, errorText, type AdoptResult, type VanillaStatus } from "../api";
import AdoptPanel from "./AdoptPanel.vue";

const status = ref<VanillaStatus | null>(null);
const busy = ref(false);
const message = ref<{ text: string; kind: "ok" | "bad" } | null>(null);
const confirming = ref(false);
const offerForce = ref(false);

async function refresh(verify = false) {
  busy.value = true;
  try {
    status.value = await api.vanillaStatus(verify);
  } catch (e) {
    message.value = { text: errorText(e), kind: "bad" };
  } finally {
    busy.value = false;
  }
}
onMounted(() => refresh(false));

async function backup() {
  message.value = null;
  busy.value = true;
  try {
    status.value = await api.vanillaBackup(false);
  } catch (e) {
    message.value = { text: errorText(e), kind: "bad" };
    // Another robe mod installed: the panel below offers to keep it.
    status.value = await api.vanillaStatus(false).catch(() => status.value);
  } finally {
    busy.value = false;
  }
}

function adopted(r: AdoptResult) {
  const parts = [`${r.name} was added to your robes${r.installed ? " and installed in the game again" : ""}.`];
  if (r.install_error) parts.push(`It could not be installed: ${r.install_error}`);
  if (r.warnings.length) parts.push(`Left out: ${r.warnings.join("; ")}`);
  message.value = { text: parts.join(" "), kind: r.install_error ? "bad" : "ok" };
}

// Two-step: the first click asks, the second restores.
async function restore(force = false) {
  if (!force && !confirming.value) {
    confirming.value = true;
    return;
  }
  confirming.value = false;
  offerForce.value = false;
  message.value = null;
  busy.value = true;
  try {
    const n = await api.vanillaRestore(force);
    message.value = {
      text: n ? `Original textures restored (${n} file${n === 1 ? "" : "s"} written).` : "The original textures are already in place.",
      kind: "ok",
    };
  } catch (e) {
    const text = errorText(e);
    message.value = { text, kind: "bad" };
    offerForce.value = text.includes("changed outside Zelauncher");
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="stack">
    <p class="small">
      Before a custom robe is used for the first time, Zelauncher keeps a verified copy of the game's original robe
      textures. "Original Robe" puts exactly those files back.
    </p>
    <template v-if="status">
      <p :class="status.verified ? 'ok' : status.present ? '' : 'muted'">{{ status.message }}</p>
      <div v-if="status.dir && status.present" class="mono muted">{{ status.dir }}</div>
    </template>
    <div class="row wrap">
      <button v-if="status?.present" type="button" :disabled="busy" @click="refresh(true)">Check the backup</button>
      <button v-else-if="status?.build_id && status.adopt === 'none'" type="button" :disabled="busy" @click="backup">
        Back up now
      </button>
      <button
        v-if="status?.present"
        type="button"
        class="danger"
        :disabled="busy"
        @click="restore()"
        @blur="confirming = false"
      >
        {{ confirming ? "Click again to restore" : "Restore original textures now" }}
      </button>
      <button v-if="offerForce" type="button" class="danger" :disabled="busy" @click="restore(true)">
        Restore anyway
      </button>
    </div>
    <p v-if="confirming" class="small muted">
      This writes the original robe files into the game folder, replacing whichever robe is installed.
    </p>
    <p v-if="offerForce" class="small muted">
      "Restore anyway" also replaces robe files another tool changed.
    </p>
    <p v-if="busy" class="small muted">Working…</p>
    <p v-if="message" class="small" :class="message.kind">{{ message.text }}</p>
    <AdoptPanel
      v-if="status && status.adopt !== 'none'"
      :status="status"
      @changed="(s) => (status = s)"
      @done="adopted"
    />
  </div>
</template>

<style scoped>
.row.wrap {
  flex-wrap: wrap;
}
</style>
