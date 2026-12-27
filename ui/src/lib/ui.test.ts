import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import type { Folder as FolderDraft } from "./bindings/Folder";
import type { Moved } from "./bindings/Moved";
import type { PlanView } from "./bindings/PlanView";
import type { PresetInfo } from "./bindings/PresetInfo";
import { MAX_CHIPS, pickChips } from "./flight";
import { hint, signal, skipped, t, why } from "./i18n";
import { usable } from "./language";
import { find, step } from "./menu";
import { excluded, groupKey, nothingUnticked, tally } from "./selection";
import { blankCard, freeName, isReady, toCard, toFolder } from "./structure";
import { tree } from "./tree";

const model = readFileSync("../crates/tori-core/src/model.rs", "utf8");

/** The codes of a Rust enum, as they arrive in JSON. */
function codes(name: string): string[] {
  const body = model.split(`pub enum ${name} {`)[1]!.split("\n}")[0]!;
  const variants = [...body.matchAll(/^ {4}([A-Z]\w*)/gm)].map((m) => m[1]!);
  expect(variants.length).toBeGreaterThan(3);
  return variants.map((v) => v[0]!.toLowerCase() + v.slice(1));
}

test("a computer with no language set still gets a window", () => {
  // Linux calls that language "C", and Intl throws on it.
  for (const tag of ["C", "", "en_US"]) expect(usable(tag), tag).toBe("en");
  expect(usable("de-AT")).toBe("de-AT");
});

test("everything the engine can say has a text", () => {
  for (const code of codes("SkipReason")) expect(skipped({ code }), code).toBeTruthy();
  for (const code of codes("Signal")) expect(signal({ code }), code).toBeTruthy();
  for (const code of codes("Reason"))
    expect(why({ code, kind: "document", year: 2026, month: 3 }), code).toBeTruthy();
});

test("texts are filled in", () => {
  expect(t("preview.go", { count: 1 })).toBe("Move 1 file or folder");
  expect(t("preview.go", { count: 1240 })).toMatch(/Move 1.240 files and folders/);
  expect(why({ code: "type", kind: "document", ext: "pdf" })).toBe("it is a document (PDF)");
  expect(hint({ code: "inUse", app: "Word" })).toBe("Close Word, then look again.");
  expect(hint({ code: "hidden" })).toBeNull();
});

test("totals stay right when either end or a single file is unticked", () => {
  const plan = {
    flows: [
      { from: "Desktop", to: "Documents", rule: "Documents", count: 3 },
      { from: "Desktop", to: "Pictures", rule: "Images", count: 2 },
      { from: "Downloads", to: "Documents", rule: "Documents", count: 5 },
    ],
  } as PlanView;
  const off = nothingUnticked();
  expect(tally(plan, off).total).toBe(10);
  off.rows.set(1, { from: "Desktop", to: "Documents", rule: "Documents" });
  off.rows.set(2, { from: "Downloads", to: "Documents", rule: "Documents" });
  off.sources.add("Downloads");
  // File 2 is already out with its folder, so it must not be taken off twice.
  expect(tally(plan, off)).toMatchObject({ total: 4, to: { Documents: 2, Pictures: 2 } });
  off.groups.add(groupKey({ to: "Pictures", rule: "Images" }));
  expect(tally(plan, off).total).toBe(2);
  expect(excluded(off)).toEqual({ groups: [["Pictures", "Images"]], sources: ["Downloads"], moves: [1, 2] });
});

test("a tree lists children under their parent", () => {
  const nodes = tree(
    ["Downloads/Other", "Documents", "Downloads", "Downloads/Archives", "Downloads 2"].map((label) => ({
      label,
      count: 1,
      fill: 1,
    })),
  );
  expect(nodes.map((n) => n.key)).toEqual([
    "Documents",
    "Downloads",
    "Downloads/Archives",
    "Downloads/Other",
    "Downloads 2",
  ]);
});

test("a busy run shows a few chips and accounts for the rest", () => {
  const samples = Array.from({ length: 60 }, (_, i) => ({ name: `${i}`, from: "A", to: "B" }) as Moved);
  const chips = pickChips({ samples, unsampled: { B: 1000 } }, MAX_CHIPS);
  expect(chips).toHaveLength(MAX_CHIPS);
  expect(chips.at(-1)).toMatchObject({ to: "B", more: 1060 - (MAX_CHIPS - 1) });
  expect(pickChips({ samples, unsampled: {} }, 0)).toEqual([]);
  expect(pickChips({ samples: samples.slice(0, 2), unsampled: {} }, MAX_CHIPS)).toHaveLength(2);
});

test("editing a structure keeps what it says", () => {
  const folder: FolderDraft = {
    place: "documents",
    path: "School/Biology",
    split: "type",
    when: {
      kind: ["document"],
      extension: ["pdf"],
      name_contains: ["bio", "lab report"],
      came_from: ["downloads"],
      taken_in: [2025],
      has_date: null,
      bigger_than_mb: 5,
      older_than_days: null,
    },
  };
  expect(toFolder(toCard(folder))).toEqual(folder);
});

test("a folder is ready once it says what goes in it", () => {
  const card = blankCard("pictures", "Trips");
  expect(isReady(card)).toBe(false);
  expect(isReady({ ...card, words: " , " })).toBe(false);
  expect(isReady({ ...card, split: "type" })).toBe(false);
  // Only photos have a date, so this one says enough by itself.
  expect(isReady({ ...card, split: "month" })).toBe(true);
  expect(toFolder({ ...card, endings: "*.PDF, .docx" }).when.extension).toEqual(["PDF", "docx"]);
});

test("a new structure gets a name nobody else has", () => {
  const all = ["Mine", "Mine 2"].map((name) => ({ name }) as PresetInfo);
  expect(freeName("Mine", all)).toBe("Mine 3");
  expect(freeName("Yours", all)).toBe("Yours");
});

test("reasons that come without details still have a text", () => {
  // As the engine sends them: only some reasons say what kind of file it is.
  expect(why({ code: "catchAll" })).toBe("nothing else in this structure fits it");
  for (const code of ["noDate", "chosen", "undo"]) expect(why({ code }), code).toBeTruthy();
  expect(why({ code: "unit", theme: null })).toBeTruthy();
  expect(why({ code: "older", days: 30 })).toContain("30");
  expect(why({ code: "bigger", bytes: 5e6 })).toContain("5");
  expect(why({ code: "cameFrom", place: "downloads" })).toContain("Downloads");
});

test("a menu can be used with the keyboard", () => {
  expect(step("ArrowDown", 0, 3)).toBe(1);
  expect(step("ArrowDown", 2, 3)).toBe(2);
  expect(step("ArrowUp", 0, 3)).toBe(0);
  expect(step("End", 0, 3)).toBe(2);
  expect(step("x", 0, 3)).toBeNull();
  const options = ["Desktop", "Downloads", "Documents"].map((label) => ({ value: label, label }));
  expect(find("doc", options, 0)).toBe(2);
  // The same letter again goes to the next one.
  expect(find("d", options, 0)).toBe(1);
  expect(find("dd", options, 1)).toBe(2);
  expect(find("dd", options, 2)).toBe(0);
  expect(find("z", options, 0)).toBe(-1);
});
