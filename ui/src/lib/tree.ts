/** One line of a folder tree. */
export interface Node {
  key: string;
  name: string;
  depth: number;
  /** Files in it, or null for a folder that is only on the way to others. */
  count: number | null;
  /** How full to draw it, from 0 to 1. */
  fill: number;
  problems?: number;
}

/** Turn "Downloads/Archives" style labels into the lines of a tree. */
export function tree(
  folders: { label: string; count: number | null; fill: number; problems?: number }[],
): Node[] {
  const nodes = new Map<string, Node>();
  for (const folder of folders) {
    const parts = folder.label.split("/");
    parts.forEach((name, depth) => {
      const key = parts.slice(0, depth + 1).join("/");
      if (!nodes.has(key)) nodes.set(key, { key, name, depth, count: null, fill: 0 });
    });
    Object.assign(nodes.get(folder.label)!, {
      count: folder.count,
      fill: folder.fill,
      problems: folder.problems,
    });
  }
  // By path, one part at a time, so that children follow their parent.
  const order = (a: Node, b: Node) => {
    const [x, y] = [a.key.split("/"), b.key.split("/")];
    for (let i = 0; i < Math.min(x.length, y.length); i++) {
      const difference = x[i]!.localeCompare(y[i]!);
      if (difference) return difference;
    }
    return x.length - y.length;
  };
  return [...nodes.values()].sort(order);
}
