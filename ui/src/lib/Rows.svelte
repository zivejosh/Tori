<script lang="ts">
  // The files behind a count, loaded a page at a time.
  import { api } from "./api";
  import type { Filter } from "./bindings/Filter";
  import type { Row } from "./bindings/Row";
  import { t, why } from "./i18n";
  import type { Unticked } from "./selection";
  import VirtualList from "./VirtualList.svelte";

  interface Props {
    planId: string;
    filter: Filter;
    unticked?: Unticked;
    disabled?: boolean;
    onanswer?: (row: Row) => void;
    onerror: (e: unknown) => void;
  }
  let { planId, filter, unticked, disabled = false, onanswer, onerror }: Props = $props();
  const PAGE = 100;
  let rows = $state.raw<Row[]>([]);
  let more = $state(true);
  let loading = false;

  async function load() {
    if (loading || !more) return;
    loading = true;
    try {
      const next = await api.planRows(planId, filter, "name", rows.length, PAGE);
      rows = [...rows, ...next];
      more = next.length === PAGE;
    } catch (e) {
      onerror(e);
    }
    loading = false;
  }
  void load();

  function note(row: Row): string {
    const becomes = row.newName ? `${t("preview.becomes", { name: row.newName })}; ` : "";
    return becomes + (row.reason ? why(row.reason) : "");
  }

  function toggle(row: Row, keep: boolean) {
    if (!unticked || row.id === null) return;
    const next = new Map(unticked.rows);
    if (keep) next.delete(row.id);
    else next.set(row.id, { from: row.from, to: row.to, rule: row.rule });
    unticked.rows = next;
  }
</script>

<div class="rows">
  <VirtualList items={rows} key={(r) => r.path} role="list" label={t("preview.files")} onend={load}>
    {#snippet row(row: Row, index: number)}
      <div class="row" role="listitem" aria-posinset={index + 1} aria-setsize={more ? -1 : rows.length}>
        {#if unticked && row.id !== null}
          <label title={row.path}>
            <input
              type="checkbox"
              {disabled}
              checked={!unticked.rows.has(row.id)}
              onchange={(e) => toggle(row, e.currentTarget.checked)}
            />
            <span>{row.name}</span>
          </label>
          {const text = $derived(note(row))}
          <span class="quiet">{text}</span>
        {:else}
          <span title={row.path}>{row.name}</span>
          <span class="quiet">{row.from}</span>
          {#if onanswer}
            <button class="link" onclick={() => onanswer(row)}>{t("skips.answer")}</button>
          {/if}
        {/if}
      </div>
    {/snippet}
  </VirtualList>
</div>

<style>
  .rows {
    margin: 6px 0;
    max-height: 300px;
    border-radius: 18px;
    background: var(--tone);
    overflow: hidden;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    height: var(--row);
    padding: 0 12px;
    font-size: 14px;
    white-space: nowrap;
  }
  .row > * {
    min-width: 0;
  }
  .row span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .quiet {
    flex: 1;
  }
  .link {
    flex: none;
  }
  label {
    display: flex;
    align-items: center;
    gap: 9px;
    max-width: 60%;
  }
</style>
