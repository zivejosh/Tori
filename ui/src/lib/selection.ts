import type { Excluded } from "./bindings/Excluded";
import type { PlanView } from "./bindings/PlanView";
import type { Row } from "./bindings/Row";

/** What the person unticked. Kept as keys so it survives a new plan. */
export interface Unticked {
  groups: Set<string>;
  sources: Set<string>;
  /** Single files, with where they were going, so totals stay right. */
  rows: Map<number, Pick<Row, "from" | "to" | "rule">>;
}

export const groupKey = (g: { to: string; rule: string }) => JSON.stringify([g.to, g.rule]);

export function nothingUnticked(): Unticked {
  return { groups: new Set(), sources: new Set(), rows: new Map() };
}

/** How many will move, by source and by destination. */
export function tally(plan: PlanView, unticked: Unticked) {
  const from: Record<string, number> = {};
  const to: Record<string, number> = {};
  const byGroup: Record<string, number> = {};
  let total = 0;
  const add = (f: { from: string; to: string; rule: string }, n: number) => {
    if (unticked.sources.has(f.from) || unticked.groups.has(groupKey(f))) return;
    from[f.from] = (from[f.from] ?? 0) + n;
    to[f.to] = (to[f.to] ?? 0) + n;
    byGroup[groupKey(f)] = (byGroup[groupKey(f)] ?? 0) + n;
    total += n;
  };
  for (const flow of plan.flows) add(flow, flow.count);
  for (const row of unticked.rows.values()) add(row, -1);
  return { from, to, byGroup, total };
}

export function excluded(unticked: Unticked): Excluded {
  return {
    groups: [...unticked.groups].map((key) => JSON.parse(key) as [string, string]),
    sources: [...unticked.sources],
    moves: [...unticked.rows.keys()],
  };
}
