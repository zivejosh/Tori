<script lang="ts">
  // A moulded folder. Papers rise out of it and it takes on colour as it fills.
  let { fill = 1, size = 24 }: { fill?: number; size?: number } = $props();
  const level = $derived(Math.max(0, Math.min(1, fill)));
</script>

<svg width={size} height={size * 0.875} viewBox="0 0 48 42" aria-hidden="true" style:--level="{level * 100}%">
  <path
    class="back"
    d="M2 13a9 9 0 0 1 9-9h6.5a8 8 0 0 1 5.8 2.5l1.2 1.2A5 5 0 0 0 28 9h9a9 9 0 0 1 9 9v12H2z"
  />
  <rect class="paper" x="8.5" y={18 - 6.5 * level} width="31" height="20" rx="5" />
  <path class="front" d="M2 25a8 8 0 0 1 8-8h28a8 8 0 0 1 8 8v5a10 10 0 0 1-10 10H12A10 10 0 0 1 2 30z" />
  <path class="shine" d="M11 23.5h9" />
</svg>

<style>
  svg {
    flex: none;
  }
  .back {
    fill: color-mix(in srgb, #6b0044 var(--level), var(--mark));
  }
  .paper {
    fill: #fff;
    opacity: var(--level);
  }
  .front {
    fill: color-mix(in srgb, var(--move) var(--level), var(--empty));
  }
  .shine {
    fill: none;
    stroke: #fff;
    stroke-width: 4;
    stroke-linecap: round;
    opacity: 0.28;
  }
</style>
