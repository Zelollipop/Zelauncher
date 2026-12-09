<script setup lang="ts">
// Port of arckoor's editor/SymbolSelect.vue (the glyph-font symbol, random symbol with a 0.3 s fade).
import { ref } from "vue";
import { store, setSymbol } from "../../store";
import { randomInt, wrap } from "../../util";
import { theme } from "../../theme";
import EditorLayout from "./Layout.vue";
import WayfarerSymbol from "../WayfarerSymbol.vue";

const emit = defineEmits<{ returnToOverview: [] }>();
const fading = ref(false);

function changeSymbol(mode: number) {
  setSymbol(wrap(0, 20, store.save.symbol + (mode === 0 ? -1 : 1)));
}

function randomSymbol() {
  let r = store.save.symbol;
  do {
    r = randomInt(0, 20);
  } while (r === store.save.symbol);
  fading.value = true;
  setTimeout(() => {
    setSymbol(r);
    emit("returnToOverview");
  }, 300);
}
</script>

<template>
  <div class="title">Symbol {{ store.save.symbol }}</div>
  <EditorLayout @left-arrow="changeSymbol(0)" @right-arrow="changeSymbol(1)">
    <template #innerEditorContent>
      <div class="glyphDisplay bigGlyph" :class="{ fade: fading }">
        <WayfarerSymbol :symbol="store.save.symbol" />
      </div>
    </template>
  </EditorLayout>
  <div class="button-container">
    <div :class="theme.background + ' cursorPointer button'" @click="randomSymbol">Random Symbol</div>
  </div>
</template>

<style scoped>
@keyframes fade-out {
  0% { opacity: 1; }
  100% { opacity: 0; }
}

.title,
.button-container {
  display: flex;
  justify-content: center;
  margin-bottom: 2.5vh;
}

.bigGlyph {
  display: flex;
  justify-content: center;
  font-size: min(230px, 45vw, 30vh);
}

.fade {
  animation: fade-out 0.3s;
  opacity: 0;
}

.button-container {
  align-items: center;
  margin: 2.5vh 0 0;
  font-size: var(--font-size--section);
}

.button {
  padding: 5px 10px;
}
</style>
