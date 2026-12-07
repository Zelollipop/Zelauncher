<script setup lang="ts">
// Folder input with live (debounced, read-only) validation and a native Browse dialog.
import { ref, watch, onBeforeUnmount } from "vue";
import { api, errorText, type DirCheck } from "../api";

const props = defineProps<{ kind: "game" | "save"; label: string; initial?: string | null }>();
const emit = defineEmits<{ change: [check: DirCheck | null] }>();

const text = ref(props.initial ?? "");
const check = ref<DirCheck | null>(null);
const busy = ref(false);
let timer: ReturnType<typeof setTimeout> | undefined;
let seq = 0;
let skipWatch = false;

async function validate(path: string) {
  const mine = ++seq;
  if (!path.trim()) {
    check.value = null;
    emit("change", null);
    return;
  }
  busy.value = true;
  try {
    const c = props.kind === "game" ? await api.checkGameDir(path.trim()) : await api.checkSaveDir(path.trim());
    if (mine !== seq) return; // a newer edit superseded this one
    check.value = c;
    emit("change", c);
  } catch (e) {
    if (mine === seq) check.value = { ok: false, path, message: errorText(e) };
  } finally {
    if (mine === seq) busy.value = false;
  }
}

watch(text, (v) => {
  clearTimeout(timer);
  if (skipWatch) {
    skipWatch = false;
    return;
  }
  timer = setTimeout(() => validate(v), 250);
});
onBeforeUnmount(() => clearTimeout(timer));
if (text.value) validate(text.value);

async function browse() {
  try {
    const c = props.kind === "game" ? await api.pickGameDir() : await api.pickSaveDir();
    if (!c) return;
    clearTimeout(timer);
    seq++;
    skipWatch = text.value !== c.path; // already validated by the dialog command
    text.value = c.path;
    check.value = c;
    emit("change", c);
  } catch (e) {
    check.value = { ok: false, path: text.value, message: errorText(e) };
  }
}
</script>

<template>
  <div>
    <label>{{ label }}</label>
    <div class="row">
      <input class="grow mono" type="text" v-model="text" spellcheck="false" autocomplete="off" />
      <button type="button" @click="browse">Browse…</button>
    </div>
    <div class="status" :class="check ? (check.ok ? 'ok' : 'bad') : 'muted'">
      <template v-if="busy">Checking…</template>
      <template v-else-if="check">{{ check.ok ? "✓ " : "✗ " }}{{ check.message }}</template>
    </div>
  </div>
</template>
