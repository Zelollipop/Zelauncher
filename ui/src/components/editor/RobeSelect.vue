<script setup lang="ts">
// Port of arckoor's editor/RobeSelect.vue.
import { ref, computed } from "vue";
import { store, setRobe, activeRobe } from "../../store";
import { robeImages } from "../../images";
import { previewUrl, robeInfo } from "../../api";
import { wrap } from "../../util";
import { theme } from "../../theme";
import EditorLayout from "./Layout.vue";
import RobeCloth from "./RobeCloth.vue";
import RobeGrid from "./RobeGrid.vue";

const curtainsAvailable = ref(true);
const robe = computed(() => store.save.robe);
const label = computed(() => {
  const r = robeInfo(robe.value);
  return `${r.color === "red" ? "Red" : "White"} Robe · Tier ${r.tier}`;
});

// The custom robe's own banner for this tier (none when it leaves this tier's robe as it is), once
// the robe list has been loaded for the current tier.
const banner = computed(() => {
  const name = store.robesFor === robe.value ? activeRobe()?.banner : null;
  return name ? previewUrl(name) : null;
});

function changeRobe(mode: number) {
  let robeData = robe.value;
  if (mode !== 2) {
    const next = mode === 0 ? robeData - 1 : robeData + 1;
    robeData = robeData > 3 ? wrap(4, 6, next) : wrap(0, 3, next);
  } else {
    robeData = robeData ? (robeData > 3 ? robeData - 3 : robeData + 3) : 4;
  }
  setRobe(robeData);
}
</script>

<template>
  <div class="title">{{ label }}</div>
  <EditorLayout @left-arrow="changeRobe(0)" @right-arrow="changeRobe(1)">
    <template #innerEditorContent>
      <RobeCloth v-if="curtainsAvailable" :robe-data="robe" :src="banner" @failed="curtainsAvailable = false" />
      <img v-else class="robe" :src="banner ?? robeImages[robe]" alt="The currently selected Robe" @dragstart.prevent />
    </template>
  </EditorLayout>
  <div class="button-container">
    <div :class="theme.background + ' cursorPointer button'" @click="changeRobe(2)">Toggle Color</div>
  </div>
  <RobeGrid />
</template>

<style scoped>
.title {
  display: flex;
  justify-content: center;
  margin-bottom: 1.5vh;
}

/* Smaller than Arckoor's 40vh so the robe grid fits underneath (as RobeCloth). */
.robe {
  width: 15vh;
  height: 30vh;
}

.button-container {
  margin: 1.5vh 0;
  display: flex;
  justify-content: center;
  align-items: center;
  font-size: var(--font-size--section);
}

.button {
  padding: 5px 10px;
}
</style>
