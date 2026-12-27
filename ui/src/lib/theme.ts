import type { Theme } from "./bindings/Theme";

const system = matchMedia("(prefers-color-scheme: dark)");
let chosen: Theme = "system";

function paint() {
  const dark = chosen === "dark" || (chosen === "system" && system.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}
system.addEventListener("change", paint);

/** Remembered in the page too, so the window opens in the right colours. */
export function applyTheme(theme: Theme) {
  chosen = theme;
  localStorage.setItem("theme", theme);
  paint();
}

export function applySavedTheme() {
  const saved = localStorage.getItem("theme");
  applyTheme(saved === "light" || saved === "dark" ? saved : "system");
}
