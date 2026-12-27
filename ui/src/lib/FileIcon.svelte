<script lang="ts">
  let { kind, isDir = false }: { kind: string; isDir?: boolean } = $props();
  const marks: Record<string, string> = {
    document: "M8.5 12h7M8.5 15h7M8.5 18h4",
    image: "m8 18 3-4 2 2 1.5-1.5L17 18z",
    video: "m10.5 12 5 3-5 3z",
    audio: "M10 18v-6l5-1v6M10 18a1.3 1.3 0 1 1-2.6 0 1.3 1.3 0 0 1 2.6 0",
    archive: "M12 4v2m0 2v2m0 2v2m-1.5 0h3v3h-3z",
    installer: "M12 10v6m-2.5-2.5L12 16l2.5-2.5M9 18.5h6",
    code: "m10 12-2 2.5 2 2.5m4-5 2 2.5-2 2.5",
  };
</script>

<svg width="20" height="20" viewBox="0 0 24 24" aria-hidden="true">
  {#if isDir}
    <path d="M5 8h15v10.5H5zM3 15.500V5.500h5l1.5 2" />
  {:else}
    <path d="M5.5 3h8.500l4.5 4.500V21h-13zM14 3v4.500h4.5" />
    <path d={marks[kind] ?? ""} />
  {/if}
</svg>

<style>
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
</style>
