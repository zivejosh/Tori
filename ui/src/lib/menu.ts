export interface Option<T extends string = string> {
  value: T;
  label: string;
}

/** Where a key moves the highlight, or null if it is not a key for moving. */
export function step(key: string, at: number, count: number): number | null {
  const last = count - 1;
  switch (key) {
    case "ArrowDown":
      return Math.min(at + 1, last);
    case "ArrowUp":
      return Math.max(at - 1, 0);
    case "Home":
    case "PageUp":
      return 0;
    case "End":
    case "PageDown":
      return last;
    default:
      return null;
  }
}

/** The option that starts with what was typed. One letter again and again goes round. */
export function find(typed: string, options: Option[], at: number): number {
  const text = typed.toLocaleLowerCase();
  const same = [...text].every((c) => c === text[0]);
  const start = same ? at + 1 : at;
  const wanted = same ? text[0]! : text;
  for (let i = 0; i < options.length; i++) {
    const index = (start + i) % options.length;
    if (options[index]!.label.toLocaleLowerCase().startsWith(wanted)) return index;
  }
  return -1;
}
