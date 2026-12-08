<script setup lang="ts">
// Port of arckoor's editor/Overview.vue. Each block shows the current choice large (an icon for level and
// robe, the number, the glyph) with its category in small type underneath.
import { computed } from "vue";
import { theme } from "../../theme";
import { store, levelName, activeRobe, robeColor } from "../../store";
import { robeIcon, robeInfo } from "../../api";
import { levelArt, levelIcons, robeIcons } from "../../images";

const emit = defineEmits<{ enable: [i: number] }>();

const level = computed(() => store.save.level);
const levelText = computed(() => `${level.value} - ${levelName(level.value)}`);
const custom = computed(() => activeRobe());
const robeText = computed(() => {
  const r = robeInfo(store.save.robe);
  const base = `${r.color === "red" ? "Red" : "White"} Robe, Tier ${r.tier}`;
  return custom.value ? `${base} · ${custom.value.name}` : base;
});
const glyph = computed(() => String.fromCharCode(0xf101 + store.save.symbol));
</script>

<template>
  <div class="container">
    <div :class="theme.background + ' block cursorPointer'" :title="levelText" @click="emit('enable', 0)">
      <div class="value">
        <img v-if="levelIcons[level]" class="icon" :src="levelIcons[level]" :alt="levelText" @dragstart.prevent />
        <picture v-else class="icon">
          <source :srcset="levelArt.avif[level]" type="image/avif" />
          <img :src="levelArt.webp[level]" :alt="levelText" @dragstart.prevent />
        </picture>
      </div>
      <span class="label">Level Select</span>
    </div>

    <div :class="theme.background + ' block cursorPointer'" :title="robeText" @click="emit('enable', 1)">
      <div class="value robeValue">
        <img class="icon" :src="robeIcons[store.save.robe]" :alt="robeText" @dragstart.prevent />
        <!-- Custom robe textures: a small mark with the robe's icon. -->
        <img v-if="custom" class="badge" :src="robeIcon(custom, robeColor())" alt="" @dragstart.prevent />
      </div>
      <span class="label">Robe Select</span>
    </div>

    <div :class="theme.background + ' block cursorPointer'" @click="emit('enable', 2)">
      <div class="value number">{{ store.save.scarf }}</div>
      <span class="label">Scarf Length</span>
    </div>

    <div :class="theme.background + ' block cursorPointer'" @click="emit('enable', 3)">
      <div class="value glyphDisplay">{{ glyph }}</div>
      <span class="label">Symbol Select</span>
    </div>
  </div>
</template>

<style scoped>
.container {
  /* Icons and the glyph share one size; the 100 px originals are shown at most at their own size. */
  --icon: clamp(48px, 12vh, 100px);
  display: flex;
  flex-direction: row;
  justify-content: space-evenly;
  align-items: center;
  width: 100%;
}

.block {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 3vh 20px;
  text-align: center;
  width: 22vw;
  max-width: 280px;
}

.value {
  height: var(--icon);
  display: flex;
  align-items: center;
  justify-content: center;
}

.icon,
.icon > img {
  width: var(--icon);
  height: var(--icon);
  display: block;
  object-fit: cover;
  border-radius: 8px;
}

.robeValue {
  position: relative;
}

.badge {
  position: absolute;
  right: calc(var(--icon) * -0.28);
  bottom: calc(var(--icon) * -0.12);
  width: calc(var(--icon) * 0.5);
  height: calc(var(--icon) * 0.5);
  object-fit: contain;
  filter: drop-shadow(0 0 3px #0008);
}

.number {
  font-size: var(--font-size--heading);
}

.value.glyphDisplay {
  font-size: var(--icon);
  line-height: 1;
  margin: 0;
}

.label {
  font-size: var(--font-size--subscript);
  opacity: 0.85;
  margin-top: 0.8em;
}
</style>
