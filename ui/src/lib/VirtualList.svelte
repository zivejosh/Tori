<script lang="ts" generics="T">
  // A long list that only draws the rows in view. Every row is the same height
  // and one line long, so where each one goes is plain arithmetic.
  import type { Snippet } from "svelte";

  interface Props {
    items: T[];
    key: (item: T) => string | number;
    /** Draws one row, which must be as tall as `--row` says. */
    row: Snippet<[item: T, index: number]>;
    role: "list" | "table";
    label: string;
    height?: number;
    head?: Snippet;
    /** The end is near; there may be more to load. */
    onend?: () => void;
  }
  let { items, key, row, role, label, height = 32, head, onend }: Props = $props();

  /** Rows drawn beyond each edge, so that quick scrolling shows no gaps. */
  const SPARE = 10;
  let top = $state(0);
  let view = $state(0);
  const first = $derived(Math.max(0, Math.floor(top / height) - SPARE));
  const last = $derived(Math.min(items.length, Math.ceil((top + view) / height) + SPARE));
  const drawn = $derived(items.slice(first, last));

  /** Text that does not fit can be read in full by pointing at it. */
  function reveal(e: PointerEvent & { currentTarget: HTMLElement }) {
    const text = e.target as HTMLElement;
    if (text !== e.currentTarget && text.scrollWidth > text.clientWidth) text.title ||= text.innerText;
  }

  function moved(e: UIEvent & { currentTarget: HTMLElement }) {
    top = e.currentTarget.scrollTop;
    if (last === items.length) onend?.();
  }
</script>

<!-- A scrolling area must be reachable with the keyboard. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="view"
  {role}
  aria-label={label}
  aria-rowcount={role === "table" ? items.length + 1 : undefined}
  tabindex="0"
  bind:clientHeight={view}
  onscroll={moved}
  onpointerover={reveal}
  style:--row="{height}px"
>
  {@render head?.()}
  <div
    role={role === "table" ? "rowgroup" : "presentation"}
    style:padding-top="{first * height}px"
    style:padding-bottom="{(items.length - last) * height}px"
  >
    {#each drawn as item, i (key(item))}{@render row(item, first + i)}{/each}
  </div>
</div>

<style>
  .view {
    height: 100%;
    max-height: inherit;
    overflow: auto;
    /* Rows come and go above the view; the browser must not "correct" that. */
    overflow-anchor: none;
  }
</style>
