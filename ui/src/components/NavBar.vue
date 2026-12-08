<script setup lang="ts">
// Simplified port of arckoor's NavBar.vue: a hand-drawn arrow (bouncing until first used) that unfolds the menu.
import { ref } from "vue";
import { theme } from "../theme";
import { arrow } from "../images";

export type View = "home" | "settings" | "about";
const props = defineProps<{ view: View }>();
const emit = defineEmits<{ go: [v: View] }>();

const open = ref(false);
const bounce = ref(localStorage.getItem("navClicked") !== "1");
const items: { v: View; n: string }[] = [
  { v: "home", n: "Launcher" },
  { v: "settings", n: "Settings" },
  { v: "about", n: "About" },
];

function toggle() {
  open.value = !open.value;
  if (bounce.value) {
    bounce.value = false;
    localStorage.setItem("navClicked", "1");
  }
}
function go(v: View) {
  open.value = false;
  emit("go", v);
}
</script>

<template>
  <div class="navbar" :class="theme.isLight ? 'navbar-light' : 'navbar-dark'">
    <div class="itemsCollapse" :class="{ open }">
      <div class="flex">
        <div v-for="i in items" :key="i.v" :class="theme.background + ' item cursorPointer'" @click="go(i.v)">
          <u v-if="props.view === i.v">{{ i.n }}</u>
          <template v-else>{{ i.n }}</template>
        </div>
      </div>
    </div>
    <div class="center" :class="{ bounce }">
      <img
        :src="arrow[0]![0]"
        :class="{ open }"
        alt="Expand Navigation Bar"
        @click="toggle"
        @dragstart.prevent
      />
    </div>
  </div>
</template>

<style scoped>
img {
  transform: rotate(270deg);
  transition: transform 0.3s;
  width: 70px;
  cursor: pointer;
}

img.open {
  transform: rotate(90deg);
}

.center {
  display: flex;
  justify-content: center;
  align-items: center;
}

.navbar {
  position: fixed;
  top: var(--titlebar);
  left: 0;
  width: 100%;
  z-index: 9999;
}

.itemsCollapse {
  overflow: hidden;
  max-height: 0px;
  transition: max-height 0.6s;
}

.itemsCollapse.open {
  max-height: 120px;
}

.flex {
  display: flex;
  justify-content: space-evenly;
  text-align: center;
  padding: 10px;
}

.item {
  font-size: var(--font-size--default);
  padding: 0 10px;
}

.bounce {
  animation: 5s infinite arrowBounce;
}

@keyframes arrowBounce {
  5% { transform: translateY(0px); }
  10% { transform: translateY(20px); }
  15% { transform: translateY(0px); }
  25% { transform: translateY(0px); }
  30% { transform: translateY(20px); }
  35% { transform: translateY(0px); }
  100% { transform: translateY(0px); }
}
</style>
