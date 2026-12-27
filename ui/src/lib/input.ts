/**
 * Note whether the mouse or the keyboard was used last. The ring around the
 * focused button is for keyboards, and closing a dialog with the mouse would
 * otherwise leave one behind.
 */
export function watchInput() {
  const { dataset } = document.documentElement;
  addEventListener("pointerdown", () => (dataset.input = "pointer"), true);
  addEventListener(
    "keydown",
    (e) => {
      if (!["Shift", "Control", "Alt", "Meta"].includes(e.key)) dataset.input = "keys";
    },
    true,
  );
}
