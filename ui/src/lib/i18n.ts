import type { PresetInfo } from "./bindings/PresetInfo";
import en from "../locales/en.json";

/** Reasons, signals and outcomes: a code plus details to fill in the text. */
type Coded = { code: string; [detail: string]: unknown };

export type Key = keyof typeof en;
type Params = Record<string, unknown>;

// Add a language by adding its file here.
const languages: Record<string, Partial<Record<Key, string>>> = { en };

const locale = languages[navigator.language] ? navigator.language : navigator.language.split("-")[0]!;
const texts = languages[locale] ?? en;
const numbers = new Intl.NumberFormat(navigator.language);
const plurals = new Intl.PluralRules(languages[locale] ? locale : "en");

/**
 * Look up a text and fill in its {holes}. A text with plural forms separates
 * them with "|", singular first, and picks one by `count`.
 */
export function t(key: Key, params: Params = {}): string {
  const forms = (texts[key] ?? en[key]).split("|");
  const text = forms.length > 1 && plurals.select(Number(params.count)) === "one" ? forms[0]! : forms.at(-1)!;
  return text.replace(/\{(\w+)\}/g, (_, name: string) => {
    const value = params[name];
    return typeof value === "number" ? numbers.format(value) : String(value ?? "");
  });
}

const has = (key: string): key is Key => key in en;

function kind(name: unknown, ext?: unknown): string {
  const label = t(`kind.${name}` as Key);
  return ext ? `${label} (${String(ext).toUpperCase()})` : label;
}

/** A built-in structure is translated; one the person made keeps its name. */
export function structureName(id: string, all: PresetInfo[]): string {
  const key = `preset.${id}.name`;
  return has(key) ? t(key) : (all.find((p) => p.id === id)?.name ?? t("structure.deleted"));
}

/** "because …" for a move. */
export function why(reason: Coded): string {
  if (reason.code === "taken") {
    const date = new Date(Number(reason.year), Number(reason.month) - 1);
    const month = date.toLocaleDateString(navigator.language, { month: "long", year: "numeric" });
    return t("why.taken", { month });
  }
  if (reason.code === "unit") {
    return reason.theme ? t("why.unit", { kind: t(`kinds.${reason.theme}` as Key) }) : t("why.chosen");
  }
  const megabytes = Math.round(Number(reason.bytes) / 1e6);
  return t(`why.${reason.code}` as Key, {
    ...reason,
    kind: reason.kind && kind(reason.kind, reason.ext),
    megabytes,
    place: reason.place && t(`place.${reason.place}` as Key),
  });
}

/** Why something was left where it is. */
export function skipped(reason: Coded): string {
  return reason.code === "inUse" && reason.app
    ? t("skip.inUseBy", reason)
    : t(`skip.${reason.code}` as Key, reason);
}

/** What the person can do about it, if anything. */
export function hint(reason: Coded): string | null {
  if (reason.code === "inUse" && reason.app) return t("hint.inUseBy", reason);
  const key = `hint.${reason.code}`;
  return has(key) ? t(key, reason) : null;
}

export const signal = (s: Coded) => t(`signal.${s.code}` as Key, s);
