<script setup lang="ts">
// The robe library under the cloth view: Original Robe, the bundled robes, the user's robes and a "+"
// tile that opens the import wizard. Right-click (or the ⋯ button) on a robe opens its menu.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { api, errorText, ICON_GUIDELINES, previewUrl, type RobeView } from "../../api";
import { store, loadRobes, selectRobe, setConfig, robeColor, chosenRobe } from "../../store";
import { originalRobeIcons } from "../../images";
import ImportWizard from "../ImportWizard.vue";
import Modal from "../Modal.vue";

// Every robe, for either colour; each colour remembers its own choice. A robe that leaves this
// colour's robe as it is still shows it (with its own face, scarf and so on).
const color = computed(() => robeColor());
const robes = computed(() => store.robes?.robes ?? []);
const selected = computed(() => chosenRobe(color.value)?.id ?? null);
// The Original tile follows the robe colour chosen above.
const originalColor = color;
const originalIcon = computed(() => originalRobeIcons[originalColor.value]);
// The old Zelauncher's white.png faces the other way from red.png: mirror it so both face the same way.
const mirrorOriginal = computed(() => originalColor.value === "white");
const error = ref("");

// Screenshot aid: VITE_ZL_START_VIEW=import opens the wizard (unset in normal builds).
const wizard = ref(import.meta.env.VITE_ZL_START_VIEW === "import");
const menuFor = ref<string | null>(null);
const confirmDelete = ref(false);
const renaming = ref<RobeView | null>(null);
const newName = ref("");
const newAuthor = ref("");
const iconFor = ref<RobeView | null>(null);
const gridEl = ref<HTMLElement | null>(null);

// The tiles scroll when they do not fit above the footer; a fade marks the side with more of them.
const tilesEl = ref<HTMLElement | null>(null);
const more = ref({ up: false, down: false });
// Room for two full rows before the tiles scroll (measured, as the tile size follows the window).
const twoRows = ref("");
// Tells the robe selector when the tiles take more than one row, so it can make room for two.
const emit = defineEmits<{ wraps: [boolean] }>();
let wrapped = false;
// Only reserve two rows when there is a second row (an empty reserved area would sit over the footer).
const wrapsNow = ref(false);
function onTilesScroll(scrolled = false) {
  if (scrolled === true) closeMenu();
  const el = tilesEl.value;
  if (!el) return;
  const tile = el.querySelector<HTMLElement>(".tile");
  if (tile) {
    const cs = getComputedStyle(el);
    const gap = parseFloat(cs.rowGap) || 0;
    const pad = (parseFloat(cs.paddingTop) || 0) + (parseFloat(cs.paddingBottom) || 0);
    twoRows.value = `${Math.ceil(2 * tile.offsetHeight + gap + pad)}px`;
    const last = el.lastElementChild as HTMLElement | null;
    const wraps = !!last && last.offsetTop > tile.offsetTop;
    wrapsNow.value = wraps;
    if (wraps !== wrapped) emit("wraps", (wrapped = wraps));
  }
  more.value = { up: el.scrollTop > 1, down: el.scrollTop + el.clientHeight < el.scrollHeight - 1 };
}
const resize = new ResizeObserver(() => onTilesScroll());
watch(
  () => store.robes,
  () => void nextTick(() => onTilesScroll()),
);

onMounted(() => {
  if (!store.robes) void loadRobes();
  document.addEventListener("click", onDocClick);
  window.addEventListener("resize", closeMenu);
  if (tilesEl.value) resize.observe(tilesEl.value);
  onTilesScroll();
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocClick);
  window.removeEventListener("resize", closeMenu);
  resize.disconnect();
});

function onDocClick(e: MouseEvent) {
  if (menuFor.value && gridEl.value && !(e.target as HTMLElement).closest(".menu, .more")) closeMenu();
}

// The menu is placed against the window (above its tile), so the scrolling tile list cannot clip it.
const menuPos = ref({ left: "0px", top: "0px" });
function openMenu(id: string, e: Event) {
  const tile = (e.currentTarget as HTMLElement | null)?.closest(".tile");
  if (tile) {
    const r = tile.getBoundingClientRect();
    menuPos.value = { left: `${r.left + r.width / 2}px`, top: `${r.top}px` };
  }
  menuFor.value = menuFor.value === id ? null : id;
  confirmDelete.value = false;
}
function closeMenu() {
  menuFor.value = null;
  confirmDelete.value = false;
}

async function run(p: Promise<unknown>) {
  error.value = "";
  try {
    await p;
    await loadRobes();
    return true;
  } catch (e) {
    error.value = errorText(e);
    return false;
  }
}

function startRename(r: RobeView) {
  closeMenu();
  renaming.value = r;
  newName.value = r.name;
  newAuthor.value = r.author ?? "";
}
async function saveRename() {
  const r = renaming.value;
  if (r && (await run(api.robeRename(r.id, newName.value, newAuthor.value)))) renaming.value = null;
}

function startIcon(r: RobeView) {
  closeMenu();
  iconFor.value = r;
}
async function chooseIcon() {
  const r = iconFor.value;
  if (!r) return;
  error.value = "";
  try {
    if (await api.robeSetIcon(r.id)) {
      await loadRobes();
      iconFor.value = null;
    }
  } catch (e) {
    error.value = errorText(e);
  }
}
async function resetIcon() {
  const r = iconFor.value;
  if (r && (await run(api.robeResetIcon(r.id)))) iconFor.value = null;
}

// Two-step delete, as for accounts. A bundled robe is removed instead (Settings brings it back).
async function remove(r: RobeView) {
  if (!confirmDelete.value) {
    confirmDelete.value = true;
    return;
  }
  closeMenu();
  error.value = "";
  try {
    setConfig(await api.robeDelete(r.id));
    await loadRobes();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function added(id: string) {
  wizard.value = false;
  await loadRobes();
  await selectRobe(id);
}

function tooltip(r: RobeView) {
  const name = r.author ? `${r.name} — by ${r.author}` : r.name;
  // Say so when it leaves this colour's robe as it is (it may still change the scarf or face).
  return r[color.value] ? name : `${name} (does not change the ${color.value} robe itself)`;
}
</script>

<template>
  <div ref="gridEl" class="robeGrid">
    <div
      ref="tilesEl"
      class="tiles"
      :class="{ moreUp: more.up, moreDown: more.down }"
      :style="twoRows && wrapsNow ? { minHeight: twoRows } : {}"
      role="listbox"
      aria-label="Robe textures"
      @scroll="onTilesScroll(true)"
    >
      <div
        class="tile cursorPointer"
        :class="{ selected: selected === null }"
        role="option"
        :aria-selected="selected === null"
        title="The game's own robe"
        @click="selectRobe(null)"
      >
        <img :src="originalIcon" alt="" :class="{ mirrored: mirrorOriginal }" @dragstart.prevent />
        <span class="name">Original</span>
      </div>

      <div
        v-for="r in robes"
        :key="r.id"
        class="tile cursorPointer"
        :class="{ selected: selected === r.id }"
        role="option"
        :aria-selected="selected === r.id"
        :title="tooltip(r)"
        @click="selectRobe(r.id)"
        @contextmenu.prevent="openMenu(r.id, $event)"
      >
        <img :src="previewUrl(r.icon)" alt="" loading="lazy" @dragstart.prevent />
        <span class="name">{{ r.name }}</span>
        <button type="button" class="more" title="Robe options" @click.stop="openMenu(r.id, $event)">⋯</button>
        <Teleport to="body">
          <ul v-if="menuFor === r.id" class="menu" :style="menuPos" @click.stop>
            <li v-if="!r.bundled" class="cursorPointer" @click="startRename(r)">Rename…</li>
            <li class="cursorPointer" @click="startIcon(r)">Change icon…</li>
            <li v-if="!r.bundled" class="cursorPointer danger" @click="remove(r)">
              {{ confirmDelete ? "Click again to delete" : "Delete" }}
            </li>
            <li
              v-else
              class="cursorPointer danger"
              title="Settings can bring it back"
              @click="remove(r)"
            >
              {{ confirmDelete ? "Click again to remove" : "Remove" }}
            </li>
            <li v-if="r.bundled && r.author" class="credit">by {{ r.author }}</li>
          </ul>
        </Teleport>
      </div>

      <div class="tile add cursorPointer" title="Add a robe" @click="wizard = true">
        <span class="plus">+</span>
        <span class="name">Add robe</span>
      </div>
    </div>
    <p v-if="error" class="err">{{ error }}</p>
    <p v-for="w in store.robes?.warnings ?? []" :key="w" class="err">{{ w }}</p>
    <p v-for="b in store.robes?.broken ?? []" :key="b.folder" class="err">{{ b.folder }}: {{ b.error }}</p>

    <ImportWizard v-if="wizard" @close="wizard = false" @added="added" />

    <Modal v-if="renaming" title="Rename robe" @close="renaming = null">
      <div class="stack">
        <div>
          <label for="rn-name">Name</label>
          <input id="rn-name" v-model="newName" type="text" maxlength="64" @keyup.enter="saveRename" />
        </div>
        <div>
          <label for="rn-author">Author (optional)</label>
          <input id="rn-author" v-model="newAuthor" type="text" maxlength="64" @keyup.enter="saveRename" />
        </div>
        <div class="row">
          <span class="grow" />
          <button type="button" class="link" @click="renaming = null">Cancel</button>
          <button type="button" class="primary" :disabled="!newName.trim()" @click="saveRename">Save</button>
        </div>
        <p v-if="error" class="bad small">{{ error }}</p>
      </div>
    </Modal>

    <Modal v-if="iconFor" :title="`Icon · ${iconFor.name}`" @close="iconFor = null">
      <div class="stack">
        <div class="row">
          <img :src="previewUrl(iconFor.icon)" alt="Current icon" class="preview" @dragstart.prevent />
          <ul class="guide small muted grow">
            <li v-for="g in ICON_GUIDELINES" :key="g">{{ g }}</li>
          </ul>
        </div>
        <div class="row">
          <button v-if="iconFor.custom_icon" type="button" class="link" @click="resetIcon">Use the rendered icon</button>
          <span class="grow" />
          <button type="button" class="primary" @click="chooseIcon">Choose a picture…</button>
        </div>
        <p v-if="error" class="bad small">{{ error }}</p>
      </div>
    </Modal>
  </div>
</template>

<style scoped>
/* Takes the room left above the footer buttons; past that the tiles scroll. */
.robeGrid {
  --tile: clamp(44px, 8.5vh, 84px);
  width: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
}

.tiles {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: clamp(4px, 1vw, 14px);
  max-width: 92vw;
  /* Always at least one row of tiles. */
  min-height: calc(var(--tile) + 40px);
  align-items: flex-start;
  align-content: flex-start;
  overflow-y: auto;
  scrollbar-width: thin;
  scrollbar-color: #ffffff66 transparent;
  padding: 4px 6px;
  --fade-up: 0px;
  --fade-down: 0px;
  mask-image: linear-gradient(to bottom, transparent, #000 var(--fade-up), #000 calc(100% - var(--fade-down)), transparent);
}

.tiles.moreUp {
  --fade-up: 28px;
}

.tiles.moreDown {
  --fade-down: 28px;
}

.tile {
  position: relative;
  flex: none;
  font-size: calc(var(--font-size--subscript) * 0.62);
  width: max(calc(var(--tile) + 18px), 7.5em);
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 4px;
  border: 2px dashed transparent;
  border-radius: 8px;
  transition: background-color 0.2s;
}

.tile:hover {
  background-color: #eff2f51f;
}

.tile.selected {
  border-color: #ffffff;
}

.tile img {
  width: var(--tile);
  height: var(--tile);
  object-fit: contain;
  display: block;
}

.tile img.mirrored {
  transform: scaleX(-1);
}

.name {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  opacity: 0.9;
  margin-top: 2px;
}

.plus {
  width: var(--tile);
  height: var(--tile);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: calc(var(--tile) * 0.6);
  border: 2px dashed #ffffffb0;
  border-radius: 8px;
  line-height: 1;
}

.more {
  position: absolute;
  top: 0;
  right: 2px;
  background: none;
  border: none;
  color: inherit;
  font: inherit;
  font-size: 1.1em;
  opacity: 0;
  padding: 0 4px;
  cursor: pointer;
}

.tile:hover .more,
.more:focus-visible {
  opacity: 0.85;
}

.menu {
  position: fixed;
  transform: translate(-50%, calc(-100% - 0.3em));
  margin: 0;
  padding: 0.3em 0;
  list-style: none;
  min-width: 11em;
  background: #191b26;
  border: 2px dashed #ffffff;
  border-radius: 6px;
  /* Shown on <body> (out of the tile): 1.15 × the tile text. */
  font-size: calc(var(--font-size--subscript) * 0.62 * 1.15);
  text-align: center;
  z-index: 10;
}

.menu li {
  padding: 0.25em 1em;
  white-space: nowrap;
  opacity: 0.8;
}

.menu li:hover {
  opacity: 1;
}

.menu li.danger:hover {
  color: var(--bad);
}

.menu li.credit {
  font-size: 0.85em;
  opacity: 0.6;
  cursor: default;
}

.err {
  font-size: var(--font-size--small);
  color: var(--bad);
  margin: 0.3em 0 0;
  max-width: 80%;
  text-align: center;
}

.preview {
  width: 96px;
  height: 96px;
  object-fit: contain;
}

.guide {
  margin: 0;
  padding-left: 1.1em;
}
</style>
