<script setup lang="ts">
// "Add a robe": 1. pick a mod folder or .dds files, 2. see what each file is used for,
// 3. name, author and icon. Dialogs open in Rust; the files are checked against the original
// textures (a backup of them is made first, reading the game only).
import { computed, ref } from "vue";
import { api, errorText, ICON_GUIDELINES, type ImportReport } from "../api";
import Modal from "./Modal.vue";
import AdoptPanel from "./AdoptPanel.vue";
import { store } from "../store";

const emit = defineEmits<{ close: []; added: [id: string] }>();

const step = ref<1 | 2 | 3>(1);
const busy = ref(false);
const error = ref("");
const unknownBuild = ref(false);
// The game has a robe mod installed by hand, so the original textures cannot be backed up yet.
const foreignRobe = ref(false);
const report = ref<ImportReport | null>(null);
const name = ref("");
const author = ref("");
const customIcon = ref<string | null>(null);
const lastKind = ref<"folder" | "files">("folder");

const counts = computed(() => {
  const c = { used: 0, unchanged: 0, ignored: 0, error: 0 };
  for (const f of report.value?.findings ?? []) c[f.status]++;
  return c;
});
const icon = computed(() => customIcon.value ?? report.value?.icon ?? null);

async function pick(kind: "folder" | "files", allowUnknown = false) {
  error.value = "";
  unknownBuild.value = false;
  foreignRobe.value = false;
  lastKind.value = kind;
  busy.value = true;
  try {
    const r = await api.robeImportPick(kind, store.save.robe, allowUnknown);
    if (!r) return;
    report.value = r;
    name.value = r.suggested_name;
    customIcon.value = null;
    step.value = 2;
  } catch (e) {
    error.value = errorText(e);
    unknownBuild.value = error.value.includes("not known to this version");
    foreignRobe.value = error.value.includes("another robe mod");
  } finally {
    busy.value = false;
  }
}

async function chooseIcon() {
  error.value = "";
  try {
    const url = await api.robeImportIcon();
    if (url) customIcon.value = url;
  } catch (e) {
    error.value = errorText(e);
  }
}

async function clearIcon() {
  customIcon.value = null;
  await api.robeImportIcon(true).catch(() => {});
}

async function commit() {
  error.value = "";
  busy.value = true;
  try {
    emit("added", await api.robeImportCommit(name.value, author.value));
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function close() {
  void api.robeImportCancel().catch(() => {});
  emit("close");
}

const mark = { used: "✓", unchanged: "=", ignored: "–", error: "✗" } as const;
const STEPS = ["Choose the files", "Check them", "Name and icon"];
</script>

<template>
  <Modal title="Add a robe" wide solid @close="close">
    <ol class="steps small" aria-label="Steps">
      <li v-for="(s, i) in STEPS" :key="s" :class="{ current: step === i + 1, done: step > i + 1 }">{{ s }}</li>
    </ol>
    <!-- 1. Source -->
    <div v-if="step === 1" class="stack">
      <p>Choose a robe mod folder, or one or more <span class="mono">.dds</span> textures.</p>
      <p class="small muted">
        A mod folder holds <span class="mono">Wads/</span> and/or <span class="mono">Textures/Bin/</span>
        (also <span class="mono">Bin/</span>, <span class="mono">Textures-bin/</span> or <span class="mono">Data/…</span>). Loose textures are
        matched by their file name, e.g. <span class="mono">ClothPlayerAtlasWhite1ClothPlayerAtlasWhite1.dds</span>.
        Your files are only read; the game is not changed here.
      </p>
      <div class="row">
        <button type="button" class="primary" :disabled="busy" @click="pick('folder')">Choose a mod folder…</button>
        <button type="button" :disabled="busy" @click="pick('files')">Choose .dds files…</button>
      </div>
      <p v-if="busy" class="small muted">Checking the files against the original textures…</p>
      <template v-if="unknownBuild">
        <p class="small">
          If you have not modded the game yourself, you can back up this build's textures as they are now.
        </p>
        <button type="button" :disabled="busy" @click="pick(lastKind, true)">Back up this build and continue</button>
      </template>
      <AdoptPanel v-if="foreignRobe" @done="error = ''" />
    </div>

    <!-- 2. Report -->
    <div v-else-if="step === 2 && report" class="stack">
      <p class="small muted mono">{{ report.source }}</p>
      <ul class="findings small">
        <li v-for="f in report.findings" :key="f.file + f.status" :class="f.status">
          <span class="mark">{{ mark[f.status] }}</span>
          <span class="file mono">{{ f.file }}</span>
          <span v-if="f.texture" class="muted"> · {{ f.texture }}</span>
          <span v-if="f.status === 'unchanged'" class="muted"> · same as the original</span>
          <div v-if="f.note" class="note">{{ f.note }}</div>
        </li>
        <li v-if="!report.findings.length" class="muted">No textures found.</li>
      </ul>
      <p v-if="report.usable" class="ok">
        {{ report.usable }} texture{{ report.usable === 1 ? "" : "s" }} will be replaced. For the
        {{ report.red && report.white ? "red and white robes" : report.white ? "white robe" : "red robe" }}.
        <span v-if="counts.error" class="bad">{{ counts.error }} file{{ counts.error === 1 ? " is" : "s are" }} left out.</span>
      </p>
      <p v-else class="bad">
        Nothing usable was found: no texture here differs from the original and matches its size and format.
      </p>
      <div class="row">
        <button type="button" class="link" @click="step = 1">Back</button>
        <span class="grow" />
        <button type="button" class="primary" :disabled="!report.usable" @click="step = 3">Next</button>
      </div>
    </div>

    <!-- 3. Name and icon -->
    <div v-else-if="step === 3" class="stack">
      <div class="row top">
        <div class="grow stack">
          <div>
            <label for="robe-name">Name</label>
            <input id="robe-name" v-model="name" type="text" maxlength="64" placeholder="e.g. Desert Bloom" />
          </div>
          <div>
            <label for="robe-author">Author (optional)</label>
            <input id="robe-author" v-model="author" type="text" maxlength="64" />
          </div>
        </div>
        <div class="iconBox">
          <img v-if="icon" :src="icon" alt="Robe icon" class="icon" @dragstart.prevent />
          <button v-if="!customIcon" type="button" class="link small" @click="chooseIcon">Use my own picture…</button>
          <button v-else type="button" class="link small" @click="clearIcon">Use the rendered icon</button>
        </div>
      </div>
      <ul class="guide small muted">
        <li v-for="g in ICON_GUIDELINES" :key="g">{{ g }}</li>
      </ul>
      <div class="row">
        <button type="button" class="link" @click="step = 2">Back</button>
        <span class="grow" />
        <button type="button" class="primary" :disabled="busy || !name.trim()" @click="commit">Add robe</button>
      </div>
    </div>

    <p v-if="error" class="bad small">{{ error }}</p>
  </Modal>
</template>

<style scoped>
.steps {
  display: flex;
  gap: 1.4em;
  list-style: none;
  margin: 0 0 0.9rem;
  padding: 0;
}

.steps li {
  opacity: 0.5;
}

.steps li.done {
  opacity: 0.75;
}

.steps li.current {
  opacity: 1;
  text-decoration: underline;
  text-underline-offset: 0.25em;
}

.findings {
  list-style: none;
  margin: 0;
  padding: 0.4rem 0.6rem;
  max-height: 38vh;
  overflow-y: auto;
  background: rgba(0, 0, 0, 0.2);
  border-radius: 5px;
}

.findings li {
  padding: 0.15em 0;
}

.mark {
  display: inline-block;
  width: 1.3em;
}

.used .mark { color: var(--ok); }
.error .mark, .error .note { color: var(--bad); }
.ignored, .unchanged { opacity: 0.75; }

.note {
  padding-left: 1.3em;
  font-size: 0.92em;
}

.file {
  font-size: 0.9em;
}

.row.top {
  align-items: flex-start;
}

.iconBox {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.3rem;
}

.icon {
  width: 96px;
  height: 96px;
  object-fit: contain;
}

.guide {
  margin: 0;
  padding-left: 1.1em;
}
</style>
