<script lang="ts">
  import { api } from "../lib/api";
  import type { Collision } from "../lib/bindings/Collision";
  import type { Filter } from "../lib/bindings/Filter";
  import type { Group } from "../lib/bindings/Group";
  import type { PlaceInfo } from "../lib/bindings/PlaceInfo";
  import type { Request as PlanRequest } from "../lib/bindings/Request";
  import type { PlanView } from "../lib/bindings/PlanView";
  import type { UnitView } from "../lib/bindings/UnitView";
  import DestinationFields from "../lib/DestinationFields.svelte";
  import Dialog from "../lib/Dialog.svelte";
  import FolderIcon from "../lib/FolderIcon.svelte";
  import { hint, signal, skipped, t } from "../lib/i18n";
  import { language } from "../lib/language";
  import NextButton from "../lib/NextButton.svelte";
  import Rows from "../lib/Rows.svelte";
  import Select from "../lib/Select.svelte";
  import { groupKey, tally, type Unticked } from "../lib/selection";

  interface Props {
    plan: PlanView;
    request: PlanRequest;
    unticked: Unticked;
    places: PlaceInfo[];
    firstRun: boolean;
    busy: boolean;
    onreplan: (change: Partial<PlanRequest>) => void;
    onback: () => void;
    ongo: () => void;
    onerror: (e: unknown) => void;
  }
  let { plan, request, unticked, places, firstRun, busy, onreplan, onback, ongo, onerror }: Props = $props();

  const counts = $derived(tally(plan, unticked));
  const number = new Intl.NumberFormat(language);
  const skipCount = $derived(plan.skips.reduce((sum, s) => sum + s.count, 0));

  type Ask =
    | { what: "go" }
    | { what: "group"; group: Group }
    | { what: "moveUnit"; unit: UnitView }
    | { what: "sortUnit"; unit: UnitView }
    | { what: "keepUnit"; unit: UnitView };
  let ask = $state<Ask | null>(null);
  let place = $state("");
  let name = $state("");
  let marker = $state(false);
  let open = $state<Record<string, boolean>>({});

  function pick(next: Ask) {
    place = places[0]?.place ?? "";
    name = "";
    marker = false;
    ask = next;
  }

  const destination = () =>
    [
      "{" + place + "}",
      ...name
        .split("/")
        .map((p) => p.trim())
        .filter(Boolean),
    ].join("/");

  /** Start, or ask first if this is the first time. */
  export function go() {
    if (firstRun) pick({ what: "go" });
    else ongo();
  }

  function toggle(set: "groups" | "sources", key: string, keep: boolean) {
    const next = new Set(unticked[set]);
    if (keep) next.delete(key);
    else next.add(key);
    unticked[set] = next;
  }

  function choose(unit: UnitView, action: string) {
    if (action === "moveTo") pick({ what: "moveUnit", unit });
    else if (action === "sortFiles" && unit.level <= 2) pick({ what: "sortUnit", unit });
    else if (action === "sortFiles") setChoice(unit, { action, confirmed: false });
    else setChoice(unit, { action: "leave" });
  }

  /** What is chosen for a unit. Empty while Tori is moving it by itself. */
  const action = (unit: UnitView): string =>
    request.choices[unit.path]?.action ?? (unit.outcome.code === "moves" ? "" : "leave");
  const actions = (unit: UnitView) => [
    ...(action(unit) === "" ? [{ value: "", label: fate(unit) }] : []),
    { value: "leave", label: t("units.leave") },
    { value: "moveTo", label: t("units.moveTo") },
    { value: "sortFiles", label: t("units.sort") },
  ];

  function setChoice(unit: UnitView, choice: PlanRequest["choices"][string]) {
    onreplan({ choices: { ...request.choices, [unit.path]: choice } });
  }

  async function keep(unit: UnitView) {
    try {
      await api.keepTogether(plan.id, unit.path, marker);
      const { [unit.path]: _, ...choices } = request.choices;
      onreplan({ choices });
    } catch (e) {
      onerror(e);
    }
  }

  function fate(unit: UnitView): string {
    const o = unit.outcome;
    if (o.code === "moves") return t("units.moves", { to: o.to });
    if (o.code === "blocked") return t("units.blocked", { why: skipped(o.reason) });
    return t(`units.${o.code}` as "units.stays");
  }
</script>

{#snippet files(key: string, filter: Filter, tickable: boolean)}
  <button class="link" aria-expanded={!!open[key]} onclick={() => (open[key] = !open[key])}>
    {t(open[key] ? "preview.hide" : "preview.show")}
  </button>
  {#if open[key]}
    <div class="files">
      {#if tickable}
        <Rows planId={plan.id} {filter} {unticked} disabled={busy} {onerror} />
      {:else}
        <Rows
          planId={plan.id}
          {filter}
          {onerror}
          onanswer={filter.by === "skip" && filter.reason.code === "needsChoice"
            ? (row) => onreplan({ answers: { ...request.answers, [row.path]: "suffix" } })
            : undefined}
        />
      {/if}
    </div>
  {/if}
{/snippet}

<section class="screen">
  <div class="scroll" aria-busy={busy}>
    {#if plan.total > 0}
      <h1>{t("preview.title", { count: counts.total })}</h1>
      <p class="lead">{t("preview.lead")}</p>
      <div class="sides">
        <section>
          <h2>{t("preview.now")}</h2>
          <ul>
            {#each plan.sources as s (s.label)}
              <li>
                <label class="line">
                  <input
                    type="checkbox"
                    disabled={busy}
                    checked={!unticked.sources.has(s.label)}
                    aria-label={t("preview.from", { folder: s.label })}
                    onchange={(e) => toggle("sources", s.label, e.currentTarget.checked)}
                  />
                  <FolderIcon fill={(counts.from[s.label] ?? 0) / s.count} />
                  <span class="name">{s.label}</span>
                  <span class="count number">{number.format(counts.from[s.label] ?? 0)}</span>
                </label>
              </li>
            {/each}
          </ul>
        </section>
        <section>
          <h2>{t("preview.after")}</h2>
          <ul>
            {#each plan.groups as g (groupKey(g))}
              {const key = $derived(groupKey(g))}
              <li>
                <label class="line">
                  <input
                    type="checkbox"
                    disabled={busy}
                    checked={!unticked.groups.has(key)}
                    aria-label={t("preview.to", { folder: g.to })}
                    onchange={(e) => toggle("groups", key, e.currentTarget.checked)}
                  />
                  <FolderIcon fill={(counts.byGroup[key] ?? 0) / g.count} />
                  <span class="name">{g.to}</span>
                  <span class="count number">{number.format(counts.byGroup[key] ?? 0)}</span>
                </label>
                <p class="samples quiet">{g.samples.slice(0, 3).join(", ")}</p>
                <div class="tools">
                  {@render files(`group ${key}`, { by: "group", to: g.to, rule: g.rule }, true)}
                  {#if g.rule && request.preset !== "photos-by-date"}
                    <button class="link" disabled={busy} onclick={() => pick({ what: "group", group: g })}>
                      {t("preview.change")}
                    </button>
                  {/if}
                </div>
              </li>
            {/each}
          </ul>
        </section>
      </div>
      {#if plan.renamed > 0}
        <p>{t("preview.renamed", { count: plan.renamed })}</p>
      {/if}
    {:else}
      <h1>{t("preview.nothing")}</h1>
      <p class="lead">{t("preview.nothingText")}</p>
    {/if}
    {#if plan.alreadyInPlace > 0}
      <p class="quiet">{t("preview.inPlace", { count: plan.alreadyInPlace })}</p>
    {/if}
    <div class="clash">
      {t("preview.clash")}
      <div>
        <Select
          value={request.collision}
          label={t("preview.clash")}
          disabled={busy}
          options={(["suffix", "skip", "ask"] as const).map((c) => ({
            value: c,
            label: t(`preview.clash.${c}`),
          }))}
          onchange={(collision: Collision) => onreplan({ collision, answers: {} })}
        />
      </div>
    </div>

    {#if plan.units.length > 0}
      <h2 class="part">{t("units.title", { count: plan.units.length })}</h2>
      <p class="quiet">{t("units.text")}</p>
      <ul class="units">
        {#each plan.units as u (u.path)}
          <li>
            <div class="stack" aria-hidden="true"><FolderIcon size={28} /><FolderIcon size={28} /></div>
            <div class="about">
              <strong>{u.label}</strong>
              <p class="quiet">{t("units.kept", { why: signal(u.signal) })}</p>
              <p class={{ goes: u.outcome.code === "moves" }}>{fate(u)}</p>
              {#if u.inside.length > 0}
                <details>
                  <summary>{t("units.inside")}</summary>
                  <p class="quiet">{u.inside.join(", ")}</p>
                </details>
              {/if}
            </div>
            <div class="choices">
              <Select
                value={action(u)}
                label={u.label}
                disabled={busy}
                options={actions(u)}
                onchange={(next) => choose(u, next)}
              />
              {#if u.signal.code !== "userMark"}
                <button
                  class="button small"
                  disabled={busy}
                  onclick={() => pick({ what: "keepUnit", unit: u })}
                >
                  {t("units.always")}
                </button>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    {/if}

    {#if skipCount > 0}
      <h2 class="part">{t("skips.title", { count: skipCount })}</h2>
      <ul class="skips">
        {#each plan.skips as s (JSON.stringify(s.reason))}
          <li>
            <p>
              <span class="count number">{number.format(s.count)}</span>
              {skipped(s.reason)}.
              {#if hint(s.reason)}<span class="quiet">{hint(s.reason)}</span>{/if}
            </p>
            {@render files(`skip ${JSON.stringify(s.reason)}`, { by: "skip", reason: s.reason }, false)}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  <footer class="actions">
    <button class="button" onclick={onback} disabled={busy}>{t("app.back")}</button>
    <span class="gap">
      {#if plan.total > 0 && counts.total === 0}{t("preview.nothingPicked")}{/if}
    </span>
    {#if busy}<progress></progress>{/if}
    <NextButton
      label={t("preview.go", { count: counts.total })}
      disabled={busy || counts.total === 0}
      onclick={go}
    />
  </footer>
</section>

{#if ask}
  {const close = () => (ask = null)}
  {#if ask.what === "go"}
    <Dialog
      title={t("preview.confirmTitle", { count: counts.total })}
      go={t("preview.confirmGo")}
      stay={t("preview.confirmStay")}
      {ongo}
      onclose={close}
    >
      <p>{t("preview.confirmText")}</p>
    </Dialog>
  {:else if ask.what === "group"}
    {const rule = $derived(ask.group.rule)}
    <Dialog
      title={t("preview.changeTitle")}
      go={t("preview.changeSave")}
      stay={t("app.back")}
      ongo={() => onreplan({ redirects: { ...request.redirects, [rule]: destination() } })}
      onclose={close}
    >
      <DestinationFields {places} bind:place bind:name />
    </Dialog>
  {:else}
    {const unit = $derived(ask.unit)}
    {const why = $derived(signal(unit.signal))}
    {#if ask.what === "moveUnit"}
      <Dialog
        title={t("units.warnMoveTitle", { name: unit.name })}
        go={t("preview.changeSave")}
        stay={t("units.warnStay")}
        ongo={() => setChoice(unit, { action: "moveTo", to: destination() })}
        onclose={close}
      >
        {#if unit.level <= 2}<p class="notice">{t("units.warnMoveText", { why })}</p>{/if}
        <DestinationFields {places} bind:place bind:name />
      </Dialog>
    {:else if ask.what === "sortUnit"}
      <Dialog
        title={t("units.warnTitle", { name: unit.name })}
        go={t("units.warnGo")}
        stay={t("units.warnStay")}
        ongo={() => setChoice(unit, { action: "sortFiles", confirmed: true })}
        onclose={close}
      >
        <p>{t("units.warnText", { why })}</p>
      </Dialog>
    {:else}
      <Dialog
        title={t("units.keepTitle", { name: unit.name })}
        go={t("units.keepGo")}
        stay={t("app.back")}
        ongo={() => keep(unit)}
        onclose={close}
      >
        <p>{t("units.keepText")}</p>
        <label class="marker"><input type="checkbox" bind:checked={marker} />{t("units.keepMarker")}</label>
      </Dialog>
    {/if}
  {/if}
{/if}

<style>
  .sides {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    gap: 24px;
    margin: 22px 0;
    align-items: start;
  }
  .sides ul {
    padding: 8px 0;
    margin-top: 10px;
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
  }
  .sides li {
    padding: 12px 20px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }
  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .line .count {
    margin-left: auto;
  }
  .samples {
    padding-left: 32px;
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 0 18px;
    padding-left: 32px;
    font-size: 14px;
  }
  .files {
    order: 3;
    flex-basis: 100%;
  }
  .clash > div {
    width: 220px;
  }
  .clash {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 14px;
  }
  .part {
    margin-top: 34px;
  }
  .units,
  .skips {
    padding: 8px 0;
    margin-top: 12px;
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
  }
  .units li {
    display: flex;
    gap: 16px;
    padding: 16px 20px;
  }
  .stack {
    position: relative;
    width: 34px;
    flex: none;
  }
  .stack :global(svg + svg) {
    position: absolute;
    top: 6px;
    left: 7px;
  }
  .about {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .goes {
    color: var(--move-ink);
    font-weight: 600;
  }
  summary {
    cursor: pointer;
    font-size: 14px;
  }
  .choices {
    display: grid;
    gap: 8px;
    align-content: start;
    width: 262px;
  }
  .skips li {
    padding: 12px 20px;
  }
  .skips .count {
    display: inline-block;
    min-width: 3ch;
    font-weight: 600;
  }
  /* Small enough for the open menu above to cover it, rounded corners and all.
     Its text still lines up with the dropdown's. */
  .choices .button {
    justify-self: start;
    min-height: 34px;
    margin: 2px 0 0 6px;
    padding: 4px 14px 4px 10px;
    border-radius: 17px;
    background: var(--ground);
    font-size: 14px;
  }
  .choices .button:hover:not(:disabled) {
    background: var(--tone);
  }
  .marker {
    display: flex;
    gap: 10px;
  }
</style>
