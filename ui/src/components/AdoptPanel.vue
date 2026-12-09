<script setup lang="ts">
// Keeping a robe mod that was installed by hand before Zelauncher: save it, let Steam put the
// original files back, then add the saved robe to the list and install it again.
import { onMounted, ref } from "vue";
import { api, errorText, type AdoptResult, type VanillaStatus } from "../api";
import { loadRobes } from "../store";

const props = defineProps<{ status?: VanillaStatus | null }>();
const emit = defineEmits<{ changed: [status: VanillaStatus]; done: [result: AdoptResult] }>();

const status = ref<VanillaStatus | null>(props.status ?? null);
const busy = ref(false);
const error = ref("");
const unknownBuild = ref(false);
const name = ref("My robe");
const confirmDiscard = ref(false);
const result = ref<AdoptResult | null>(null);

onMounted(async () => {
  if (status.value) return;
  try {
    status.value = await api.vanillaStatus(false);
  } catch (e) {
    error.value = errorText(e);
  }
});

async function run(p: () => Promise<VanillaStatus>) {
  error.value = "";
  busy.value = true;
  try {
    status.value = await p();
    emit("changed", status.value);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

const keep = () => run(api.adoptCapture);

async function discard() {
  if (!confirmDiscard.value) {
    confirmDiscard.value = true;
    return;
  }
  confirmDiscard.value = false;
  await run(api.adoptDiscard);
}

async function finish(allowUnknown = false) {
  error.value = "";
  unknownBuild.value = false;
  busy.value = true;
  try {
    result.value = await api.adoptFinish(name.value, allowUnknown);
    await loadRobes();
    status.value = await api.vanillaStatus(false);
    emit("changed", status.value);
    emit("done", result.value);
  } catch (e) {
    error.value = errorText(e);
    unknownBuild.value = error.value.includes("not known to this version");
  } finally {
    busy.value = false;
  }
}

const VERIFY = "Steam → Journey → Properties → Installed Files → Verify integrity of game files";
</script>

<template>
  <div class="stack adopt">
    <template v-if="result">
      <p class="ok">
        {{ result.name }} was added to your robes{{ result.installed ? " and installed in the game again" : "" }}.
      </p>
      <p v-if="result.install_error" class="small bad">It could not be installed: {{ result.install_error }}</p>
      <p v-if="result.warnings.length" class="small muted">Left out: {{ result.warnings.join("; ") }}</p>
    </template>

    <template v-else-if="status?.adopt === 'possible'">
      <p class="small">
        Another robe mod is installed in Journey. Zelauncher needs the game's original robe files once, so that
        it can always put them back. Your robe can be kept:
      </p>
      <ol class="small steps">
        <li><strong>Keep my robe</strong>: Zelauncher saves a copy of it (the game is not changed).</li>
        <li>{{ VERIFY }}. This puts the original files back.</li>
        <li>Come back and click <strong>Finish</strong>: your robe is added to the robe list and installed again.</li>
      </ol>
      <div class="row">
        <button type="button" class="primary" :disabled="busy" @click="keep">Keep my robe</button>
      </div>
    </template>

    <template v-else-if="status?.adopt === 'saved'">
      <p class="small">
        Your robe is saved. Now: <strong>{{ VERIFY }}</strong>. When Steam is done, give your robe a name and
        click Finish.
      </p>
      <div>
        <label for="adopt-name">Name</label>
        <input id="adopt-name" v-model="name" type="text" maxlength="64" :disabled="busy" />
      </div>
      <div class="row wrap">
        <button type="button" class="primary" :disabled="busy || !name.trim()" @click="finish()">Finish</button>
        <button v-if="unknownBuild" type="button" :disabled="busy" @click="finish(true)">
          Back up this build and finish
        </button>
        <button type="button" class="link" :disabled="busy" @click="discard" @blur="confirmDiscard = false">
          {{ confirmDiscard ? "Click again to discard it" : "Discard the saved robe" }}
        </button>
      </div>
    </template>

    <p v-if="busy" class="small muted">Working…</p>
    <p v-if="error" class="small bad">{{ error }}</p>
  </div>
</template>

<style scoped>
.steps {
  margin: 0;
  padding-left: 1.4em;
}

.steps li + li {
  margin-top: 0.3em;
}

.row.wrap {
  flex-wrap: wrap;
}
</style>
