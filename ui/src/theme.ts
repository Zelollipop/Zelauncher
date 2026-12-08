// Day/night background, as in Arckoor's useTheme: the chance of the sunny theme peaks at noon.
import { reactive } from "vue";

function squarePolynomial(x: number, a = 1, b = 0, c = 0) {
  return a * x ** 2 + b * x + c;
}

const isLight = Math.random() > 1 - squarePolynomial(new Date().getHours(), -0.00694444, 0.1666666);

export const theme = reactive({
  isLight,
  background: "hov" + (isLight ? " hovLight" : ""),
});

document.body.classList.add(isLight ? "light" : "dark");
