<script lang="ts">
  // A read-only folder tree. Arrow keys move through it, as in a file manager.
  import FolderIcon from "./FolderIcon.svelte";
  import { t } from "./i18n";
  import { language } from "./language";
  import type { Node } from "./tree";

  let { nodes, label }: { nodes: Node[]; label: string } = $props();
  let current = $state(0);
  let list: HTMLUListElement;
  const number = new Intl.NumberFormat(language);

  function parent(index: number): number {
    const depth = nodes[index]?.depth ?? 0;
    for (let i = index - 1; i >= 0; i--) if (nodes[i]!.depth < depth) return i;
    return index;
  }

  function move(event: KeyboardEvent) {
    const last = nodes.length - 1;
    const to: Record<string, number> = {
      ArrowDown: Math.min(current + 1, last),
      ArrowUp: Math.max(current - 1, 0),
      Home: 0,
      End: last,
      ArrowLeft: parent(current),
      ArrowRight: (nodes[current + 1]?.depth ?? 0) > (nodes[current]?.depth ?? 0) ? current + 1 : current,
    };
    const next = to[event.key];
    if (next === undefined) return;
    event.preventDefault();
    current = next;
    (list.children[next] as HTMLElement | undefined)?.focus();
  }
</script>

<ul role="tree" aria-label={label} bind:this={list} onkeydown={move}>
  {#each nodes as node, i (node.key)}
    <li
      role="treeitem"
      aria-level={node.depth + 1}
      aria-selected={i === current}
      tabindex={i === Math.min(current, nodes.length - 1) ? 0 : -1}
      onfocus={() => (current = i)}
      data-folder={node.key}
      style:padding-left="{node.depth * 20 + 4}px"
    >
      <FolderIcon fill={node.fill} />
      <span class="name">{node.name}</span>
      {#if node.problems}
        <span class="problems" title={t("skips.title", { count: node.problems })}>
          <span aria-hidden="true">!</span>
          {number.format(node.problems)}
          <span class="hidden">{t("summary.notMoved")}</span>
        </span>
      {/if}
      {#if node.count !== null}<span class="count number">{number.format(node.count)}</span>{/if}
    </li>
  {/each}
</ul>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px;
    border-radius: 8px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    margin-left: auto;
    padding-left: 8px;
    color: var(--quiet);
  }
  .problems {
    padding: 0 7px;
    border-radius: 5px;
    background: var(--skip-soft);
    color: var(--skip);
    font-size: 13px;
    font-weight: 600;
  }
</style>
