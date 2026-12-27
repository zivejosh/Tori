<script lang="ts">
  import type { Place } from "../lib/bindings/Place";
  import type { PlaceInfo } from "../lib/bindings/PlaceInfo";
  import type { PresetInfo } from "../lib/bindings/PresetInfo";
  import type { Structure as StructureDraft } from "../lib/bindings/Structure";
  import Dialog from "../lib/Dialog.svelte";
  import FolderIcon from "../lib/FolderIcon.svelte";
  import { structureName, t, type Key } from "../lib/i18n";
  import { language } from "../lib/language";
  import NextButton from "../lib/NextButton.svelte";
  import { fits, freeName } from "../lib/structure";
  import { tree } from "../lib/tree";
  import Tree from "../lib/Tree.svelte";

  interface Props {
    presets: PresetInfo[];
    places: PlaceInfo[];
    chosen: Place[];
    preset: string;
    /** Files seen so far while a scan is running. */
    scanning: number | null;
    onback: () => void;
    onnext: () => void;
    onedit: (draft: StructureDraft) => void;
    ondelete: (id: string) => void;
  }
  let {
    presets,
    places,
    chosen,
    preset = $bindable(),
    scanning,
    onback,
    onnext,
    onedit,
    ondelete,
  }: Props = $props();
  let deleting = $state<PresetInfo | null>(null);

  const place = (name: Place) => places.find((p) => p.place === name)?.label ?? t(`place.${name}`);
  const list = new Intl.ListFormat(language, { type: "conjunction" });
  const title = (p: PresetInfo) => structureName(p.id, presets);

  function shape(p: PresetInfo) {
    const example = (part: string) =>
      part.replace(/\{(year|month|ext)\}/g, (_, token: string) => t(`token.${token}` as Key));
    const unusedRest = p.id === "photos-by-date" || (p.custom && p.draft.leaveRest);
    return tree(
      p.folders
        .filter((f) => !unusedRest || f.rule !== "Unsorted")
        .map((f) => ({
          label: [...(f.place ? [place(f.place)] : []), ...f.parts.map(example)].join("/"),
          count: null,
          fill: 1,
        })),
    );
  }
  const current = $derived(presets.find((p) => p.id === preset));

  const blank = () =>
    onedit({ id: "", name: freeName(t("editor.firstName"), presets), folders: [], leaveRest: true });
  const copy = (p: PresetInfo) =>
    onedit({ ...p.draft, id: "", name: freeName(t("editor.copyName", { name: title(p) }), presets) });
</script>

<section class="screen">
  <div class="scroll">
    <h1 id="structure-title">{t("structure.title")}</h1>
    <p class="lead">{t("structure.lead")}</p>
    <div class="columns">
      <div class="list">
        <button class="make" disabled={scanning !== null} onclick={blank}>
          <span class="plus" aria-hidden="true"></span>
          <span>
            <strong>{t("structure.makeOwn")}</strong>
            <span class="quiet">{t("structure.makeOwnText")}</span>
          </span>
        </button>
        <div class="list" role="radiogroup" aria-labelledby="structure-title">
          {#each presets as p (p.id)}
            {const ok = $derived(fits(p, chosen))}
            <div class={["card", { on: preset === p.id && ok, off: !ok }]}>
              <label>
                <input type="radio" value={p.id} bind:group={preset} disabled={!ok || scanning !== null} />
                <span>
                  <strong>{title(p)}</strong>
                  <span class="quiet">
                    {p.custom ? t("structure.yours") : t(`preset.${p.id}.text` as Key)}
                  </span>
                  {#if !ok}
                    <span class="need">
                      {t("structure.notChosen", { places: list.format(p.appliesTo.map(place)) })}
                    </span>
                  {/if}
                </span>
              </label>
              {#if preset === p.id && ok}
                <div class="tools">
                  {#if p.custom}
                    <button class="button small" disabled={scanning !== null} onclick={() => onedit(p.draft)}>
                      {t("structure.edit")}
                    </button>
                  {/if}
                  <button class="button small" disabled={scanning !== null} onclick={() => copy(p)}>
                    {t("structure.copy")}
                  </button>
                  {#if p.custom}
                    <button class="button small" disabled={scanning !== null} onclick={() => (deleting = p)}>
                      {t("structure.delete")}
                    </button>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </div>
      {#if current}
        <div class="shape sheet">
          <h2><FolderIcon size={30} />{title(current)}</h2>
          <Tree nodes={shape(current)} label={title(current)} />
          {#if current.appliesTo.length > 0 && chosen.length > current.appliesTo.length}
            <p class="quiet">
              {t("structure.only", { places: list.format(current.appliesTo.map(place)) })}
            </p>
          {/if}
          {#if current.custom && current.draft.leaveRest}
            <p class="quiet">{t("structure.leavesRest")}</p>
          {/if}
        </div>
      {/if}
    </div>
  </div>
  <footer class="actions">
    <button class="button" onclick={onback} disabled={scanning !== null}>{t("app.back")}</button>
    {#if scanning !== null}
      <progress aria-label={t("structure.scanning", { count: scanning })}></progress>
      <span class="gap number">{t("structure.scanning", { count: scanning })}</span>
    {:else}
      <span class="gap">
        {#if current && fits(current, chosen)}{t("structure.chosen", { name: title(current) })}{/if}
      </span>
    {/if}
    <NextButton
      label={t("structure.next")}
      disabled={scanning !== null || !current || !fits(current, chosen)}
      onclick={onnext}
    />
  </footer>
</section>

{#if deleting}
  {const gone = $derived(deleting)}
  <Dialog
    title={t("structure.deleteTitle", { name: gone.name })}
    go={t("structure.deleteGo")}
    stay={t("structure.deleteStay")}
    ongo={() => ondelete(gone.id)}
    onclose={() => (deleting = null)}
  >
    <p>{t("structure.deleteText")}</p>
  </Dialog>
{/if}

<style>
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 32px;
    margin-top: 24px;
    align-items: start;
  }
  .list {
    display: grid;
    gap: 12px;
  }
  .card {
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
  }
  .card.on {
    background: var(--move-soft);
  }
  .card.off {
    border: 0;
    background: transparent;
  }
  .card:has(input:focus-visible) {
    outline: 3px solid var(--focus);
    outline-offset: 3px;
  }
  label {
    display: flex;
    gap: 14px;
    padding: 18px 22px;
    cursor: pointer;
  }
  .off label {
    cursor: default;
  }
  label input {
    margin-top: 2px;
    outline: none;
  }
  strong {
    display: block;
    font: 700 18px/1.4 var(--display);
  }
  label span span {
    display: block;
  }
  .need {
    margin-top: 4px;
    font-weight: 600;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 0 22px 20px 58px;
  }
  .make {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 18px 22px;
    border: 0;
    border-radius: 28px;
    background: var(--tone);
    text-align: left;
    cursor: pointer;
  }
  .tools .button {
    background: var(--ground);
  }
  .tools .button:hover {
    background: var(--tone);
  }
  .make:hover:not(:disabled) {
    background: color-mix(in srgb, var(--tone) 90%, var(--ink));
  }
  .plus {
    flex: none;
    width: 44px;
    height: 44px;
    border: 0;
    border-radius: 50%;
    background:
      linear-gradient(#fff, #fff) center / 18px 4px no-repeat,
      linear-gradient(#fff, #fff) center / 4px 18px no-repeat,
      var(--move);
  }
  .shape {
    position: sticky;
    top: 0;
    display: grid;
    gap: 12px;
    padding: 24px;
  }
  .shape h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    overflow-wrap: anywhere;
  }
  @media (max-width: 820px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
