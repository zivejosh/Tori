<script lang="ts">
  import type { PresetInfo } from "../lib/bindings/PresetInfo";
  import type { Run } from "../lib/bindings/Run";
  import { structureName, t } from "../lib/i18n";
  import { language } from "../lib/language";

  interface Props {
    runs: Run[];
    presets: PresetInfo[];
    onopen: (run: number) => void;
    onclose: () => void;
  }
  let { runs, presets, onopen, onclose }: Props = $props();
  const date = new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" });
</script>

<section class="screen">
  <div class="scroll">
    <h1>{t("history.title")}</h1>
    {#if runs.length === 0}<p class="lead">{t("history.none")}</p>{/if}
    <ul class={{ sheet: runs.length > 0 }}>
      {#each runs as run (run.id)}
        {const when = $derived(date.format(run.startedAt * 1000))}
        <li>
          <span class="number">{when}</span>
          <strong>{run.undoes === null ? structureName(run.preset, presets) : t("history.undo")}</strong>
          <span class="quiet number">
            {t("history.moved", { count: run.moved })}{#if run.undone > 0}, {t("history.undone", {
                count: run.undone,
              })}{/if}
          </span>
          <button class="link" aria-label="{t('history.open')} {when}" onclick={() => onopen(run.id)}>
            {t("history.open")}
          </button>
        </li>
      {/each}
    </ul>
  </div>
  <footer class="actions">
    <button class="button" onclick={onclose}>{t("app.close")}</button>
  </footer>
</section>

<style>
  ul {
    margin-top: 20px;
    padding: 6px 0;
  }
  li {
    display: grid;
    grid-template-columns: 190px 1fr auto 60px;
    gap: 16px;
    align-items: center;
    padding: 14px 24px;
  }
</style>
