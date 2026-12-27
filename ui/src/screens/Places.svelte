<script lang="ts">
  import type { Place } from "../lib/bindings/Place";
  import type { PlaceInfo } from "../lib/bindings/PlaceInfo";
  import FolderIcon from "../lib/FolderIcon.svelte";
  import { t } from "../lib/i18n";
  import NextButton from "../lib/NextButton.svelte";

  interface Props {
    places: PlaceInfo[];
    chosen: Place[];
    onnext: () => void;
  }
  let { places, chosen = $bindable(), onnext }: Props = $props();
  const mac = navigator.userAgent.includes("Mac");
</script>

<section class="screen">
  <div class="scroll">
    <h1>{t("places.title")}</h1>
    <p class="lead">{t("places.lead")}</p>
    {#if places.length === 0}
      <p class="notice">{t("places.none")}</p>
    {/if}
    <ul>
      {#each places as p (p.place)}
        {const on = $derived(chosen.includes(p.place))}
        <li>
          <label class={{ on }}>
            <input type="checkbox" value={p.place} bind:group={chosen} />
            <FolderIcon size={80} fill={on ? 1 : 0} />
            <span class="label">{p.label}</span>
            <span class="path quiet" title={p.path}>{p.path}</span>
          </label>
        </li>
      {/each}
    </ul>
    {#if mac}<p class="quiet">{t("places.macos")}</p>{/if}
  </div>
  <footer class="actions">
    <span class="gap">
      {chosen.length > 0 ? t("places.chosen", { count: chosen.length }) : t("places.pickOne")}
    </span>
    <NextButton label={t("places.next")} disabled={chosen.length === 0} onclick={onnext} />
  </footer>
</section>

<style>
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 16px;
    margin: 22px 0 20px;
  }
  label {
    position: relative;
    display: grid;
    justify-items: start;
    padding: 20px 24px 16px;
    border: 0;
    border-radius: 32px;
    background: var(--sheet);
    cursor: pointer;
    transition:
      transform 160ms,
      background 160ms;
  }
  label:hover {
    background: var(--tone);
  }
  label.on {
    background: var(--move-soft);
  }
  label.on:hover {
    background: color-mix(in srgb, var(--move-soft) 93%, var(--ink));
  }
  label:active {
    transform: scale(0.98);
  }
  label:has(:focus-visible) {
    outline: 3px solid var(--focus);
    outline-offset: 3px;
  }
  label input {
    position: absolute;
    top: 16px;
    right: 16px;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    outline: none;
  }
  .label {
    margin-top: 10px;
    font: 700 20px/1.3 var(--display);
  }
  .path {
    max-width: 100%;
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: reduce) {
    label {
      transition: none;
    }
  }
</style>
