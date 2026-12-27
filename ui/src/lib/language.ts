/** The tag itself, or English where `Intl` would throw on it. */
export function usable(tag: string): string {
  try {
    return Intl.getCanonicalLocales(tag)[0] ?? "en";
  } catch {
    return "en";
  }
}

/** For numbers, dates and lists. Use this, never `navigator.language`. */
export const language = usable(navigator.language);
