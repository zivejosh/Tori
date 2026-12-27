import type { Moved } from "./bindings/Moved";
import type { Progress } from "./bindings/Progress";

/** Chips in the air at once. More than this is a blur. */
export const MAX_CHIPS = 5;
export const FLIGHT_MS = 550;

export type Chip = { from: string; to: string } & (
  | { file: Moved }
  /** Stands in for moves too fast to show. */
  | { more: number }
);

/**
 * Pick what to show for one update: a few real files, and one chip for each of
 * the busiest folders standing in for the rest. Counters come from the engine
 * and never from here.
 */
export function pickChips(p: Pick<Progress, "samples" | "unsampled">, free: number): Chip[] {
  if (free <= 0) return [];
  const shown = p.samples.slice(0, free);
  const rest: Record<string, number> = { ...p.unsampled };
  for (const m of p.samples.slice(free)) rest[m.to] = (rest[m.to] ?? 0) + 1;
  const crowds = Object.entries(rest).sort((a, b) => b[1] - a[1]);
  if (crowds.length > 0 && shown.length === free) {
    const [to, count] = crowds[0]!;
    const from = p.samples.find((m) => m.to === to)?.from ?? shown.at(-1)!.from;
    const last = shown.pop()!;
    const extra = last.to === to ? 1 : 0;
    return [...shown.map(chip), { from, to, more: count + extra }];
  }
  return shown.map(chip);
}

const chip = (file: Moved): Chip => ({ from: file.from, to: file.to, file });
