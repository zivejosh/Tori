<script lang="ts" generics="T extends string">
  // A dropdown in the app's own style. It keeps what the system one does:
  // arrows, Home and End, typing a name, Enter, Escape, and focus that stays put.
  import { onDestroy } from "svelte";
  import { fly } from "svelte/transition";
  import { prefersReducedMotion } from "svelte/motion";
  import { find, step, type Option } from "./menu";

  interface Props {
    value: T;
    options: Option<T>[];
    /** Says what is being chosen, for screen readers. */
    label: string;
    disabled?: boolean;
    /** Given this, the choice is only reported and `value` is left to the parent. */
    onchange?: (value: T) => void;
  }
  let { value = $bindable(), options, label, disabled = false, onchange }: Props = $props();

  const id = $props.id();
  const GAP = 8;
  let trigger: HTMLButtonElement;
  let menu: HTMLElement;
  let open = $state(false);
  let up = $state(false);
  let at = $state(0);
  let glider = $state({ top: 0, height: 0 });
  let typed = "";
  let typedAt = 0;
  let leaving: ReturnType<typeof setTimeout> | undefined;
  const CLOSING_MS = 190;
  let closing = $state(false);
  let closed: ReturnType<typeof setTimeout> | undefined;
  const chosen = $derived(options.findIndex((o) => o.value === value));

  function highlight(index: number, scroll = false) {
    at = index;
    const item = menu.querySelectorAll<HTMLElement>("[role=option]")[index];
    if (!item) return;
    glider = { top: item.offsetTop, height: item.offsetHeight };
    if (scroll) item.scrollIntoView({ block: "nearest" });
  }

  function show() {
    if (open || disabled) return;
    const box = trigger.getBoundingClientRect();
    menu.style.minWidth = `${box.width}px`;
    menu.style.maxHeight = "";
    // It may still be on its way out.
    clearTimeout(closed);
    closing = false;
    if (!menu.matches(":popover-open")) menu.showPopover();
    const [below, above] = [innerHeight - box.bottom, box.top].map((space) => space - 2 * GAP) as [
      number,
      number,
    ];
    up = menu.offsetHeight > below && above > below;
    menu.style.maxHeight = `${Math.min(340, up ? above : below)}px`;
    menu.style.left = `${Math.max(GAP, Math.min(box.left, innerWidth - menu.offsetWidth - GAP))}px`;
    menu.style.top = `${up ? box.top - GAP - menu.offsetHeight : box.bottom + GAP}px`;
    open = true;
    typed = "";
    trigger.focus();
    highlight(Math.max(chosen, 0), true);
  }
  function hide() {
    stay();
    if (!open) return;
    open = false;
    closing = true;
    // Taken away only once it has rolled up.
    closed = setTimeout(
      () => {
        closing = false;
        menu?.hidePopover();
      },
      prefersReducedMotion.current ? 0 : CLOSING_MS,
    );
  }
  // Moving the mouse away closes the menu. The short wait lets it cross the gap
  // between the button and the menu, or slip off an edge and come back.
  const stay = () => clearTimeout(leaving);
  function leave(event: PointerEvent) {
    if (!open || event.pointerType !== "mouse") return;
    stay();
    leaving = setTimeout(hide, 140);
  }
  onDestroy(() => {
    stay();
    clearTimeout(closed);
  });

  function pick(index: number) {
    const option = options[index];
    hide();
    if (!option || option.value === value) return;
    if (onchange) onchange(option.value);
    else value = option.value;
  }

  function keydown(event: KeyboardEvent) {
    const { key } = event;
    if (event.ctrlKey || event.metaKey) return;
    const typing = key.length === 1 && (key !== " " || (open && typed !== "" && Date.now() - typedAt < 700));
    const to = step(key, at, options.length);
    if (key === "Tab") return hide();
    if (typing) {
      show();
      typed = Date.now() - typedAt < 700 ? typed + key : key;
      typedAt = Date.now();
      const found = find(typed, options, at);
      if (found >= 0) highlight(found, true);
    } else if (!open && ["ArrowDown", "ArrowUp", "Enter", " "].includes(key)) show();
    else if (!open) return;
    else if (key === "Enter" || key === " ") pick(at);
    // Only the menu closes, not a dialog around it.
    else if (key === "Escape") hide();
    else if (to !== null) highlight(to, true);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  const inside = (event: Event) =>
    event.target instanceof Node && (menu.contains(event.target) || trigger.contains(event.target));
</script>

<svelte:window
  onpointerdown={(e) => !inside(e) && hide()}
  onscrollcapture={(e) => !inside(e) && hide()}
  onresize={hide}
  onblur={hide}
/>

<button
  type="button"
  class={["trigger", { open }]}
  bind:this={trigger}
  {disabled}
  role="combobox"
  aria-label={label}
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls="{id}-menu"
  aria-activedescendant={open ? `${id}-${at}` : undefined}
  onclick={() => (open ? hide() : show())}
  onkeydown={keydown}
  onkeyup={(e) => e.key === " " && e.preventDefault()}
  onblur={hide}
  onpointerenter={stay}
  onpointerleave={leave}
>
  <span class="value">
    {#key value}
      <span in:fly={{ y: 14, duration: prefersReducedMotion.current ? 0 : 260 }}>
        {options[chosen]?.label ?? ""}
      </span>
    {/key}
  </span>
  <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="m2.5 5 4.5 4.5L11.5 5" /></svg>
</button>

<!-- The button handles the keys. -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class={["menu", { up, closing }]}
  bind:this={menu}
  id="{id}-menu"
  popover="manual"
  role="listbox"
  tabindex="-1"
  aria-label={label}
  onpointerdown={(e) => e.preventDefault()}
  onpointerenter={stay}
  onpointerleave={leave}
>
  <span class="glider" style:height="{glider.height}px" style:translate="0 {glider.top}px"></span>
  {#each options as option, i (option.value)}
    <div
      class={["option", { active: i === at }]}
      id="{id}-{i}"
      role="option"
      tabindex="-1"
      aria-selected={i === chosen}
      style:--i={up ? options.length - 1 - i : i}
      style:--last={up ? i : options.length - 1 - i}
      onpointermove={() => i !== at && highlight(i)}
      onclick={() => pick(i)}
    >
      <span class="text">{option.label}</span>
      <svg class="tick" width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
        <path d="m2 7.5 3.5 3.5L12 3.5" />
      </svg>
    </div>
  {/each}
</div>

<style>
  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-width: 0;
    min-height: 42px;
    padding: 8px 14px 8px 16px;
    border: 0;
    border-radius: 21px;
    background: var(--tone);
    text-align: left;
    cursor: pointer;
    transition:
      background 200ms,
      border-radius 300ms,
      scale 160ms;
  }
  .trigger:hover:not(:disabled) {
    background: color-mix(in srgb, var(--tone) 90%, var(--ink));
  }
  .trigger:active:not(:disabled) {
    scale: 0.97;
  }
  .trigger.open:not(:disabled) {
    border-radius: 14px;
    background: var(--move-soft);
  }
  .trigger:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .value {
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }
  .value span {
    display: block;
    min-height: 1.5em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .trigger svg {
    transition: rotate 450ms var(--spring);
  }
  .trigger.open svg {
    rotate: -180deg;
  }

  .menu {
    position: fixed;
    inset: auto;
    width: max-content;
    max-width: min(360px, calc(100vw - 16px));
    margin: 0;
    padding: 8px;
    border: 0;
    border-radius: 24px;
    background: var(--menu);
    color: var(--ink);
    font:
      400 15px/1.4 system-ui,
      sans-serif;
    overflow: hidden auto;
    scrollbar-width: none;
    /* Rolls out from the button, and back into it. */
    --rolled: inset(0 6% 100% 6% round 24px);
    clip-path: var(--rolled);
    opacity: 0;
  }
  .menu.up {
    --rolled: inset(100% 6% 0 6% round 24px);
  }
  .menu:popover-open {
    clip-path: inset(0 round 24px);
    opacity: 1;
    transition:
      clip-path 420ms cubic-bezier(0.2, 0.9, 0.25, 1),
      opacity 90ms;
  }
  .menu.closing:popover-open {
    clip-path: var(--rolled);
    opacity: 0;
    pointer-events: none;
    transition:
      clip-path 180ms cubic-bezier(0.3, 0, 0.1, 1),
      opacity 70ms ease-in 110ms;
  }
  .glider {
    position: absolute;
    top: 0;
    left: 8px;
    right: 8px;
    border-radius: 18px;
    background: var(--move);
    transition:
      translate 320ms var(--spring),
      height 200ms;
  }
  .option {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 10px 14px;
    border-radius: 18px;
    cursor: pointer;
    transition: color 140ms;
  }
  .option.active {
    color: var(--on-move);
  }
  .menu:popover-open .option {
    animation: drop 460ms var(--spring) backwards;
    animation-delay: calc(min(var(--i), 8) * 32ms);
  }
  .menu.up:popover-open .option {
    animation-name: rise;
  }
  /* The far end goes first, so the menu seems to be drawn back in. */
  .menu.closing:popover-open .option {
    animation: lift 100ms ease-out forwards;
    animation-delay: calc(min(var(--last), 6) * 9ms);
  }
  .menu.up.closing:popover-open .option {
    animation-name: sink;
  }
  .menu.closing .glider {
    opacity: 0;
    transition: opacity 90ms ease-in 20ms;
  }
  .text {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .tick {
    visibility: hidden;
  }
  .option[aria-selected="true"] {
    font-weight: 650;
  }
  .option[aria-selected="true"] .tick {
    visibility: visible;
  }
  @starting-style {
    .menu:popover-open {
      clip-path: var(--rolled);
      opacity: 0;
    }
  }
  @keyframes drop {
    from {
      opacity: 0;
      translate: 0 -22px;
      scale: 0.9;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      translate: 0 22px;
      scale: 0.9;
    }
  }
  @keyframes lift {
    to {
      opacity: 0;
      translate: 0 -16px;
      scale: 0.94;
    }
  }
  @keyframes sink {
    to {
      opacity: 0;
      translate: 0 16px;
      scale: 0.94;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .trigger,
    .trigger svg,
    .menu,
    .menu:popover-open,
    .menu.closing:popover-open,
    .glider,
    .option {
      transition: none;
    }
    .menu:popover-open .option,
    .menu.closing:popover-open .option {
      animation: none;
    }
  }
</style>
