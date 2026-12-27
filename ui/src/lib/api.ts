// The whole surface between the window and the engine. The types come from the
// Rust structs; `npm run bindings` writes them again after a change there.
import { Channel, invoke } from "@tauri-apps/api/core";
import type { Excluded } from "./bindings/Excluded";
import type { Failure } from "./bindings/Failure";
import type { Filter } from "./bindings/Filter";
import type { Finished } from "./bindings/Finished";
import type { HistoryRow } from "./bindings/HistoryRow";
import type { Place } from "./bindings/Place";
import type { PlanView } from "./bindings/PlanView";
import type { Progress } from "./bindings/Progress";
import type { Request } from "./bindings/Request";
import type { Row } from "./bindings/Row";
import type { Run } from "./bindings/Run";
import type { RunSummary } from "./bindings/RunSummary";
import type { Settings } from "./bindings/Settings";
import type { Sort } from "./bindings/Sort";
import type { Start } from "./bindings/Start";
import type { Structure } from "./bindings/Structure";
import type { Trial } from "./bindings/Trial";
import type { UndoScope } from "./bindings/UndoScope";

/** What went wrong, in words. The engine's failures carry a message. */
export const messageOf = (e: unknown): string =>
  typeof e === "object" && e !== null && "message" in e ? String((e as Failure).message) : String(e);

function channel<T>(listen: (message: T) => void): Channel<T> {
  const c = new Channel<T>();
  c.onmessage = listen;
  return c;
}

export const api = {
  /** Open the window, which starts hidden. */
  show: () => invoke<void>("show"),
  start: () => invoke<Start>("start"),
  plan: (request: Request, seen: (files: number) => void) =>
    invoke<PlanView>("plan", { request, seen: channel(seen) }),
  planRows: (planId: string, filter: Filter, sort: Sort, offset: number, limit: number) =>
    invoke<Row[]>("plan_rows", { planId, filter, sort, offset, limit }),
  execute: (planId: string, excluded: Excluded, progress: (p: Progress) => void) =>
    invoke<Finished>("execute", { planId, excluded, progress: channel(progress) }),
  undo: (run: number, scope: UndoScope, progress: (p: Progress) => void) =>
    invoke<Finished>("undo", { run, scope, progress: channel(progress) }),
  pause: (paused: boolean) => invoke<void>("pause", { paused }),
  cancel: () => invoke<void>("cancel"),
  history: () => invoke<Run[]>("history"),
  runSummary: (run: number) => invoke<RunSummary>("run_summary", { run }),
  runRows: (run: number, offset: number, limit: number) =>
    invoke<HistoryRow[]>("run_rows", { run, offset, limit }),
  keepTogether: (planId: string, path: string, marker: boolean) =>
    invoke<Settings>("keep_together", { planId, path, marker }),
  tryStructure: (structure: Structure, places: Place[]) =>
    invoke<Trial>("try_structure", { structure, places }),
  saveStructure: (structure: Structure) => invoke<string>("save_structure", { structure }),
  deleteStructure: (id: string) => invoke<void>("delete_structure", { id }),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
};
