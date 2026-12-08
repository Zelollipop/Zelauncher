<script setup lang="ts">
// Port of arckoor's editor/LevelSelect.vue.
import { computed } from "vue";
import { store, setLevel, levelName } from "../../store";
import { levelArt } from "../../images";
import { wrap } from "../../util";
import EditorLayout from "./Layout.vue";

const level = computed(() => store.save.level);

function changeLevel(mode: number) {
  setLevel(wrap(1, 11, level.value + (mode === 0 ? -1 : 1)));
}
</script>

<template>
  <div class="title">{{ level + " - " + levelName(level) }}</div>
  <EditorLayout @left-arrow="changeLevel(0)" @right-arrow="changeLevel(1)">
    <template #innerEditorContent>
      <picture>
        <source :srcset="levelArt.avif[level]" type="image/avif" />
        <img :src="levelArt.webp[level]" alt="The currently selected Level" @dragstart.prevent />
      </picture>
    </template>
  </EditorLayout>
</template>

<style scoped>
.title {
  display: flex;
  justify-content: center;
  margin-bottom: 3vh;
}

/* Arckoor: 40% wide, at least 400 px. Here also capped by the window height so it never needs scrolling. */
picture {
  width: min(40vw, 92vh);
  min-width: min(400px, 60vw);
  display: flex;
}

picture > img {
  width: calc(100% - 8px);
  max-height: 52vh;
  object-fit: cover;
  border: 4px dashed #ffffff;
}
</style>
