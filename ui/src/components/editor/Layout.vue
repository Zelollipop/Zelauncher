<script setup lang="ts">
// Port of arckoor's editor/Layout.vue: content between a random pair of hand-drawn arrows.
import { arrow } from "../../images";
import { randomInt } from "../../util";

const emit = defineEmits<{ leftArrow: []; rightArrow: [] }>();
const i = randomInt(0, 3);
const arrowL = arrow[0]![i];
const arrowR = arrow[1]![i];
</script>

<template>
  <div class="layout">
    <img :src="arrowL" alt="Previous Item" @click="emit('leftArrow')" @dragstart.prevent />
    <slot name="innerEditorContent" />
    <img :src="arrowR" alt="Next Item" @click="emit('rightArrow')" @dragstart.prevent />
  </div>
</template>

<style scoped>
img:hover {
  transform: scale(1.15);
  transition: transform 0.2s;
}

img {
  transition: transform 0.2s;
  width: 130px;
  height: 130px;
  cursor: pointer;
  max-width: calc(100vw / 5);
  max-height: 14vh;
}

.layout {
  justify-content: center;
  width: 100%;
  align-items: center;
  display: flex;
  flex-direction: row;
  gap: 30px;
}
</style>
