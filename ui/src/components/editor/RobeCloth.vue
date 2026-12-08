<script setup lang="ts">
// Port of arckoor's curtains/RobeClothAnim.vue + CurtainWrapper.vue (vue-curtains → curtainsjs directly):
// the robe image rendered as a WebGL plane waving in simplex noise. Emits `failed` when WebGL is not
// available (or only through a slow software fallback), so the caller shows the static image instead.
import { onMounted, onBeforeUnmount, ref, watch } from "vue";
import { Curtains, Plane } from "curtainsjs";
import arckoorVertexShader from "../../assets/arckoor/shaders/vertex.glsl?raw";
import fragmentShader from "../../assets/arckoor/shaders/fragment.glsl?raw";
import { robeImages } from "../../images";
import { randomFloat } from "../../util";

// Arckoor's vertex shader declares `mediump`. Browsers usually run vertex shaders at full precision
// anyway, but some WebKitGTK/ANGLE + driver combinations really use 16-bit floats there, where the
// noise (seeded with values up to 40000) overflows to NaN and nothing is drawn. Request highp.
const vertexShader = arckoorVertexShader.replace("precision mediump float;", "precision highp float;");

const props = defineProps<{ robeData: number }>();
const emit = defineEmits<{ failed: [] }>();

const canvasEl = ref<HTMLElement>();
const planeEl = ref<HTMLElement>();
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let curtains: any = null;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let activeTexture: any = null;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let plane: any = null;
let current = props.robeData;
let failed = false;
let readyTimer: ReturnType<typeof setTimeout> | undefined;

function fail() {
  if (failed) return;
  failed = true;
  emit("failed");
}

onMounted(() => {
  try {
    curtains = new Curtains({
      container: canvasEl.value,
      production: true,
      watchScroll: false,
      premultipliedAlpha: true,
      failIfMajorPerformanceCaveat: true,
      pixelRatio: Math.min(1.5, window.devicePixelRatio),
    });
    curtains.onError(fail).onContextLost(() => curtains?.restoreContext());
    plane = new Plane(curtains, planeEl.value, {
      vertexShader,
      fragmentShader,
      visible: false,
      widthSegments: 20,
      heightSegments: 40,
      uniforms: {
        time: { name: "uTime", type: "1f", value: 0 },
        seed: { name: "uSeed", type: "1f", value: randomFloat(5000, 40000) },
      },
    });
    plane
      .onReady(() => {
        clearTimeout(readyTimer);
        activeTexture = plane.createTexture({ sampler: "uTexture", fromTexture: plane.textures[current] });
        plane.visible = true;
      })
      .onRender(() => {
        if (props.robeData !== current && activeTexture) {
          current = props.robeData;
          activeTexture.setSource(plane.images[current]);
        }
        plane.uniforms.time.value++;
      })
      .onError(fail);
    // Never leave an empty space: fall back to the static image if the textures do not load.
    readyTimer = setTimeout(fail, 4000);
  } catch {
    fail();
  }
});

watch(
  () => props.robeData,
  () => curtains?.needRender?.(),
);

onBeforeUnmount(() => {
  clearTimeout(readyTimer);
  curtains?.dispose();
  curtains = null;
});
</script>

<template>
  <div class="cloth">
    <div ref="canvasEl" class="canvasWrapper" />
    <div ref="planeEl" class="plane">
      <img v-for="(src, i) in robeImages" :key="i" :src="src" alt="" />
    </div>
  </div>
</template>

<style scoped>
.cloth {
  position: relative;
  /* 30vh instead of Arckoor's 40vh, so the robe grid fits underneath. */
  width: calc(var(--cloth-h, 30vh) / 2);
  height: var(--cloth-h, 30vh);
}

/* The canvas is larger than the plane so the waving cloth is never clipped. */
.canvasWrapper {
  position: absolute;
  inset: -15% -60%;
  pointer-events: none;
}

.plane {
  width: calc(var(--cloth-h, 30vh) / 2);
  height: var(--cloth-h, 30vh);
}

img {
  display: none;
}
</style>
