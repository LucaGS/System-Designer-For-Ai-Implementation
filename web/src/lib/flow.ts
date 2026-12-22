import { MarkerType, type Edge, type Node } from '@xyflow/svelte';
import { RELATION_NAMES, type Design, type Element, type Position, type Relation, type View } from './model';

export type ElementNode = Node<{ element: Element }, 'element'>;
export type RelationEdge = Edge<{ relation: Relation }>;

/** Builds the nodes of a view. Unchanged ones stay the same object, so only changes are rendered. */
export function toNodes(design: Design, view: View, previous: ElementNode[]): ElementNode[] {
  const old = new Map(previous.map((node) => [node.id, node]));
  const elements = new Map(design.elements.map((element) => [element.id, element]));
  return view.nodes.flatMap(({ element: id, x, y }) => {
    const element = elements.get(id);
    if (!element) return [];
    const node = old.get(id);
    if (node && node.data.element === element && node.position.x === x && node.position.y === y) {
      return [node];
    }
    return [{ ...node, id, type: 'element' as const, position: { x, y }, data: { element } }];
  });
}

export function toEdges(design: Design, view: View, previous: RelationEdge[]): RelationEdge[] {
  const old = new Map(previous.map((edge) => [edge.id, edge]));
  const positions = new Map(view.nodes.map((node) => [node.element, node]));
  const drawnBetween = new Map<string, number>();
  return design.relations.flatMap((relation) => {
    const from = positions.get(relation.from);
    const to = positions.get(relation.to);
    if (!from || !to) return [];
    const pair = [relation.from, relation.to].sort().join(' ');
    const index = drawnBetween.get(pair) ?? 0;
    drawnBetween.set(pair, index + 1);
    const [sourceHandle, targetHandle] = lineSides(from, to, index);
    const edge = old.get(relation.id);
    if (
      edge?.data?.relation === relation &&
      edge.sourceHandle === sourceHandle &&
      edge.targetHandle === targetHandle
    ) {
      return [edge];
    }
    return [
      {
        ...edge,
        id: relation.id,
        source: relation.from,
        target: relation.to,
        sourceHandle,
        targetHandle,
        label: relationLabel(relation),
        markerEnd: { type: MarkerType.ArrowClosed, width: 18, height: 18, color: 'var(--ink-soft)' },
        data: { relation },
      },
    ];
  });
}

export function relationLabel({ kind, label, cardinality }: Relation): string {
  const text = label || RELATION_NAMES[kind];
  return cardinality ? `${text} (${cardinality})` : text;
}

/**
 * Picks where a line starts and ends. The first line between two elements connects the sides that
 * face each other. Further ones take an arc around, because they would otherwise cover the first.
 */
export function lineSides(from: Position, to: Position, index: number): [string, string] {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  // Elements are wider than high, so side by side starts at a larger distance than one above the other.
  const sideBySide = Math.abs(dx) > Math.abs(dy) * 1.5;
  switch (index % 3) {
    case 1:
      return sideBySide ? ['bottom', 'bottom'] : ['right', 'right'];
    case 2:
      return sideBySide ? ['top', 'top'] : ['left', 'left'];
  }
  if (sideBySide) return dx > 0 ? ['right', 'left'] : ['left', 'right'];
  return dy > 0 ? ['bottom', 'top'] : ['top', 'bottom'];
}
