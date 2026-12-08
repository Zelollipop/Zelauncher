<script setup lang="ts">
// Slim title bar for Linux, where the native GTK one is tall and out of place. Drag to move,
// double-click to maximize; edge resizing is handled by the window itself (tao).
import { api } from "../api";

function onDown(e: MouseEvent) {
  if (e.button !== 0 || e.detail > 1 || (e.target as HTMLElement).closest("button")) return;
  void api.windowDrag().catch(() => {});
}
const maximize = () => void api.windowToggleMaximize().catch(() => {});
</script>

<template>
  <header class="titlebar" @mousedown="onDown" @dblclick.self="maximize">
    <span class="title" @dblclick="maximize">Zelauncher 2.0</span>
    <div class="buttons">
      <button type="button" title="Minimize" aria-label="Minimize" @click="api.windowMinimize()">
        <svg viewBox="0 0 10 10"><path d="M1 5.5h8" /></svg>
      </button>
      <button type="button" title="Maximize" aria-label="Maximize" @click="maximize">
        <svg viewBox="0 0 10 10"><rect x="1.5" y="1.5" width="7" height="7" /></svg>
      </button>
      <button type="button" class="close" title="Close" aria-label="Close" @click="api.windowClose()">
        <svg viewBox="0 0 10 10"><path d="M2 2l6 6M8 2l-6 6" /></svg>
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  height: var(--titlebar);
  z-index: 100;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(20, 12, 6, 0.35);
  backdrop-filter: blur(6px);
  cursor: default;
}

.title {
  font-size: 15px;
  letter-spacing: 0.06em;
  opacity: 0.85;
}

.buttons {
  position: absolute;
  right: 4px;
  top: 0;
  height: 100%;
  display: flex;
  align-items: center;
  gap: 2px;
}

button {
  width: 30px;
  height: 20px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: none;
  border: none;
  border-radius: 4px;
  color: inherit;
  padding: 0;
  opacity: 0.8;
}

button:hover {
  opacity: 1;
  background: #eff2f52a;
}

button.close:hover {
  background: #c4412b;
}

svg {
  width: 10px;
  height: 10px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.2;
}
</style>
