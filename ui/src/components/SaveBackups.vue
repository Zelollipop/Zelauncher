<script setup lang="ts">
// Settings: each account's SAVE.BIN backups (newest first) with a two-step Restore.
import { onMounted, ref } from "vue";
import { api, errorText, type AccountBackups } from "../api";

const accounts = ref<AccountBackups[]>([]);
const confirming = ref<string | null>(null);
const message = ref<{ text: string; kind: "ok" | "bad" } | null>(null);
const open = ref<string | null>(null);

async function load() {
  try {
    accounts.value = await api.saveBackupsList();
    if (!open.value) open.value = accounts.value.find((a) => a.backups.length)?.account_id ?? null;
  } catch (e) {
    message.value = { text: errorText(e), kind: "bad" };
  }
}
onMounted(load);

const when = (ms: number) =>
  new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

async function restore(accountId: string, name: string) {
  const key = `${accountId}/${name}`;
  if (confirming.value !== key) {
    confirming.value = key;
    return;
  }
  confirming.value = null;
  message.value = null;
  try {
    message.value = { text: `Restored. ${await api.saveBackupRestore(accountId, name)}`, kind: "ok" };
    await load();
  } catch (e) {
    message.value = { text: errorText(e), kind: "bad" };
  }
}
</script>

<template>
  <div class="stack">
    <p class="small">
      Before Zelauncher replaces a SAVE.BIN, it keeps a copy (the last 20 per account). Restoring one puts it back into
      the account's save folders; the save it replaces is kept too.
    </p>
    <div v-for="a in accounts" :key="a.account_id">
      <button type="button" class="link head" @click="open = open === a.account_id ? null : a.account_id">
        {{ open === a.account_id ? "▾" : "▸" }} {{ a.label }}
        <span class="muted small">· {{ a.backups.length }} backup{{ a.backups.length === 1 ? "" : "s" }}</span>
      </button>
      <ul v-if="open === a.account_id && a.backups.length" class="list small">
        <li v-for="b in a.backups" :key="b.name" class="row">
          <span class="grow">
            {{ when(b.time_ms) }}
            <span class="muted">· {{ b.summary ?? "unreadable save" }} · {{ b.kind === "steam" ? "Steam" : "local" }} folder</span>
          </span>
          <button type="button" @click="restore(a.account_id, b.name)" @blur="confirming = null">
            {{ confirming === `${a.account_id}/${b.name}` ? "Click again to restore" : "Restore" }}
          </button>
        </li>
      </ul>
      <p v-else-if="open === a.account_id" class="small muted list">No backups yet.</p>
    </div>
    <p v-if="message" class="small" :class="message.kind">{{ message.text }}</p>
  </div>
</template>

<style scoped>
.head {
  padding: 0.2em 0;
}

.list {
  list-style: none;
  margin: 0.3rem 0 0;
  padding: 0 0 0 1.2em;
  max-height: 16rem;
  overflow-y: auto;
}

.list li {
  padding: 0.2em 0;
}

.list button {
  padding: 0.1em 0.6em;
}
</style>
