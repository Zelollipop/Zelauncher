/// <reference types="vite/client" />
declare module "*.vue" {
  import type { DefineComponent } from "vue";
  const component: DefineComponent<object, object, unknown>;
  export default component;
}
declare module "*.glsl?raw" {
  const src: string;
  export default src;
}
interface ImportMetaEnv {
  readonly VITE_ZL_START_VIEW?: string;
}
declare module "curtainsjs";
