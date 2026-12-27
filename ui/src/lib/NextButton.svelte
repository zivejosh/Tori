<script lang="ts">
  /** The one thing to press to carry on. */
  let {
    label,
    disabled = false,
    onclick,
  }: { label: string; disabled?: boolean; onclick: () => void } = $props();
</script>

<button class="button primary big" {disabled} {onclick}>
  {label}
  <svg width="22" height="22" viewBox="0 0 22 22" aria-hidden="true">
    <path d="M3 11h15m-6-6.5 6.5 6.5-6.5 6.5" />
  </svg>
</button>

<style>
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
