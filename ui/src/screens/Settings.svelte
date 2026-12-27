<script lang="ts">
  import type { Settings } from "../lib/bindings/Settings";
  import type { Theme } from "../lib/bindings/Theme";
  import { t } from "../lib/i18n";

  interface Props {
    settings: Settings;
    /** Applies at once, unlike the rest. */
    ontheme: (theme: Theme) => void;
    onsave: (settings: Settings) => void;
    onclose: () => void;
  }
  let { settings, ontheme, onsave, onclose }: Props = $props();

  // A draft: nothing changes until Save.
  const start = () => ({
    never: settings.neverTouch.join("\n"),
    patterns: settings.patterns.join("\n"),
    kept: [...settings.keepTogether],
  });
  let draft = $state(start());
  const lines = (text: string) =>
    text
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean);

  function save(event: SubmitEvent) {
    event.preventDefault();
    onsave({
      neverTouch: lines(draft.never),
      patterns: lines(draft.patterns),
      keepTogether: draft.kept,
      theme: settings.theme,
    });
  }
</script>

<form class="screen" onsubmit={save}>
  <div class="scroll">
    <h1>{t("settings.title")}</h1>
    <fieldset>
      <legend>{t("settings.theme")}</legend>
      <div class="themes">
        {#each ["system", "light", "dark"] as const as theme (theme)}
          <label class={["theme", { on: settings.theme === theme }]}>
            <input
              type="radio"
              name="theme"
              checked={settings.theme === theme}
              onchange={() => ontheme(theme)}
            />
            <span class={["swatch", theme]} aria-hidden="true"><i></i></span>
            {t(`settings.theme.${theme}`)}
          </label>
        {/each}
      </div>
    </fieldset>
    <label class="block">
      <strong>{t("settings.never")}</strong>
      <span class="quiet">{t("settings.neverText")}</span>
      <textarea rows="4" bind:value={draft.never} spellcheck="false"></textarea>
    </label>
    <label class="block">
      <strong>{t("settings.patterns")}</strong>
      <span class="quiet">{t("settings.patternsText")}</span>
      <textarea rows="3" bind:value={draft.patterns} spellcheck="false"></textarea>
    </label>
    <h2>{t("settings.keep")}</h2>
    {#if draft.kept.length === 0}<p class="quiet">{t("settings.keepNone")}</p>{/if}
    <ul>
      {#each draft.kept as k (k.path + k.id)}
        <li>
          <span>{k.path}</span>
          <button
            type="button"
            class="link"
            aria-label={t("settings.forget", { name: k.path })}
            onclick={() => (draft.kept = draft.kept.filter((other) => other !== k))}
          >
            {t("settings.remove")}
          </button>
        </li>
      {/each}
    </ul>
  </div>
  <footer class="actions">
    <button type="button" class="button" onclick={onclose}>{t("app.close")}</button>
    <span class="gap"></span>
    <button class="button primary big">{t("settings.save")}</button>
  </footer>
</form>

<style>
  fieldset {
    margin-top: 22px;
  }
  legend,
  strong,
  h2 {
    padding: 0;
    font: 700 17px/1.4 var(--display);
  }
  .themes {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    margin-top: 10px;
  }
  .theme {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 22px 14px 18px;
    border: 0;
    border-radius: 28px;
    background: var(--sheet);
    font-weight: 600;
    cursor: pointer;
  }
  .theme.on {
    background: var(--move-soft);
  }
  /* A tiny window in each theme's own colours. */
  .swatch {
    display: grid;
    place-items: end;
    width: 46px;
    height: 32px;
    padding: 4px;
    border: 0;
    border-radius: 12px;
    background: #fff;
  }
  .swatch.dark {
    background: #0a0a0b;
  }
  .swatch.system {
    background: linear-gradient(115deg, #fff 50%, #0a0a0b 50%);
  }
  .swatch i {
    width: 16px;
    height: 9px;
    border-radius: 4px;
    background: #a00366;
  }
  .block {
    display: grid;
    gap: 4px;
    max-width: 640px;
    margin: 22px 0;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    max-width: 640px;
    padding: 6px 0;
    overflow-wrap: anywhere;
  }
</style>
