<script setup lang="ts">
// Launch pipeline: check → robe → save → start, each shown as it runs. A step that needs consent
// stops with a button; once Journey has started, the launcher closes.
import { ref } from "vue";
import { api, errorText, type StepResult } from "../api";
import { store } from "../store";
import AdoptPanel from "./AdoptPanel.vue";
import Modal from "./Modal.vue";

type Key = "check" | "robe" | "save" | "start";
const STEPS: { key: Key; label: string }[] = [
  { key: "check", label: "Check" },
  { key: "robe", label: "Robe" },
  { key: "save", label: "Save" },
  { key: "start", label: "Journey" },
];
const ACTIONS: Record<string, string> = {
  ignore_account: "Launch anyway",
  force_robe: "Replace them",
  allow_unknown: "Back up this build and continue",
  adopt_robe: "Keep my robe…",
};

const emit = defineEmits<{ done: [] }>();
const results = ref<Partial<Record<Key, StepResult | "running">>>({});
const current = ref<Key | null>(null);
const busy = ref(false);
const opts = { ignoreAccount: false, force: false, allowUnknown: false };

async function step(key: Key, run: () => Promise<StepResult>): Promise<boolean> {
  current.value = key;
  results.value[key] = "running";
  let r: StepResult;
  try {
    r = await run();
  } catch (e) {
    r = { status: "failed", detail: errorText(e), action: null };
  }
  results.value[key] = r;
  return r.status === "ok";
}

/** Run (or continue) the pipeline from the first step that has not succeeded. */
async function run() {
  if (busy.value) return;
  busy.value = true;
  const save = { ...store.save };
  const done = (k: Key) => {
    const r = results.value[k];
    return typeof r === "object" && r.status === "ok";
  };
  try {
    if (!done("check") && !(await step("check", () => api.launchCheck(opts.ignoreAccount)))) return;
    if (!done("robe") && !(await step("robe", () => api.launchRobe(save, opts.force, opts.allowUnknown)))) return;
    if (!done("save") && !(await step("save", () => api.launchSave(save)))) return;
    if (!(await step("start", () => api.launchStart()))) return;
    current.value = null;
    setTimeout(() => void api.windowClose().catch(() => {}), 1500);
  } finally {
    busy.value = false;
  }
}

// The game has a robe mod installed by hand: keeping it is a few steps, in a dialog.
const adopting = ref(false);
function adopted() {
  adopting.value = false;
  void run();
}

function consent(action: string) {
  if (action === "adopt_robe") {
    adopting.value = true;
    return;
  }
  if (action === "ignore_account") opts.ignoreAccount = true;
  if (action === "force_robe") opts.force = true;
  if (action === "allow_unknown") opts.allowUnknown = true;
  void run();
}

function start() {
  results.value = {};
  Object.assign(opts, { ignoreAccount: false, force: false, allowUnknown: false });
  void run();
}
defineExpose({ start });

const icon = (r: StepResult | "running" | undefined) =>
  r === undefined ? "·" : r === "running" ? "…" : r.status === "ok" ? "✓" : r.status === "blocked" ? "!" : "✗";
const last = () => {
  const k = current.value;
  const r = k ? results.value[k] : results.value.start;
  return typeof r === "object" ? r : null;
};
</script>

<template>
  <div class="launch ui">
    <ol class="steps">
      <li
        v-for="s in STEPS"
        :key="s.key"
        :class="typeof results[s.key] === 'object' ? (results[s.key] as StepResult).status : results[s.key] ? 'running' : 'todo'"
        :title="typeof results[s.key] === 'object' ? (results[s.key] as StepResult).detail : ''"
      >
        <span class="mark">{{ icon(results[s.key]) }}</span> {{ s.label }}
      </li>
    </ol>
    <p v-if="last()" class="detail" :class="last()!.status">{{ last()!.detail }}</p>
    <p v-if="results.start && typeof results.start === 'object' && results.start.status === 'ok'" class="detail">
      Have a good journey. Closing…
    </p>
    <div v-if="last()?.status !== 'ok' && !busy" class="row">
      <button v-if="last()?.action" type="button" class="primary" @click="consent(last()!.action!)">
        {{ ACTIONS[last()!.action!] }}
      </button>
      <button v-else-if="last()?.status === 'failed'" type="button" @click="start">Try again</button>
      <button type="button" class="link" @click="emit('done')">Close</button>
    </div>
    <Modal v-if="adopting" title="Keep my robe" @close="adopting = false">
      <AdoptPanel @done="adopted" />
    </Modal>
  </div>
</template>

<style scoped>
.launch {
  display: flex;
  flex-direction: column;
  align-items: center;
  margin-top: 0.6vh;
  max-width: 80%;
}

.steps {
  display: flex;
  gap: 1.6em;
  list-style: none;
  margin: 0;
  padding: 0;
  font-size: var(--font-size--small);
}

.steps li {
  opacity: 0.55;
}

.steps li.running,
.steps li.ok,
.steps li.blocked,
.steps li.failed {
  opacity: 1;
}

.ok .mark { color: var(--ok); }
.failed .mark { color: var(--bad); }
.blocked .mark { color: #ffe39a; }

.detail {
  font-size: var(--font-size--small);
  text-align: center;
  margin: 0.4em 0 0;
}

.detail.failed { color: var(--bad); }
.detail.blocked { color: #ffe39a; }

.row {
  margin-top: 0.4em;
  font-size: var(--font-size--small);
}
</style>
