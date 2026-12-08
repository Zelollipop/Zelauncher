// From arckoor's JourneySaveParserHtml utils/math.ts.
export function randomInt(min: number, max: number) {
  return Math.floor(Math.random() * (max - min + 1) + min);
}

export function randomFloat(min: number, max: number) {
  return Math.random() * (max - min) + min;
}

export function wrap(min: number, max: number, num: number) {
  return num < min ? max : num > max ? min : num;
}
