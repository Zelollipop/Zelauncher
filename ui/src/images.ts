// Bundled images (no remote assets), from arckoor's JourneySaveParserHtml.
const url = (m: Record<string, string>) => m;

const levelAvif = url(import.meta.glob("./assets/arckoor/images/levels/*.avif", { eager: true, import: "default", query: "?url" }));
const levelWebp = url(import.meta.glob("./assets/arckoor/images/levels/*.webp", { eager: true, import: "default", query: "?url" }));
const byNumber = (m: Record<string, string>) => {
  const out: Record<number, string> = {};
  for (const [k, v] of Object.entries(m)) out[Number(k.match(/(\d+)\.\w+$/)![1])] = v;
  return out;
};

export const levelArt = { avif: byNumber(levelAvif), webp: byNumber(levelWebp) };

import arrow1L from "./assets/arckoor/images/arrows/arrow1L.svg";
import arrow2L from "./assets/arckoor/images/arrows/arrow2L.svg";
import arrow3L from "./assets/arckoor/images/arrows/arrow3L.svg";
import arrow4L from "./assets/arckoor/images/arrows/arrow4L.svg";
import arrow1R from "./assets/arckoor/images/arrows/arrow1R.svg";
import arrow2R from "./assets/arckoor/images/arrows/arrow2R.svg";
import arrow3R from "./assets/arckoor/images/arrows/arrow3R.svg";
import arrow4R from "./assets/arckoor/images/arrows/arrow4R.svg";

export const arrow = [
  [arrow1L, arrow2L, arrow3L, arrow4L],
  [arrow1R, arrow2R, arrow3R, arrow4R],
];

import red1 from "./assets/arckoor/images/robes/red1.png";
import red2 from "./assets/arckoor/images/robes/red2.png";
import red3 from "./assets/arckoor/images/robes/red3.png";
import red4 from "./assets/arckoor/images/robes/red4.png";
import white2 from "./assets/arckoor/images/robes/white2.png";
import white3 from "./assets/arckoor/images/robes/white3.png";
import white4 from "./assets/arckoor/images/robes/white4.png";

/** Robe images by raw robe value 0..=6. */
export const robeImages = [red1, red2, red3, red4, white2, white3, white4];

// Overview icons from the original Zelauncher (100×100).
import bb from "./assets/zelauncher/bb.png";
import pd from "./assets/zelauncher/pd.png";
import sc from "./assets/zelauncher/sc.png";
import ug from "./assets/zelauncher/ug.png";
import tower from "./assets/zelauncher/tower.png";
import snow from "./assets/zelauncher/snow.png";
import rtier1 from "./assets/zelauncher/rtier1.png";
import rtier2 from "./assets/zelauncher/rtier2.png";
import rtier3 from "./assets/zelauncher/rtier3.png";
import rtier4 from "./assets/zelauncher/rtier4.png";
import wtier2 from "./assets/zelauncher/wtier2.png";
import wtier3 from "./assets/zelauncher/wtier3.png";
import wtier4 from "./assets/zelauncher/wtier4.png";

/** Level icons for chapters 1–6; other levels have none (the overview crops Arckoor's art instead). */
export const levelIcons: Record<number, string> = { 1: bb, 2: pd, 3: sc, 4: ug, 5: tower, 6: snow };

/** Robe icons by raw robe value 0..=6 (red tiers 1–4, white tiers 2–4). */
export const robeIcons = [rtier1, rtier2, rtier3, rtier4, wtier2, wtier3, wtier4];

import originalRed from "./assets/zelauncher/red.png";
import originalWhite from "./assets/zelauncher/white.png";

/** Robe-grid icons for the original robe (by colour) when no vanilla backup exists yet to render them. */
export const originalRobeIcons = { red: originalRed, white: originalWhite };
