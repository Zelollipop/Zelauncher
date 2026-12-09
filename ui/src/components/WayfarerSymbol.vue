<script setup lang="ts">
// One wayfarer symbol (0–20), 1em square in the current text colour, like the glyph font it replaces.
import { computed } from "vue";
import { SYMBOL_PATHS } from "../symbols";

const props = defineProps<{ symbol: number }>();
const d = computed(() => SYMBOL_PATHS[props.symbol] ?? "");
</script>

<template>
  <svg class="symbol" viewBox="0 0 64 64" aria-hidden="true"><path :d="d" /></svg>
</template>

<style scoped>
.symbol {
  display: block;
  width: 1em;
  height: 1em;
  fill: currentColor;
}
</style>
