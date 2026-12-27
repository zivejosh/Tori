<script lang="ts">
  // Pick one of the folders being tidied, and optionally a folder inside it.
  import type { PlaceInfo } from "./bindings/PlaceInfo";
  import { t } from "./i18n";
  import Select from "./Select.svelte";

  interface Props {
    places: PlaceInfo[];
    place: string;
    name: string;
  }
  let { places, place = $bindable(), name = $bindable() }: Props = $props();
</script>

<div>
  <span>{t("preview.changePlace")}</span>
  <Select
    bind:value={place}
    label={t("preview.changePlace")}
    options={places.map((p) => ({ value: p.place, label: p.label }))}
  />
</div>
<label>
  {t("preview.changeName")}
  <input type="text" bind:value={name} spellcheck="false" />
</label>

<style>
  div,
  label {
    display: grid;
    gap: 4px;
  }
</style>
