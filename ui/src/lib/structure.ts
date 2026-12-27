import type { Folder as FolderDraft } from "./bindings/Folder";
import type { Kind } from "./bindings/Kind";
import type { Place } from "./bindings/Place";
import type { PresetInfo } from "./bindings/PresetInfo";
import type { Structure as StructureDraft } from "./bindings/Structure";
import type { When } from "./bindings/When";

export const KINDS: Kind[] = ["document", "image", "video", "audio", "archive", "installer", "code", "other"];
export const SPLITS = ["none", "year", "month", "type"] as const;

/** A folder while it is being edited. Lists are plain text, split on commas. */
export interface Card {
  key: number;
  place: Place;
  path: string;
  split: (typeof SPLITS)[number];
  kinds: Kind[];
  from: Place[];
  words: string;
  endings: string;
  years: string;
  bigger: number | null;
  older: number | null;
}

let nextKey = 0;
export const blankCard = (place: Place, path = ""): Card => ({
  key: nextKey++,
  place,
  path,
  split: "none",
  kinds: [],
  from: [],
  words: "",
  endings: "",
  years: "",
  bigger: null,
  older: null,
});

export const toCard = (f: FolderDraft): Card => ({
  ...blankCard(f.place, f.path),
  split: f.split,
  kinds: [...f.when.kind],
  from: [...f.when.came_from],
  words: f.when.name_contains.join(", "),
  endings: f.when.extension.join(", "),
  years: f.when.taken_in.join(", "),
  bigger: f.when.bigger_than_mb,
  older: f.when.older_than_days,
});

const list = (text: string) =>
  text
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean);
const whole = (n: number | null) => (n !== null && n >= 0 ? Math.floor(n) : null);

export function toFolder(card: Card): FolderDraft {
  const when: When = {
    kind: [...card.kinds],
    came_from: [...card.from],
    name_contains: list(card.words),
    extension: list(card.endings).map((e) => e.replace(/^\*?\./, "")),
    taken_in: list(card.years)
      .map(Number)
      .filter((y) => Number.isInteger(y) && y > 1800 && y < 3000),
    has_date: null,
    bigger_than_mb: whole(card.bigger),
    older_than_days: whole(card.older),
  };
  return { place: card.place, path: card.path.trim(), split: card.split, when };
}

/** Whether anything says what goes in this folder. */
export const isReady = (card: Card) => {
  const { when } = toFolder(card);
  return (
    Object.values(when).some((v) => (Array.isArray(v) ? v.length > 0 : v !== null)) ||
    card.split === "year" ||
    card.split === "month"
  );
};

export const toStructure = (id: string, name: string, cards: Card[], leaveRest: boolean): StructureDraft => ({
  id,
  name,
  folders: cards.map(toFolder),
  leaveRest,
});

export const fits = (p: PresetInfo, chosen: Place[]) =>
  p.appliesTo.length === 0 || p.appliesTo.some((place) => chosen.includes(place));

/** The name itself, or with a number if another structure has it. */
export function freeName(name: string, all: PresetInfo[]): string {
  const taken = new Set(all.map((p) => p.name));
  let free = name;
  for (let n = 2; taken.has(free); n++) free = `${name} ${n}`;
  return free;
}
