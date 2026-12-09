<script setup lang="ts">
// Port of arckoor's editor/RobeSelect.vue.
import { ref, computed, nextTick, onBeforeUnmount, onMounted, watch } from "vue";
import { store, setRobe, activeRobe } from "../../store";
import { robeImages } from "../../images";
import { previewUrl, robeInfo } from "../../api";
import { wrap } from "../../util";
import { theme } from "../../theme";
import EditorLayout from "./Layout.vue";
import RobeCloth from "./RobeCloth.vue";
import RobeGrid from "./RobeGrid.vue";

const curtainsAvailable = ref(true);
// With more robes than one row holds, a smaller banner leaves room for two rows of them: at most
// 20vh, less on short windows (down to the arrows' height) so the rows stay clear of the footer.
const compact = ref(false);
const clothH = ref<number | null>(null);
const titleEl = ref<HTMLElement | null>(null);
const grid = ref<InstanceType<typeof RobeGrid> | null>(null);
function fit() {
  const title = titleEl.value;
  const gridEl = grid.value?.$el as HTMLElement | undefined;
  const content = title?.parentElement;
  if (!compact.value || !title || !gridEl || !content) {
    clothH.value = null;
    return;
  }
  const vh = window.innerHeight / 100;
  const current = clothH.value ?? 20 * vh;
  // Height the page needs with the tiles cut to their two reserved rows (the rest scrolls).
  const tiles = gridEl.querySelector<HTMLElement>(".tiles");
  const g = gridEl.getBoundingClientRect();
  const t = tiles?.getBoundingClientRect();
  const twoRows = tiles ? Math.min(tiles.scrollHeight, parseFloat(getComputedStyle(tiles).minHeight) || tiles.scrollHeight) : 0;
  const gridNeeds = t ? t.top - g.top + twoRows + (g.bottom - t.bottom) : g.height;
  const used = g.top + gridNeeds - title.getBoundingClientRect().top;
  const next = Math.floor(Math.max(14 * vh, Math.min(20 * vh, current + content.clientHeight - used)));
  // Settles in a step or two (the arrows set a floor on the row's height).
  if (clothH.value === null || Math.abs(next - current) >= 1) {
    clothH.value = next;
    void nextTick(fit);
  }
}
const clothStyle = computed(() => (clothH.value ? { "--cloth-h": `${clothH.value}px` } : {}));
const imgStyle = computed(() => (clothH.value ? { width: `${clothH.value / 2}px`, height: `${clothH.value}px` } : {}));
watch(compact, () => {
  clothH.value = null;
  void nextTick(fit);
});
// After the grid has measured its rows for the new size (its observer runs after the first frame).
const onResize = () => requestAnimationFrame(() => requestAnimationFrame(fit));
onMounted(() => window.addEventListener("resize", onResize));
onBeforeUnmount(() => window.removeEventListener("resize", onResize));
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
  <div ref="titleEl" class="title" :class="{ compact }">{{ label }}</div>
  <EditorLayout @left-arrow="changeRobe(0)" @right-arrow="changeRobe(1)">
    <template #innerEditorContent>
      <RobeCloth
        v-if="curtainsAvailable"
        :robe-data="robe"
        :src="banner"
        :style="clothStyle"
        @failed="curtainsAvailable = false"
      />
      <img v-else class="robe" :style="imgStyle" :src="banner ?? robeImages[robe]" alt="The currently selected Robe" @dragstart.prevent />
    </template>
  </EditorLayout>
  <div class="button-container" :class="{ compact }">
    <div :class="theme.background + ' cursorPointer button'" @click="changeRobe(2)">Toggle Color</div>
  </div>
  <RobeGrid ref="grid" @wraps="compact = $event" />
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

.title.compact {
  margin-bottom: 0.5vh;
}

.button-container.compact {
  margin: 0.8vh 0;
}
</style>
