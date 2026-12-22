// The shape of a design, see schema/design.schema.json, and every change the editor can make to it.
// All functions return a new design and share the unchanged parts with the old one.

export const ELEMENT_KINDS = ['actor', 'ui', 'service', 'datastore', 'external', 'entity'] as const;
export type ElementKind = (typeof ELEMENT_KINDS)[number];

export const RELATION_KINDS = ['uses', 'calls', 'reads', 'writes', 'stores', 'references'] as const;
export type RelationKind = (typeof RELATION_KINDS)[number];

export const CARDINALITIES = ['1:1', '1:n', 'n:1', 'n:m'] as const;
export type Cardinality = (typeof CARDINALITIES)[number];

export interface Operation {
  name: string;
  input?: string;
  output: string;
  errors?: string[];
}

export interface Field {
  name: string;
  type: string;
  rule?: string;
}

export interface Element {
  id: string;
  kind: ElementKind;
  name: string;
  description: string;
  satisfies: string[];
  operations?: Operation[];
  fields?: Field[];
  /** Set when the element already exists in the code: the files it was imported from. */
  origin?: { files: string[] };
}

export interface Relation {
  id: string;
  from: string;
  to: string;
  kind: RelationKind;
  label?: string;
  cardinality?: Cardinality;
}

export interface Project {
  name: string;
  goal: string;
  audience: string;
  nonGoals: string[];
  stack: string[];
  language: string;
  /** The repository and state the design was imported from. */
  repository?: { url: string; commit: string };
}

export interface Requirement {
  id: string;
  title: string;
  criteria: { id: string; text: string }[];
}

export interface Decision {
  id: string;
  title: string;
  reason: string;
  alternatives: { option: string; rejectedBecause: string }[];
  affects: string[];
}

export interface Question {
  id: string;
  question: string;
  blocking: boolean;
  answer?: string;
  resultsIn?: string[];
}

export interface Task {
  id: string;
  title: string;
  goal: string;
  dependsOn: string[];
  builds: string[];
  criteria: string[];
  constraints: { text: string; source: string }[];
  outOfScope: string;
  verify: string;
}

export interface Position {
  x: number;
  y: number;
}

export interface View {
  id: string;
  name: string;
  nodes: (Position & { element: string })[];
}

export interface Design {
  schemaVersion: 1;
  counters: Record<string, number>;
  project: Project;
  requirements: Requirement[];
  elements: Element[];
  relations: Relation[];
  decisions: Decision[];
  questions: Question[];
  tasks: Task[];
  views: View[];
}

export const KIND_NAMES: Record<ElementKind, string> = {
  actor: 'Akteur',
  ui: 'Oberfläche',
  service: 'Dienst',
  datastore: 'Datenspeicher',
  external: 'Fremdsystem',
  entity: 'Datenobjekt',
};

export const RELATION_NAMES: Record<RelationKind, string> = {
  uses: 'benutzt',
  calls: 'ruft auf',
  reads: 'liest',
  writes: 'schreibt',
  stores: 'speichert',
  references: 'verweist auf',
};

export function emptyDesign(name: string): Design {
  return {
    schemaVersion: 1,
    counters: { VIEW: 1 },
    project: { name, goal: '', audience: '', nonGoals: [], stack: [], language: 'de' },
    requirements: [],
    elements: [],
    relations: [],
    decisions: [],
    questions: [],
    tasks: [],
    views: [{ id: 'VIEW-1', name: 'Überblick', nodes: [] }],
  };
}

/** Hands out the next ID. Counting instead of searching keeps deleted IDs from coming back. */
function nextId(design: Design, prefix: string): [string, Record<string, number>] {
  const number = (design.counters[prefix] ?? 0) + 1;
  return [`${prefix}-${number}`, { ...design.counters, [prefix]: number }];
}

function replace<T extends { id: string }>(items: T[], id: string, change: (item: T) => T): T[] {
  return items.map((item) => (item.id === id ? change(item) : item));
}

export const hasOperations = (kind: ElementKind) => kind === 'service' || kind === 'external';
export const hasFields = (kind: ElementKind) => kind === 'entity';

export function addElement(
  design: Design,
  viewId: string,
  kind: ElementKind,
  position: Position,
): [Design, string] {
  const [id, counters] = nextId(design, 'EL');
  const element: Element = { id, kind, name: KIND_NAMES[kind], description: '', satisfies: [] };
  const added = { ...design, counters, elements: [...design.elements, element] };
  return [showInView(added, viewId, id, position), id];
}

export function updateElement(design: Design, id: string, patch: Partial<Omit<Element, 'id'>>): Design {
  return {
    ...design,
    elements: replace(design.elements, id, (old) => {
      const { operations, fields, ...rest } = { ...old, ...patch };
      return {
        ...rest,
        ...(operations && hasOperations(rest.kind) && { operations }),
        ...(fields && hasFields(rest.kind) && { fields }),
      };
    }),
  };
}

/** Deletes elements and relations together with everything that points to them. */
export function removeItems(design: Design, ids: Iterable<string>): Design {
  const gone = new Set(ids);
  const kept = (id: string) => !gone.has(id);
  return {
    ...design,
    elements: design.elements.filter((element) => kept(element.id)),
    relations: design.relations.filter(({ id, from, to }) => kept(id) && kept(from) && kept(to)),
    decisions: design.decisions.map((item) => ({ ...item, affects: item.affects.filter(kept) })),
    tasks: design.tasks.map((task) => ({ ...task, builds: task.builds.filter(kept) })),
    views: design.views.map((view) => ({
      ...view,
      nodes: view.nodes.filter((node) => kept(node.element)),
    })),
  };
}

function defaultRelationKind(from: ElementKind, to: ElementKind): RelationKind {
  if (from === 'entity' && to === 'entity') return 'references';
  if (from === 'actor') return 'uses';
  if (to === 'entity') return from === 'datastore' ? 'stores' : 'reads';
  if (to === 'datastore') return 'writes';
  return 'calls';
}

export function addRelation(design: Design, from: string, to: string): [Design, string] | undefined {
  const source = design.elements.find((element) => element.id === from);
  const target = design.elements.find((element) => element.id === to);
  if (!source || !target || source === target) return undefined;
  const [id, counters] = nextId(design, 'REL');
  const relation: Relation = { id, from, to, kind: defaultRelationKind(source.kind, target.kind) };
  return [{ ...design, counters, relations: [...design.relations, relation] }, id];
}

export function updateRelation(design: Design, id: string, patch: Partial<Omit<Relation, 'id'>>): Design {
  return {
    ...design,
    relations: replace(design.relations, id, (old) => {
      const { cardinality, label, ...rest } = { ...old, ...patch };
      return {
        ...rest,
        ...(label && { label }),
        ...(cardinality && rest.kind === 'references' && { cardinality }),
      };
    }),
  };
}

export function updateProject(design: Design, patch: Partial<Project>): Design {
  return { ...design, project: { ...design.project, ...patch } };
}

export function moveElements(design: Design, viewId: string, positions: Map<string, Position>): Design {
  return {
    ...design,
    views: replace(design.views, viewId, (view) => ({
      ...view,
      nodes: view.nodes.map((node) => {
        const position = positions.get(node.element);
        return position ? { ...node, x: Math.round(position.x), y: Math.round(position.y) } : node;
      }),
    })),
  };
}

export function showInView(design: Design, viewId: string, element: string, { x, y }: Position): Design {
  return {
    ...design,
    views: replace(design.views, viewId, (view) => ({
      ...view,
      nodes: [...view.nodes, { element, x: Math.round(x), y: Math.round(y) }],
    })),
  };
}

export function hideFromView(design: Design, viewId: string, elementIds: string[]): Design {
  return {
    ...design,
    views: replace(design.views, viewId, (view) => ({
      ...view,
      nodes: view.nodes.filter((node) => !elementIds.includes(node.element)),
    })),
  };
}

export function addView(design: Design): [Design, string] {
  const [id, counters] = nextId(design, 'VIEW');
  const view: View = { id, name: `Ansicht ${counters.VIEW}`, nodes: [] };
  return [{ ...design, counters, views: [...design.views, view] }, id];
}

export function renameView(design: Design, id: string, name: string): Design {
  return { ...design, views: replace(design.views, id, (view) => ({ ...view, name })) };
}

export function removeView(design: Design, id: string): Design {
  return { ...design, views: design.views.filter((view) => view.id !== id) };
}
