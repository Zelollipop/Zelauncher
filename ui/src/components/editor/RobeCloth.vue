<script setup lang="ts">
// Port of arckoor's curtains/RobeClothAnim.vue + CurtainWrapper.vue (vue-curtains → curtainsjs directly):
// the robe image rendered as a WebGL plane waving in simplex noise. Emits `failed` when WebGL is not
// available (or only through a slow software fallback), so the caller shows the static image instead.
// `src` (a custom robe's banner) is shown instead of the original robe picture when given.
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

const props = defineProps<{ robeData: number; src?: string | null }>();
const emit = defineEmits<{ failed: [] }>();

const canvasEl = ref<HTMLElement>();
const planeEl = ref<HTMLElement>();
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let curtains: any = null;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let activeTexture: any = null;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let plane: any = null;
// What the plane shows: an original robe value, or a custom banner's URL.
const wanted = () => props.src || props.robeData;
let current: number | string = props.robeData;
let failed = false;
let readyTimer: ReturnType<typeof setTimeout> | undefined;
// The banner's size can change without a window resize (smaller when the robe grid has two rows).
const resize = new ResizeObserver(() => curtains?.resize?.());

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
        const next = wanted();
        if (next !== current && activeTexture) {
          current = next;
          if (typeof next === "number") {
            activeTexture.setSource(plane.images[next]);
          } else {
            // Load it as a texture of its own first (shared through curtains' cache), so setSource
            // copies it instead of uploading into the GPU texture of an original robe picture.
            const img = new Image();
            // Served by the app's own scheme: a WebGL texture needs a CORS-clean image.
            img.crossOrigin = "anonymous";
            img.src = next;
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            plane.loadImage(img, { sampler: "uCustomRobe" }, (t: any) => {
              if (current === next) activeTexture?.setSource(t.source);
            });
          }
        }
        plane.uniforms.time.value++;
      })
      .onError(fail);
    if (planeEl.value) resize.observe(planeEl.value);
    // Never leave an empty space: fall back to the static image if the textures do not load.
    readyTimer = setTimeout(fail, 4000);
  } catch {
    fail();
  }
});

watch(
  wanted,
  () => curtains?.needRender?.(),
);

onBeforeUnmount(() => {
  clearTimeout(readyTimer);
  resize.disconnect();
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
