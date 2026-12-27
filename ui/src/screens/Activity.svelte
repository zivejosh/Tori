<script lang="ts">
  import { onDestroy } from "svelte";
  import { api } from "../lib/api";
  import type { Finished } from "../lib/bindings/Finished";
  import type { Progress } from "../lib/bindings/Progress";
  import type { Row } from "../lib/bindings/Row";
  import type { Sort } from "../lib/bindings/Sort";
  import FileIcon from "../lib/FileIcon.svelte";
  import { FLIGHT_MS, MAX_CHIPS, pickChips, type Chip } from "../lib/flight";
  import { skipped, t, why } from "../lib/i18n";
  import NextButton from "../lib/NextButton.svelte";
  import { tree } from "../lib/tree";
  import Tree from "../lib/Tree.svelte";
  import VirtualList from "../lib/VirtualList.svelte";

  interface Props {
    undoing: boolean;
    /** What is expected to leave and arrive, by folder. */
    from: Record<string, number>;
    to: Record<string, number>;
    /** The plan, for the table. An undo has none. */
    planId: string | null;
    job: (progress: (p: Progress) => void) => Promise<Finished>;
    onfinish: (result: Finished) => void;
    onerror: (e: unknown) => void;
  }
  let { undoing, from, to, planId, job, onfinish, onerror }: Props = $props();

  let now = $state.raw<Progress | null>(null);
  let result = $state<Finished | null>(null);
  let paused = $state(false);
  let still = $state(matchMedia("(prefers-reduced-motion: reduce)").matches);
  let voice = $state(false);
  let table = $state(false);
  let spoken = $state("");
  const canSpeak = "speechSynthesis" in window;

  type Line = { id: number; text: string; problem: boolean };
  const LOG_LIMIT = 300;
  let log = $state.raw<Line[]>([]);
  let lineId = 0;
  let problems = $state.raw<Record<string, number>>({});

  const total = $derived(now?.total || Object.values(from).reduce((sum, n) => sum + n, 0));
  const handled = $derived((now?.moved ?? 0) + (now?.skipped ?? 0));

  // Folders the engine reports always count, even ones not foreseen.
  const names = (expected: Record<string, number>, seen: Record<string, number> = {}) => [
    ...new Set([...Object.keys(expected), ...Object.keys(seen)]),
  ];
  const before = $derived(
    tree(
      names(from, now?.left).map((label) => {
        const start = from[label] ?? 0;
        const count = Math.max(0, start - (now?.left[label] ?? 0));
        return { label, count, fill: start ? count / start : 0, problems: problems[label] };
      }),
    ),
  );
  const after = $derived(
    tree(
      names(to, now?.arrived).map((label) => {
        const count = now?.arrived[label] ?? 0;
        return { label, count, fill: count / Math.max(to[label] ?? count, 1) };
      }),
    ),
  );

  let stage = $state<HTMLElement>();
  let chips = $state.raw<(Chip & { id: number; path: Keyframe[] })[]>([]);
  let chipId = 0;

  function row(side: string, label: string): DOMRect | undefined {
    const rows = stage?.querySelectorAll<HTMLElement>(`.${side} [data-folder]`) ?? [];
    return [...rows].find((r) => r.dataset.folder === label)?.getBoundingClientRect();
  }

  function launch(p: Progress) {
    if (still || table || !stage) return;
    const lane = stage.querySelector(".lane")!.getBoundingClientRect();
    for (const chip of pickChips(p, MAX_CHIPS - chips.length)) {
      const [start, end] = [row("before", chip.from), row("after", chip.to)];
      if (!start || !end) continue;
      const within = (y: number) => Math.max(0, Math.min(y - lane.top, lane.height - 34));
      const path = [
        { transform: `translate(-12px, ${within(start.top)}px) scale(0.85)`, opacity: 0 },
        { opacity: 1, offset: 0.15 },
        { opacity: 1, offset: 0.85 },
        { transform: `translate(${lane.width - 150}px, ${within(end.top)}px) scale(0.85)`, opacity: 0 },
      ];
      chips = [...chips, { ...chip, id: chipId++, path }];
    }
  }

  const fly = (chip: { id: number; path: Keyframe[] }) => (node: HTMLElement) => {
    const wait = Math.random() * 180;
    const flight = node.animate(chip.path, {
      duration: FLIGHT_MS,
      delay: wait,
      easing: "cubic-bezier(0.45, 0, 0.3, 1)",
      fill: "both",
    });
    const land = () => (chips = chips.filter((c) => c.id !== chip.id));
    flight.onfinish = land;
    return () => flight.cancel();
  };

  function note(p: Pick<Progress, "problems" | "samples">) {
    const counts = { ...problems };
    const lines: Line[] = p.problems.map((x) => {
      counts[x.from] = (counts[x.from] ?? 0) + 1;
      return {
        id: lineId++,
        text: t("run.left", { name: x.name, from: x.from, why: skipped(x.reason) }),
        problem: true,
      };
    });
    problems = counts;
    for (const m of p.samples) {
      const text = undoing
        ? t("run.movedBack", { name: m.name, to: m.to })
        : t("run.moved", { name: m.name, from: m.from, to: m.to, why: why(m.reason) });
      lines.push({ id: lineId++, text, problem: false });
    }
    if (lines.length === 0) return;
    // Trim moves, never problems.
    const all = [...lines.reverse(), ...log];
    let room = LOG_LIMIT;
    log = all.filter((l) => l.problem || room-- > 0);
  }

  // A summary every few seconds is plenty for a screen reader or a voice.
  const say = () => {
    const text = result || !now ? "" : t("run.said", { done: now.moved, total: now.total });
    if (text && text !== spoken) announce(text);
  };
  function announce(text: string) {
    spoken = text;
    if (voice && canSpeak) {
      speechSynthesis.cancel();
      speechSynthesis.speak(new SpeechSynthesisUtterance(text));
    }
  }
  const timer = setInterval(say, 5000);
  onDestroy(() => {
    clearInterval(timer);
    if (canSpeak) speechSynthesis.cancel();
  });

  // Messages only queue up here. The screen is brought up to date once per
  // frame at most, and not at all while the window is hidden.
  let waiting: Progress[] = [];
  let frame = 0;
  function catchUp() {
    frame = 0;
    const latest = waiting.at(-1);
    if (!latest) return;
    now = latest;
    note({
      problems: waiting.flatMap((p) => p.problems),
      samples: waiting.flatMap((p) => p.samples).slice(-LOG_LIMIT),
    });
    launch(latest);
    waiting = [];
  }
  onDestroy(() => cancelAnimationFrame(frame));

  async function run() {
    try {
      const finished = await job((p) => {
        waiting.push(p);
        frame ||= requestAnimationFrame(catchUp);
      });
      catchUp();
      result = finished;
      announce(t(undoing ? "summary.undone" : "summary.moved", { count: finished.moved }));
    } catch (e) {
      onerror(e);
    }
  }
  void run();

  async function togglePause() {
    paused = !paused;
    await api.pause(paused).catch(onerror);
  }

  const PAGE = 200;
  let rows = $state.raw<Row[]>([]);
  let sort = $state<Sort>("name");
  let more = true;
  let loading = false;
  async function load() {
    if (!planId || loading || !more) return;
    loading = true;
    const by = sort;
    try {
      const next = await api.planRows(planId, { by: "all" }, by, rows.length, PAGE);
      // The order may have been changed meanwhile.
      if (by === sort) {
        rows = [...rows, ...next];
        more = next.length === PAGE;
      }
    } catch (e) {
      onerror(e);
    }
    loading = false;
    if (by !== sort) void load();
  }
  function sortBy(column: Sort) {
    sort = column;
    rows = [];
    more = true;
    void load();
  }
  const title = $derived(
    result
      ? t(result.cancelled ? "run.stopped" : "run.done")
      : paused
        ? t("run.paused")
        : t(undoing ? "run.undoing" : "run.title"),
  );
</script>

<section class="screen">
  <header>
    <h1>{title}</h1>
    <p class="number">{t("run.count", { done: handled, total })}</p>
    <progress max={Math.max(total, 1)} value={handled} aria-label={title}></progress>
  </header>

  {#if table}
    <div class="table">
      {#key sort}
        <!-- A new order starts from the top. -->
        <VirtualList items={rows} key={(r) => r.path} role="table" label={t("run.details")} onend={load}>
          {#snippet head()}
            <div class="row head" role="row">
              {#each ["name", "from", "to"] as const as column (column)}
                <span role="columnheader" aria-sort={sort === column ? "ascending" : "none"}>
                  <button class="link" onclick={() => sortBy(column)}>{t(`table.${column}`)}</button>
                </span>
              {/each}
              <span role="columnheader">{t("table.why")}</span>
            </div>
          {/snippet}
          {#snippet row(r: Row, index: number)}
            <div class="row" role="row" aria-rowindex={index + 2}>
              <span role="cell">{r.name}</span>
              <span role="cell">{r.from}</span>
              <span role="cell">{r.to}</span>
              <span role="cell" class="quiet">{r.reason ? why(r.reason) : ""}</span>
            </div>
          {/snippet}
        </VirtualList>
      {/key}
    </div>
  {:else}
    <div class="stage" bind:this={stage}>
      <div class="before side">
        <h2>{t("run.before")}</h2>
        <Tree nodes={before} label={t("run.before")} />
      </div>
      <div class="lane" aria-hidden="true">
        {#each chips as chip (chip.id)}
          <div class="chip" {@attach fly(chip)}>
            {#if "file" in chip}
              <FileIcon kind={chip.file.kind} isDir={chip.file.isDir} /><span>{chip.file.name}</span>
            {:else}
              <span class="number">{t("run.more", { count: chip.more })}</span>
            {/if}
          </div>
        {/each}
      </div>
      <div class="after side">
        <h2>{t("run.after")}</h2>
        <Tree nodes={after} label={t("run.after")} />
      </div>
    </div>
  {/if}

  <div class="log">
    <VirtualList items={log} key={(line) => line.id} role="list" label={t("run.log")} height={26}>
      {#snippet row(line: Line)}
        <div class={["line", { problem: line.problem }]} role="listitem">
          {#if line.problem}<span class="mark" aria-hidden="true">!</span>{/if}{line.text}
        </div>
      {/snippet}
    </VirtualList>
  </div>
  <p class="hidden" aria-live="polite">{spoken}</p>

  <footer class="actions">
    {#if planId}
      <button class="button" onclick={() => ((table = !table), table && rows.length === 0 && load())}>
        {t(table ? "run.animation" : "run.details")}
      </button>
    {/if}
    <label><input type="checkbox" bind:checked={still} />{t("run.still")}</label>
    {#if canSpeak}<label><input type="checkbox" bind:checked={voice} />{t("run.voice")}</label>{/if}
    <span class="gap"></span>
    {#if result}
      {const finished = $derived(result)}
      <NextButton label={t("run.next")} onclick={() => onfinish(finished)} />
    {:else}
      <button class="button" onclick={togglePause}>{t(paused ? "run.resume" : "run.pause")}</button>
      <button class="button" onclick={() => api.cancel().catch(onerror)}>{t("run.cancel")}</button>
    {/if}
  </footer>
</section>

<style>
  header {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    gap: 10px;
    padding: 24px 36px 18px;
  }
  header progress {
    grid-column: 1 / -1;
    width: 100%;
    height: 16px;
    border-radius: 8px;
  }
  .stage {
    flex: 3;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(170px, 3fr) minmax(0, 3fr);
    padding: 0 36px;
  }
  .side {
    overflow-y: auto;
    padding: 20px;
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
  }
  .side h2 {
    margin-bottom: 6px;
  }
  .lane {
    position: relative;
    overflow: hidden;
  }
  .chip {
    position: absolute;
    top: 0;
    left: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: 170px;
    padding: 5px 11px 5px 8px;
    border: 0;
    border-radius: 17px;
    background: var(--move-soft);
    font-size: 13px;
    font-weight: 600;
    will-change: transform;
  }
  .chip span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .log {
    flex: 2;
    min-height: 0;
    margin: 14px 36px 18px;
    overflow: hidden;
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
    padding: 12px 0;
  }
  .line {
    height: var(--row);
    padding: 0 20px;
    font-size: 14px;
    line-height: var(--row);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .log .problem {
    background: var(--skip-soft);
  }
  .mark {
    margin-right: 8px;
    color: var(--skip);
    font-weight: 700;
  }
  .table {
    flex: 3;
    min-height: 0;
    overflow: hidden;
    margin: 0 36px;
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
  }
  .row {
    display: grid;
    grid-template-columns: 3fr 2fr 2fr 3fr;
    align-items: center;
    height: var(--row);
    font-size: 14px;
  }
  .row span {
    padding: 0 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head {
    position: sticky;
    top: 0;
    font-weight: 700;
    background: var(--sheet);
  }
  .actions label {
    display: flex;
    align-items: center;
    gap: 7px;
  }
</style>
