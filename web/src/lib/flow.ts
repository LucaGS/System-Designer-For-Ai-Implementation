import { MarkerType, type Edge, type Node } from '@xyflow/svelte';
import { chain, type Placed, type Rect, type Scene } from './levels';
import { RELATION_NAMES, type Design, type Position, type Relation } from './model';

export type CardNode = Node<{ card: Placed; faded: boolean }, 'card'>;
export type FrameNode = Node<{ name: string }, 'frame'>;
export type DiagramNode = CardNode | FrameNode;
/** More than one relation when lines from deeper levels are summed up in one. */
export type RelationEdge = Edge<{ relations: Relation[] }>;

/**
 * Builds the nodes of a scene. Unchanged ones stay the same object, so only changes are rendered.
 * With `locked`, they can only be looked at. It must not change between calls for the same diagram.
 */
export function toNodes(
  { inside, around, frame }: Scene,
  previous: DiagramNode[],
  locked = false,
): DiagramNode[] {
  const old = new Map(previous.map((node) => [node.id, node]));
  const toCard = (card: Placed, faded: boolean): CardNode => {
    const node = old.get(card.id);
    const { id, x, y } = card;
    if (node?.type === 'card') {
      const { data, position } = node;
      if (data.faded === faded && position.x === x && position.y === y && sameCard(data.card, card)) return node;
    }
    return {
      ...(node?.type === 'card' && node),
      id,
      type: 'card',
      position: { x, y },
      data: { card, faded },
      draggable: !locked && !faded,
      deletable: !locked && !faded && card.item.type !== 'system',
      connectable: !locked && card.item.type !== 'operation',
    };
  };
  return [
    ...(frame ? [toFrame(frame)] : []),
    ...inside.map((card) => toCard(card, false)),
    ...around.map((card) => toCard(card, true)),
  ];
}

function toFrame({ id, name, x, y, width, height }: NonNullable<Scene['frame']>): FrameNode {
  return {
    id,
    type: 'frame',
    position: { x, y },
    width,
    height,
    data: { name },
    zIndex: -1,
    draggable: false,
    selectable: false,
    deletable: false,
    connectable: false,
    focusable: false,
  };
}

function sameCard(a: Placed, b: Placed): boolean {
  const source = ({ item }: Placed) =>
    item.type === 'element' ? item.element : item.type === 'operation' ? item.operation : item.project;
  return source(a) === source(b) && a.contents === b.contents && a.openable === b.openable;
}

/**
 * Builds the lines of a scene. A relation whose ends lie deeper than the scene shows is drawn between
 * what contains them. Such relations between the same two cards share one line.
 */
export function toEdges(design: Design, scene: Scene, previous: RelationEdge[]): RelationEdge[] {
  const { inside, around, frame } = scene;
  const rects = new Map<string, Rect>([...inside, ...around, ...(frame ? [frame] : [])].map((card) => [card.id, card]));
  const outside = new Set(around.map((card) => card.id));
  const visible = (id: string) => (rects.has(id) ? id : chain(design, id).find((part) => rects.has(part)));

  interface Line {
    id: string;
    from: string;
    to: string;
    relations: Relation[];
    derived: boolean;
  }
  const lines: Line[] = [];
  const derived: (Relation & { source: string; target: string })[] = [];
  const direct = new Set<string>();
  for (const relation of design.relations) {
    const source = visible(relation.from);
    const target = visible(relation.to);
    // Relations between neighbours belong to a higher level.
    if (!source || !target || source === target || (outside.has(source) && outside.has(target))) continue;
    if (source === relation.from && target === relation.to) {
      direct.add(`${source} ${target} ${relation.kind}`);
      lines.push({ id: relation.id, from: source, to: target, relations: [relation], derived: false });
    } else derived.push({ ...relation, source, target });
  }
  const sums = new Map<string, Line>();
  for (const { source, target, ...relation } of derived) {
    // The upper level already says the same.
    if (direct.has(`${source} ${target} ${relation.kind}`)) continue;
    const id = `${source}>${target}`;
    const line = sums.get(id);
    if (line) line.relations.push(relation);
    else sums.set(id, { id, from: source, to: target, relations: [relation], derived: true });
  }
  lines.push(...sums.values());

  const old = new Map(previous.map((edge) => [edge.id, edge]));
  const drawnBetween = new Map<string, number>();
  return lines.map(({ id, from, to, relations, derived }) => {
    const pair = [from, to].sort().join(' ');
    const index = drawnBetween.get(pair) ?? 0;
    drawnBetween.set(pair, index + 1);
    const touchesFrame = from === frame?.id || to === frame?.id;
    const [sourceHandle, targetHandle] = lineSides(centre(rects.get(from)!), centre(rects.get(to)!), index, touchesFrame);
    const label = relations.length === 1 ? relationLabel(relations[0]!) : `${relations.length} Beziehungen`;
    const edge = old.get(id);
    if (
      edge?.data?.relations.length === relations.length &&
      edge.data.relations.every((relation, i) => relation.id === relations[i]!.id) &&
      edge.label === label &&
      edge.source === from &&
      edge.target === to &&
      edge.sourceHandle === sourceHandle &&
      edge.targetHandle === targetHandle
    ) {
      return edge;
    }
    return {
      ...edge,
      id,
      source: from,
      target: to,
      sourceHandle,
      targetHandle,
      label,
      class: derived ? 'derived' : undefined,
      deletable: !derived,
      markerEnd: { type: MarkerType.ArrowClosed, width: 18, height: 18, color: 'var(--ink-soft)' },
      data: { relations },
    };
  });
}

const centre = ({ x, y, width, height }: Rect): Position => ({ x: x + width / 2, y: y + height / 2 });

export function relationLabel({ kind, label, cardinality }: Relation): string {
  const text = label || RELATION_NAMES[kind];
  return cardinality ? `${text} (${cardinality})` : text;
}

/**
 * Picks where a line starts and ends. The first line between two elements connects the sides that
 * face each other. Further ones take an arc around, because they would otherwise cover the first.
 */
export function lineSides(from: Position, to: Position, index: number, sideways = false): [string, string] {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  // Elements are wider than high, so side by side starts at a larger distance than one above the other.
  const sideBySide = sideways || Math.abs(dx) > Math.abs(dy) * 1.5;
  switch (index % 3) {
    case 1:
      return sideBySide ? ['bottom', 'bottom'] : ['right', 'right'];
    case 2:
      return sideBySide ? ['top', 'top'] : ['left', 'left'];
  }
  if (sideBySide) return dx > 0 ? ['right', 'left'] : ['left', 'right'];
  return dy > 0 ? ['bottom', 'top'] : ['top', 'bottom'];
}
