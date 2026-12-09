<script setup lang="ts">
// Port of arckoor's editor/ScarfSelect.vue (two-layer scarf, greyscale underlay, 6 px thumb).
// The recommendation is the longest scarf possible when *entering* the level (nathanj's tables, with
// the row chosen by the generated save's symbol count), and is marked on the scarf.
import { computed } from "vue";
import { store, setScarf, currentMax, levelName, activeRobe } from "../../store";
import { previewUrl, robeInfo } from "../../api";

const color = computed(() => robeInfo(store.save.robe).color);
const max = computed(() => currentMax());
const scarfClass = computed(() => (color.value === "red" ? "red" : "white"));
// The chosen robe's own scarf, when it changes it (an approximation of the look in game).
const customScarf = computed(() => {
  const name = activeRobe()?.scarf;
  return name ? { backgroundImage: `url("${previewUrl(name)}")` } : {};
});
</script>

<template>
  <div class="container">
    <div>Scarf Length - {{ store.save.scarf }}</div>
    <div class="scarfContainer">
      <div
        :class="'scarf activeScarf ' + scarfClass"
        :style="{ width: (store.save.scarf / 30) * 100 + '%', ...customScarf }"
      />
      <div :class="'scarf inactiveScarf ' + scarfClass" :style="customScarf" />
      <div class="maxMark" :style="{ left: (max / 30) * 100 + '%' }" title="Longest possible at the start of this level" />
      <input
        type="range"
        min="0"
        max="30"
        :value="store.save.scarf"
        class="cursorPointer"
        @input="setScarf(parseInt(($event.target as HTMLInputElement).value))"
      />
    </div>
    <div class="recommendation">
      Longest scarf possible when entering {{ levelName(store.save.level) }} with a
      {{ color === "red" ? "Red" : "White" }} Robe: {{ max }}
    </div>
    <div v-if="store.save.scarf > max" class="note">
      Longer than the game allows at the start of this level.
    </div>
    <div v-else-if="store.save.scarf < max" class="note">
      <span class="cursorPointer reset" @click="setScarf(max)">Use the longest ({{ max }})</span>
    </div>
  </div>
</template>

<style scoped>
.container {
  align-items: center;
  display: flex;
  flex-direction: column;
  width: 100%;
}

.scarfContainer {
  margin-top: 6vh;
  margin-bottom: 4vh;
  height: min(94px, 11vh);
  max-width: 60%;
  position: relative;
  aspect-ratio: 1020/47;
}

.scarf {
  height: 100%;
  background-repeat: no-repeat;
  background-position: top left;
  background-size: cover;
  position: absolute;
  top: 0px;
  left: 0px;
}

.red {
  background-image: url(../../assets/arckoor/images/scarf/red.png);
}

.white {
  background-image: url(../../assets/arckoor/images/scarf/white.png);
}

.activeScarf {
  z-index: 2;
  width: 0%;
}

.inactiveScarf {
  z-index: 1;
  filter: grayscale();
  width: 100%;
}

.maxMark {
  position: absolute;
  z-index: 3;
  top: -18px;
  bottom: -18px;
  width: 0;
  border-left: 3px dashed #ffffffcc;
  pointer-events: none;
}

input {
  z-index: 4;
  width: 100%;
  height: 100%;
  background-color: transparent;
  position: absolute;
  appearance: none;
  -webkit-appearance: none;
  margin: 0;
}

input::-webkit-slider-thumb {
  width: 6px;
  height: calc(min(94px, 11vh) + 26px);
  background-color: white;
  appearance: none;
  -webkit-appearance: none;
}

input::-moz-range-thumb {
  width: 6px;
  height: calc(min(94px, 11vh) + 26px);
  background-color: white;
}

.recommendation {
  display: flex;
  justify-content: center;
  font-size: var(--font-size--section);
  padding: 1vh 0 1.5vh;
  max-width: 70%;
  text-align: center;
}

.note {
  font-size: var(--font-size--subscript);
  max-width: 60%;
  text-align: center;
  opacity: 0.9;
}

.reset {
  text-decoration: underline dashed;
}
</style>
