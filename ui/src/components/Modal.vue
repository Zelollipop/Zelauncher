<script setup lang="ts">
// A Journey-styled dialog over the launcher. Escape or a click outside closes it (emits `close`).
import { onBeforeUnmount, onMounted } from "vue";

// `solid`: a solid frame and solid action buttons (see .solidButtons) instead of the dashed look.
const props = defineProps<{ title: string; wide?: boolean; solid?: boolean }>();
const emit = defineEmits<{ close: [] }>();

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") emit("close");
}
onMounted(() => document.addEventListener("keydown", onKey));
onBeforeUnmount(() => document.removeEventListener("keydown", onKey));
</script>

<template>
  <div class="backdrop" @click.self="emit('close')">
    <div class="dialog panel ui" :class="{ wide: props.wide, solid: props.solid, solidButtons: props.solid }" role="dialog" :aria-label="props.title">
      <div class="head">
        <h2>{{ props.title }}</h2>
        <button type="button" class="link close" title="Close" @click="emit('close')">✕</button>
      </div>
      <slot />
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(10, 6, 3, 0.45);
}

.dialog {
  width: min(560px, 92vw);
  max-height: 88vh;
  display: flex;
  flex-direction: column;
  background: rgba(30, 20, 12, 0.88);
  border: 2px dashed #ffffffb0;
}

.dialog.solid {
  border: 2px solid #ffffff70;
}

.dialog.wide {
  width: min(760px, 94vw);
}

.head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
}

.close {
  padding: 0 0.3em;
  font-size: var(--font-size--small);
}
</style>
