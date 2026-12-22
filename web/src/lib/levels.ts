// What the diagram shows at which place, and where. A place is the ID of what is open:
// CONTEXT and SYSTEM for the two upper levels, an element, an operation or a free view.
import {
  SYSTEM,
  canContain,
  hasOperations,
  indexOf,
  type Design,
  type Element,
  type ElementKind,
  type Operation,
  type Position,
  type Project,
} from './model';

export const CONTEXT = 'CONTEXT';

export const LEVELS = [
  { name: 'Kontext', question: 'Wer nutzt die Software, und womit spricht sie?' },
  { name: 'Bausteine', question: 'Welche Teile laufen, und wie hängen sie zusammen?' },
  { name: 'Innenleben', question: 'Was steckt in diesem Baustein?' },
  { name: 'Datenfelder', question: 'Welche Werte, welcher Typ, welche Regel?' },
] as const;

const isOutside = (kind: ElementKind) => kind === 'actor' || kind === 'external';

/** The ID itself and everything it lies in, from the inside out. */
export function chain(design: Design, id: string): string[] {
  const { elements, operations } = indexOf(design);
  const result: string[] = [];
  const operation = operations.get(id);
  if (operation) result.push(id);
  let element = operation?.owner ?? elements.get(id);
  while (element && !result.includes(element.id)) {
    result.push(element.id);
    if (!element.parent) {
      if (isOutside(element.kind)) return result;
      break;
    }
    element = elements.get(element.parent);
  }
  if (result.length > 0 || id === SYSTEM) result.push(SYSTEM);
  return result;
}

export function placeExists(design: Design, place: string): boolean {
  if (place.startsWith('VIEW-')) return design.views.some((view) => view.id === place && !view.scope);
  return place === CONTEXT || canOpen(design, place);
}

/** The way from the top level down to a place. A free view lies outside of the levels. */
export function pathTo(design: Design, place: string): string[] {
  if (place === CONTEXT || place.startsWith('VIEW-')) return [CONTEXT];
  const inner = chain(design, place).filter((id) => id !== SYSTEM);
  return [CONTEXT, SYSTEM, ...inner.reverse()];
}

/** Shows single fields in a table instead of a diagram. */
export function isDetail(design: Design, place: string): boolean {
  const { elements, operations } = indexOf(design);
  return operations.has(place) || elements.get(place)?.kind === 'entity';
}

/** From 1, the most abstract, to 4. A free view has no level. */
export function levelOf(design: Design, place: string): 1 | 2 | 3 | 4 | undefined {
  if (place.startsWith('VIEW-')) return undefined;
  if (place === CONTEXT) return 1;
  if (place === SYSTEM) return 2;
  return isDetail(design, place) ? 4 : 3;
}

export function canOpen(design: Design, id: string): boolean {
  if (id === SYSTEM) return true;
  const { elements, operations } = indexOf(design);
  const element = elements.get(id);
  if (!element) return operations.has(id);
  if (element.kind === 'actor') return false;
  // Modules contain no further modules, and those of a user interface have no operations.
  return element.kind !== 'module' || elements.get(element.parent ?? '')?.kind !== 'ui';
}

/** What can be added at a place. */
export function addableKinds(design: Design, place: string): (ElementKind | 'operation')[] {
  if (place === CONTEXT) return ['actor', 'external'];
  if (place === SYSTEM) return ['ui', 'service', 'datastore', 'actor', 'external'];
  const kind = indexOf(design).elements.get(place)?.kind;
  if (!kind) return ['actor', 'ui', 'service', 'datastore', 'external', 'entity'];
  return [
    ...(['module', 'entity'] as const).filter((child) => canContain(kind, child)),
    ...(hasOperations(kind) ? (['operation'] as const) : []),
  ];
}

export type Item =
  | { type: 'element'; element: Element }
  | { type: 'operation'; operation: Operation }
  | { type: 'system'; project: Project };

export interface Rect extends Position {
  width: number;
  height: number;
}

export interface Placed extends Rect {
  id: string;
  item: Item;
  /** What lies inside, for example "2 Module, 5 Operationen". */
  contents: string;
  /** Lines below the name: fields of a data object, operations of a module. */
  rows: { name: string; type: string }[];
  openable: boolean;
}

export interface Scene {
  inside: Placed[];
  /** Neighbours of what is open. They are shown for orientation and are not part of it. */
  around: Placed[];
  /** The border of what is open. */
  frame?: Rect & { id: string; name: string };
}

const COLUMN = 320;
const GAP = 64;
const FRAME_PADDING = 48;
const FRAME_TITLE = 40;
const AROUND_DISTANCE = 160;
export const MAX_ROWS = 8;

const count = (n: number, one: string, many: string) => (n === 0 ? [] : [`${n} ${n === 1 ? one : many}`]);

function describe(design: Design, children: Map<string, Element[]>, id: string): Placed | undefined {
  const { elements, operations } = indexOf(design);
  const at = { id, x: 0, y: 0, openable: canOpen(design, id) };
  if (id === SYSTEM) {
    const parts = design.elements.filter(({ kind }) => ['ui', 'service', 'datastore'].includes(kind));
    const contents = count(parts.length, 'Baustein', 'Bausteine').join('');
    return sized({ ...at, item: { type: 'system', project: design.project }, contents, rows: [] });
  }
  const operation = operations.get(id)?.operation;
  if (operation) return sized({ ...at, item: { type: 'operation', operation }, contents: '', rows: [] });
  const element = elements.get(id);
  if (!element) return undefined;
  const inner = children.get(id) ?? [];
  const own = element.operations ?? [];
  const contents = [
    ...count(inner.filter(({ kind }) => kind === 'module').length, 'Modul', 'Module'),
    ...count(inner.filter(({ kind }) => kind === 'entity').length, 'Datenobjekt', 'Datenobjekte'),
    ...count(own.length, 'Operation', 'Operationen'),
  ].join(', ');
  const rows =
    element.fields?.map(({ name, type }) => ({ name, type })) ??
    (element.kind === 'module' ? own.map(({ name }) => ({ name, type: '' })) : []);
  return sized({ ...at, item: { type: 'element', element }, contents, rows });
}

export function nameOf(item: Item): string {
  if (item.type === 'system') return item.project.name;
  return item.type === 'operation' ? item.operation.name : item.element.name;
}

/** Estimates the size of a card, see Card.svelte. Good enough to keep cards from covering each other. */
function sized(card: Omit<Placed, 'width' | 'height'>): Placed {
  const lines = (text: string, perLine: number) => Math.max(1, Math.ceil(text.length / perLine));
  const name = nameOf(card.item);
  const shown = card.rows.slice(0, MAX_ROWS);
  const longest = Math.max(name.length + 4, card.contents.length, ...shown.map((row) => row.name.length + row.type.length + 4));
  const rowHeight = (row: Placed['rows'][number]) =>
    8 + 18 * (row.type ? Math.max(lines(row.name, 14), lines(row.type, 14)) : lines(row.name, 28));
  return {
    ...card,
    width: Math.min(256, Math.max(168, longest * 8 + 32)),
    height:
      44 +
      20 * lines(name, 24) +
      (card.contents ? 18 : 0) +
      (card.item.type === 'element' && card.item.element.kind === 'datastore' ? 20 : 8) +
      shown.reduce((sum, row) => sum + rowHeight(row), 0) +
      (card.rows.length > MAX_ROWS ? 26 : 0),
  };
}

/** Everything the diagram shows at a place. `pulled` are neighbours that are not connected yet. */
export function sceneAt(design: Design, place: string, pulled: string[] = []): Scene {
  const children = new Map<string, Element[]>();
  for (const element of design.elements) {
    if (!element.parent) continue;
    const siblings = children.get(element.parent);
    if (siblings) siblings.push(element);
    else children.set(element.parent, [element]);
  }
  const cards = (ids: Iterable<string>) => [...ids].flatMap((id) => describe(design, children, id) ?? []);

  if (place.startsWith('VIEW-')) {
    const nodes = design.views.find((view) => view.id === place)?.nodes ?? [];
    const positions = new Map(nodes.map((node) => [node.element, node]));
    return {
      inside: cards(positions.keys()).map((card) => ({ ...card, ...at(positions.get(card.id)!) })),
      around: [],
    };
  }

  const ofKind = (...kinds: ElementKind[]) =>
    design.elements.filter(({ kind }) => kinds.includes(kind)).map(({ id }) => id);
  const stored = design.views.find((view) => view.scope === place)?.nodes ?? [];

  if (place === CONTEXT) {
    const columns = [ofKind('actor'), [SYSTEM], ofKind('external')].map(cards);
    return { inside: arrange(columns, stored), around: [] };
  }

  const opened = indexOf(design).elements.get(place);
  const inside =
    place === SYSTEM
      ? arrange([ofKind('ui'), ofKind('service'), ofKind('datastore')].map(cards), stored)
      : arrange(
          pack([
            ...cards((children.get(place) ?? []).map(({ id }) => id)),
            ...cards((opened?.operations ?? []).map(({ id }) => id)),
          ]),
          stored,
        );
  const name = place === SYSTEM ? design.project.name : (opened?.name ?? '');
  const frame = { ...frameAround(inside), id: place, name };

  const { left, right } = neighbours(design, place, pulled);
  if (place === SYSTEM) {
    for (const id of ofKind('actor')) left.add(id);
    for (const id of ofKind('external')) right.add(id);
  }
  return {
    inside,
    around: [...beside(frame, cards(left), -1), ...beside(frame, cards(right), 1)],
    frame,
  };
}

const at = ({ x, y }: Position): Position => ({ x, y });

/** Who is connected with the inside of a place: callers on the left, what it needs on the right. */
function neighbours(design: Design, place: string, pulled: string[]) {
  const opened = new Set(chain(design, place));
  const left = new Set<string>();
  const right = new Set<string>(pulled);
  /** The largest thing around `id` that does not contain the place as well. */
  const outermost = (path: string[]) => path.filter((id) => !opened.has(id)).at(-1);
  for (const { from, to } of design.relations) {
    const source = chain(design, from);
    const target = chain(design, to);
    const leaves = source.includes(place);
    if (leaves === target.includes(place)) continue;
    const other = outermost(leaves ? target : source);
    if (other) (leaves ? right : left).add(other);
  }
  for (const id of right) left.delete(id);
  return { left, right };
}

/** Sorts cards into columns of similar height. */
function pack(cards: Placed[]): Placed[][] {
  const columns = Array.from({ length: Math.ceil(Math.sqrt(cards.length)) }, () => ({
    cards: [] as Placed[],
    height: 0,
  }));
  for (const card of cards) {
    const shortest = columns.reduce((best, column) => (column.height < best.height ? column : best));
    shortest.cards.push(card);
    shortest.height += card.height + GAP;
  }
  return columns.map((column) => column.cards);
}

/** Uses the stored positions. Cards without one go below, or into columns if nothing is stored. */
function arrange(columns: Placed[][], stored: (Position & { element: string })[]): Placed[] {
  const positions = new Map(stored.map((node) => [node.element, node]));
  const cards = columns.flat();
  const known = cards.filter((card) => positions.has(card.id)).map((card) => ({ ...card, ...at(positions.get(card.id)!) }));
  if (known.length === 0) {
    const heights = columns.map((column) => column.reduce((sum, card) => sum + card.height + GAP, -GAP));
    const tallest = Math.max(0, ...heights);
    // Short columns are centred next to the tallest one, so that lines stay short.
    return columns
      .map((column, index) => ({ column, height: heights[index]! }))
      .filter(({ column }) => column.length > 0)
      .flatMap(({ column, height }, index) => {
        let y = (tallest - height) / 2;
        return column.map((card) => {
          const placed = { ...card, x: index * COLUMN, y };
          y += card.height + GAP;
          return placed;
        });
      });
  }
  const left = Math.min(...known.map((card) => card.x));
  const bottom = Math.max(...known.map((card) => card.y + card.height)) + GAP;
  const added = cards
    .filter((card) => !positions.has(card.id))
    .map((card, index) => ({ ...card, x: left + (index % 4) * COLUMN, y: bottom + Math.floor(index / 4) * 160 }));
  return [...known, ...added];
}

function frameAround(cards: Placed[]): Rect {
  if (cards.length === 0) return { x: 0, y: 0, width: 480, height: 280 };
  const x = Math.min(...cards.map((card) => card.x)) - FRAME_PADDING;
  const y = Math.min(...cards.map((card) => card.y)) - FRAME_PADDING - FRAME_TITLE;
  return {
    x,
    y,
    width: Math.max(...cards.map((card) => card.x + card.width)) + FRAME_PADDING - x,
    height: Math.max(...cards.map((card) => card.y + card.height)) + FRAME_PADDING - y,
  };
}

/** Stacks cards left (-1) or right (1) of the frame, in several columns if there are many. */
function beside(frame: Rect, cards: Placed[], side: -1 | 1): Placed[] {
  const rows = Math.max(5, Math.floor(frame.height / 140));
  const result: Placed[] = [];
  for (let start = 0; start < cards.length; start += rows) {
    const column = cards.slice(start, start + rows);
    const height = column.reduce((sum, card) => sum + card.height + GAP, -GAP);
    const distance = AROUND_DISTANCE + (start / rows) * COLUMN;
    let y = frame.y + (frame.height - height) / 2;
    for (const card of column) {
      const x = side === 1 ? frame.x + frame.width + distance : frame.x - distance - card.width;
      result.push({ ...card, x, y });
      y += card.height + GAP;
    }
  }
  return result;
}
