import "@fontsource-variable/gabarito";
import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { watchInput } from "./lib/input";
import { applySavedTheme } from "./lib/theme";
import { api } from "./lib/api";

applySavedTheme();
watchInput();
try {
  mount(App, { target: document.getElementById("app")! });
} finally {
  // The window starts hidden so that nobody sees it blank. Frames are not drawn
  // while it is, so there is no "after the first paint" to wait for. Whatever
  // goes wrong, it must open.
  void api.show();
}
