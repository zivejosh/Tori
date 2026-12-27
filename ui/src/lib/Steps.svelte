<script lang="ts">
  // The steps are buttons: go back to any earlier one, or on to the next.
  import { t } from "./i18n";

  export interface Step {
    name: "places" | "structure" | "preview" | "run";
    /** Go there, or null if it cannot be opened yet. */
    open: (() => void) | null;
  }
  /** `locked` says why the other steps cannot be opened. */
  let { steps, current, locked }: { steps: Step[]; current: number; locked: string } = $props();
</script>

<ol aria-label={t("app.steps")}>
  {#each steps as step, i (step.name)}
    {const state = $derived(i === current ? "now" : i < current ? "done" : "later")}
    <li class={state}>
      <button
        class={state}
        disabled={i !== current && !step.open}
        aria-current={i === current ? "step" : undefined}
        title={i !== current && !step.open ? locked : undefined}
        onclick={() => i !== current && step.open?.()}
      >
        <span class="badge">
          {#if state === "done"}
            <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
              <path d="m3 8.5 3.5 3.5L13 4.5" />
            </svg>
            <span class="hidden">{t("steps.done")}</span>
          {:else}{i + 1}{/if}
        </span>
        <span class="text">{t(`step.${step.name}`)}</span>
      </button>
    </li>
  {/each}
</ol>

<style>
  ol {
    display: flex;
    gap: 34px;
  }
  li {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  /* The path to the next step. */
  li + li::before {
    content: "";
    position: absolute;
    left: -25px;
    top: calc(50% - 3px);
    width: 16px;
    height: 6px;
    border-radius: 3px;
    background: var(--tone);
  }
  li.done + li::before {
    background: var(--move);
  }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 54px;
    padding: 6px 14px 6px 9px;
    border: 0;
    border-radius: 27px;
    background: var(--tone);
    font-family: var(--display);
    font-size: 16px;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
    transition:
      transform 160ms,
      border-radius 160ms,
      background 160ms;
  }
  button.done {
    background: var(--move-soft);
  }
  button:hover:not(:disabled, .now) {
    background: color-mix(in srgb, var(--tone) 90%, var(--ink));
  }
  button.done:hover:not(:disabled) {
    background: color-mix(in srgb, var(--move-soft) 90%, var(--ink));
  }
  button:active:not(:disabled, .now) {
    transform: scale(0.97);
    border-radius: 18px;
  }
  button.now {
    background: var(--move);
    color: var(--on-move);
    cursor: default;
  }
  button:disabled {
    background: var(--sheet);
    color: var(--quiet);
    cursor: default;
  }
  .badge {
    display: grid;
    place-items: center;
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--ground);
    color: var(--ink);
    font-weight: 800;
  }
  .now .badge {
    background: #fff;
    color: #a00366;
  }
  .done .badge {
    background: var(--move);
    color: var(--on-move);
  }
  button:disabled .badge {
    background: var(--tone);
    color: var(--quiet);
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .text {
    line-height: 1.15;
  }
  @media (max-width: 940px) {
    ol {
      gap: 16px;
    }
    li + li::before {
      left: -13px;
      width: 10px;
    }
    button {
      font-size: 14px;
      gap: 7px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    button {
      transition: none;
    }
  }
</style>
