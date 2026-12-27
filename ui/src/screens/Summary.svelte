<script lang="ts">
  import { api } from "../lib/api";
  import type { HistoryRow } from "../lib/bindings/HistoryRow";
  import type { RunSummary } from "../lib/bindings/RunSummary";
  import type { UndoScope } from "../lib/bindings/UndoScope";
  import FolderIcon from "../lib/FolderIcon.svelte";
  import { hint, skipped, t } from "../lib/i18n";
  import VirtualList from "../lib/VirtualList.svelte";

  interface Props {
    summary: RunSummary;
    onundo: (scope: UndoScope, expected: { from: Record<string, number> }) => void;
    onagain: () => void;
    onclose: () => void;
    onerror: (e: unknown) => void;
  }
  let { summary, onundo, onagain, onclose, onerror }: Props = $props();

  const PAGE = 200;
  const run = $derived(summary.run);
  const remaining = $derived(run.moved - run.undone);
  let rows = $state.raw<HistoryRow[]>([]);
  let more = true;
  let loading = false;

  async function load() {
    if (loading || !more) return;
    loading = true;
    try {
      const next = await api.runRows(run.id, rows.length, PAGE);
      rows = [...rows, ...next];
      more = next.length === PAGE;
    } catch (e) {
      onerror(e);
    }
    loading = false;
  }
  function fate(r: HistoryRow): string {
    if (r.status === "undone") return t("summary.undoneAlready");
    const reason = r.problem ? `: ${skipped(r.problem)}` : "";
    return r.status === "failed" ? t("summary.notMoved") + reason : "";
  }
</script>

<section class="screen">
  <div class="scroll">
    <h1>
      {run.undoes === null
        ? t("summary.moved", { count: run.moved })
        : t("summary.undone", { count: run.moved })}
    </h1>
    {#if run.undoes !== null}
      <p class="lead">{t("summary.emptyFolders")}</p>
    {:else if run.state === "cancelled"}
      <p class="lead">{t("summary.cancelled")}</p>
    {:else if run.state === "interrupted"}
      <p class="lead">{t("summary.interrupted")}</p>
    {/if}
    {#if run.undone > 0}
      <p class="lead">{t("summary.undone", { count: run.undone })}</p>
    {/if}

    {#if summary.folders.length > 0}
      <h2>{t("summary.where")}</h2>
      <ul class="folders">
        {#each summary.folders as [label, count] (label)}
          <li>
            <FolderIcon />
            <span class="name">{label}</span>
            <span class="number quiet">{t("history.moved", { count })}</span>
            {#if run.undoes === null}
              <button
                class="link"
                aria-label={t("summary.undoFolderLabel", { count, folder: label })}
                onclick={() => onundo({ what: "folder", label }, { from: { [label]: count } })}
              >
                {t("summary.undoFolder", { count })}
              </button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if summary.folders.some(([label]) => label.endsWith("/Unsorted"))}
        <p class="quiet">{t("summary.unsorted")}</p>
      {/if}
    {/if}

    {#if summary.skips.length > 0}
      <h2>{t("skips.title", { count: summary.skips.reduce((sum, [, n]) => sum + n, 0) })}</h2>
      <ul class="skips">
        {#each summary.skips as [reason, count] (JSON.stringify(reason))}
          <li>
            <strong class="number">{count}</strong>
            {skipped(reason)}.
            {#if hint(reason)}<span class="quiet">{hint(reason)}</span>{/if}
          </li>
        {/each}
      </ul>
      <button class="link" onclick={onagain}>{t("summary.leftovers")}</button>
    {/if}

    {#if run.moved + run.failed > 0}
      <details ontoggle={(e) => e.currentTarget.open && rows.length === 0 && load()}>
        <summary><h2>{t("summary.files")}</h2></summary>
        <div class="files">
          <VirtualList items={rows} key={(r) => r.id} role="table" label={t("summary.files")} onend={load}>
            {#snippet head()}
              <div class="row head" role="row">
                <span role="columnheader">{t("table.name")}</span>
                <span role="columnheader">{t("table.from")}</span>
                <span role="columnheader">{t("table.to")}</span>
                <span role="columnheader"></span>
              </div>
            {/snippet}
            {#snippet row(r: HistoryRow, index: number)}
              <div class="row" role="row" aria-rowindex={index + 2}>
                <span role="cell">{r.name}</span>
                <span role="cell">{r.from}</span>
                <span role="cell">{r.to}</span>
                <span role="cell">
                  {#if r.status === "done" && run.undoes === null}
                    <button
                      class="link"
                      onclick={() => onundo({ what: "file", id: r.id }, { from: { [r.to]: 1 } })}
                    >
                      {t("summary.undoFile")}
                    </button>
                  {:else}{fate(r)}{/if}
                </span>
              </div>
            {/snippet}
          </VirtualList>
        </div>
      </details>
    {/if}
  </div>
  <footer class="actions">
    <button class="button" onclick={onclose}>{t("app.history")}</button>
    <span class="gap"></span>
    {#if run.undoes === null && remaining > 0}
      <button
        class="button"
        onclick={() => onundo({ what: "all" }, { from: Object.fromEntries(summary.folders) })}
      >
        {t("summary.undoAll")}
      </button>
    {/if}
    <button class="button primary big" onclick={onagain}>{t("summary.again")}</button>
  </footer>
</section>

<style>
  h2 {
    margin: 26px 0 8px;
  }
  .folders {
    padding: 8px 0;
    max-width: 680px;
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
  }
  .folders li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 20px;
  }
  .name {
    flex: 1;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .folders button {
    min-width: 88px;
    text-align: right;
  }
  .skips li {
    padding: 3px 0;
  }
  details h2 {
    display: inline;
  }
  details summary {
    margin: 26px 0 8px;
    cursor: pointer;
  }
  .files {
    max-height: 420px;
  }
  .row {
    display: grid;
    grid-template-columns: 3fr 2fr 2fr 2fr;
    align-items: center;
    height: var(--row);
    font-size: 14px;
  }
  .row span {
    padding-right: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head {
    position: sticky;
    top: 0;
    font-weight: 700;
    background: var(--ground);
  }
</style>
