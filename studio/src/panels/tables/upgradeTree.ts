// Upgrade tree layout for the Troops page: one faction's troop lines drawn
// left to right like a blueprint (root recruits on the left, upgrades to the
// right, branches fanning out). Pure functions so the layout is testable.

export type TroopRole = "infantry" | "archer" | "cavalry";

export interface TreeTroop {
  key: string;
  id: string;
  name: string;
  level: number | null;
  faction: string;
  upgrades: string[];
  role: TroopRole;
  isNative: boolean;
}

export interface TreeNode {
  troop: TreeTroop;
  depth: number;
  /** Row position in leaf units (a parent sits between its children). */
  row: number;
}

export interface TreeEdge {
  from: string;
  to: string;
}

export interface TreeLayout {
  nodes: TreeNode[];
  edges: TreeEdge[];
  depth: number;
  rows: number;
}

const bare = (id: string): string => id.trim().replace(/^.*\./, "").replace(/^trp_/, "");

/**
 * Lay out every troop line that starts in `faction`. Upgrade targets are
 * followed even into other factions (a mercenary line may end elsewhere);
 * a troop reachable from two parents is drawn once, under the first.
 */
export function layoutUpgradeTree(troops: TreeTroop[], faction: string): TreeLayout {
  const byId = new Map<string, TreeTroop>();
  for (const t of troops) byId.set(bare(t.id), t);
  const kids = (t: TreeTroop): TreeTroop[] =>
    t.upgrades
      .map(bare)
      .filter((u) => u && u !== "none" && u !== "0")
      .map((u) => byId.get(u))
      .filter((x): x is TreeTroop => x !== undefined);

  const members = troops.filter((t) => t.faction === faction);
  const reach = new Set<string>();
  const walk = (t: TreeTroop, seen: Set<string>) => {
    if (seen.has(t.id)) return;
    seen.add(t.id);
    reach.add(t.id);
    for (const k of kids(t)) walk(k, seen);
  };
  for (const m of members) walk(m, new Set());

  const hasParent = new Set<string>();
  for (const id of reach) {
    const t = byId.get(bare(id));
    if (t) for (const k of kids(t)) if (k.id !== t.id) hasParent.add(k.id);
  }
  // Lines with no upgrades at all (lords, merchants) are not a tree: leave them out.
  const roots = members.filter((m) => !hasParent.has(m.id) && kids(m).length > 0);

  const nodes: TreeNode[] = [];
  const edges: TreeEdge[] = [];
  const placed = new Set<string>();
  let nextRow = 0;
  let maxDepth = 0;
  const onPath = new Set<string>();
  const place = (t: TreeTroop, depth: number): number => {
    placed.add(t.id);
    onPath.add(t.id);
    maxDepth = Math.max(maxDepth, depth);
    const rows: number[] = [];
    for (const k of kids(t)) {
      if (onPath.has(k.id)) continue; // upgrade cycle: no edge back
      edges.push({ from: t.id, to: k.id });
      // A target already drawn under another troop gets the edge, not a copy.
      if (placed.has(k.id)) continue;
      rows.push(place(k, depth + 1));
    }
    onPath.delete(t.id);
    const row = rows.length > 0 ? (rows[0] + rows[rows.length - 1]) / 2 : nextRow++;
    nodes.push({ troop: t, depth, row });
    return row;
  };
  for (const r of roots) {
    if (!placed.has(r.id)) {
      place(r, 0);
      nextRow += 0.5; // a little air between separate lines
    }
  }
  return { nodes, edges, depth: maxDepth + 1, rows: Math.max(0, nextRow - 0.5) };
}

/** Role from the troop's inventory item types (kit `itp_type_*` names). */
export function roleFromItemTypes(types: string[]): TroopRole {
  if (types.includes("itp_type_horse")) return "cavalry";
  if (types.some((t) => t === "itp_type_bow" || t === "itp_type_crossbow" || t === "itp_type_musket" || t === "itp_type_pistol")) {
    return "archer";
  }
  return "infantry";
}
