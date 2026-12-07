<script setup lang="ts">
// Save targets: rename, change folders, remove, add manual ones.
import { ref } from "vue";
import { api, errorText, type Config, type DirCheck } from "../api";
import DirField from "./DirField.vue";

const props = defineProps<{ config: Config }>();
const emit = defineEmits<{ config: [c: Config] }>();

const error = ref("");
const editing = ref<string | null>(null);
const editLabel = ref("");
const adding = ref(false);
const newLabel = ref("");
const newDir = ref<DirCheck | null>(null);
const confirming = ref<string | null>(null);

async function run(p: Promise<Config>) {
  error.value = "";
  try {
    emit("config", await p);
    return true;
  } catch (e) {
    error.value = errorText(e);
    return false;
  }
}

function startEdit(id: string, label: string) {
  editing.value = id;
  editLabel.value = label;
}
async function saveLabel(id: string) {
  if (await run(api.accountUpdate(id, editLabel.value, null))) editing.value = null;
}
// Two-step removal (native confirm() is not reliable in every webview).
async function remove(id: string) {
  if (confirming.value !== id) {
    confirming.value = id;
    return;
  }
  confirming.value = null;
  await run(api.accountRemove(id));
}
async function add() {
  if (!newDir.value?.ok) return;
  if (await run(api.accountAdd(newLabel.value, [newDir.value.path]))) {
    adding.value = false;
    newLabel.value = "";
    newDir.value = null;
  }
}
</script>

<template>
  <div class="stack">
    <p v-if="!props.config.accounts.length" class="muted">No save targets yet.</p>
    <div v-for="a in props.config.accounts" :key="a.id" class="account">
      <div class="row">
        <div class="grow">
          <div v-if="editing === a.id" class="row">
            <input class="grow" type="text" v-model="editLabel" maxlength="64" @keyup.enter="saveLabel(a.id)" />
            <button type="button" class="primary" @click="saveLabel(a.id)">Save</button>
            <button type="button" class="link" @click="editing = null">Cancel</button>
          </div>
          <div v-else>
            <strong>{{ a.label }}</strong>
            <span class="muted small"> · {{ a.steam_account_id !== null ? "Steam account" : "custom" }}</span>
            <span v-if="a.id === props.config.active_account" class="ok small"> · selected</span>
            <span v-if="confirming === a.id" class="muted small"> · only removes it from Zelauncher, no file is deleted</span>
          </div>
          <div v-for="d in a.save_dirs" :key="d" class="mono muted">{{ d }}</div>
        </div>
        <template v-if="editing !== a.id">
          <button type="button" class="link" @click="startEdit(a.id, a.label)">Rename</button>
          <button type="button" class="danger" @click="remove(a.id)" @blur="confirming = null">
            {{ confirming === a.id ? "Click again to remove" : "Remove" }}
          </button>
        </template>
      </div>
    </div>

    <div v-if="adding" class="panel add">
      <label>Name</label>
      <input type="text" v-model="newLabel" maxlength="64" placeholder="e.g. altaccount_1" />
      <DirField kind="save" label="Save folder" @change="newDir = $event" />
      <div class="row">
        <button type="button" class="primary" :disabled="!newLabel.trim() || !newDir?.ok" @click="add">Add</button>
        <button type="button" class="link" @click="adding = false">Cancel</button>
      </div>
    </div>
    <button v-else type="button" @click="adding = true">+ Add a save target</button>
    <p v-if="error" class="bad small">{{ error }}</p>
  </div>
</template>

<style scoped>
.account { padding: 0.6rem 0; border-bottom: 1px solid #3a2f28; }
.add { background: var(--panel-2); }
.add > * + * { margin-top: 0.6rem; }
</style>
