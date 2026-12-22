// The shape of a design, see schema/design.schema.json, and every change the editor can make to it.
// All functions return a new design and share the unchanged parts with the old one.

export const ELEMENT_KINDS = ['actor', 'ui', 'service', 'datastore', 'external', 'module', 'entity'] as const;
export type ElementKind = (typeof ELEMENT_KINDS)[number];

export const RELATION_KINDS = ['uses', 'calls', 'reads', 'writes', 'references'] as const;
export type RelationKind = (typeof RELATION_KINDS)[number];

export const CARDINALITIES = ['1:1', '1:n', 'n:1', 'n:m'] as const;
export type Cardinality = (typeof CARDINALITIES)[number];

/** Stands for the whole software, for example where a relation does not name a part of it yet. */
export const SYSTEM = 'SYSTEM';

/** One value that goes into or comes out of an operation. */
export interface Param {
  name: string;
  /** The field this value belongs to. Type and rule are then only kept there. */
  field?: string;
  type?: string;
  rule?: string;
  optional?: boolean;
}

export interface Operation {
  id: string;
  name: string;
  input?: string;
  inputs?: Param[];
  output: string;
  outputs?: Param[];
  errors?: string[];
}

export interface Field {
  id: string;
  name: string;
  type: string;
  rule?: string;
}

export interface Element {
  id: string;
  kind: ElementKind;
  name: string;
  /** The element this one lies in, see `canContain`. The levels of the diagram follow from it. */
  parent?: string;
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
  /** How the finished software is checked and started, for example "Alles prüfen": "npm run check". */
  commands?: { name: string; command: string }[];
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
  /** Set when the view only keeps the arrangement of a level or an opened element. */
  scope?: string;
  nodes: (Position & { element: string })[];
}

/** A Markdown file with the user's own rules, for example for the visual design or the code style. */
export interface Rule {
  id: string;
  /** Unique within the design, ignoring case. See lib/rules.ts. */
  file: string;
  content: string;
}

export interface Design {
  schemaVersion: 2;
  counters: Record<string, number>;
  project: Project;
  requirements: Requirement[];
  elements: Element[];
  relations: Relation[];
  decisions: Decision[];
  questions: Question[];
  tasks: Task[];
  views: View[];
  rules?: Rule[];
}

export const KIND_NAMES: Record<ElementKind, string> = {
  actor: 'Akteur',
  ui: 'Oberfläche',
  service: 'Dienst',
  datastore: 'Datenspeicher',
  external: 'Fremdsystem',
  module: 'Modul',
  entity: 'Datenobjekt',
};

export const RELATION_NAMES: Record<RelationKind, string> = {
  uses: 'benutzt',
  calls: 'ruft auf',
  reads: 'liest',
  writes: 'schreibt',
  references: 'verweist auf',
};

export function emptyDesign(name: string): Design {
  return {
    schemaVersion: 2,
    counters: {},
    project: { name, goal: '', audience: '', nonGoals: [], stack: [], language: 'de' },
    requirements: [],
    elements: [],
    relations: [],
    decisions: [],
    questions: [],
    tasks: [],
    views: [],
  };
}

/** Hands out the next ID. Counting instead of searching keeps deleted IDs from coming back. */
export function nextId(design: Design, prefix: string): [string, Record<string, number>] {
  const number = (design.counters[prefix] ?? 0) + 1;
  const separator = prefix.includes('-') ? '.' : '-';
  return [`${prefix}${separator}${number}`, { ...design.counters, [prefix]: number }];
}

function replace<T extends { id: string }>(items: T[], id: string, change: (item: T) => T): T[] {
  return items.map((item) => (item.id === id ? change(item) : item));
}

export const hasOperations = (kind: ElementKind) =>
  kind === 'service' || kind === 'external' || kind === 'module';
export const hasFields = (kind: ElementKind) => kind === 'entity';

export const canContain = (parent: ElementKind, child: ElementKind) =>
  child === 'module' ? parent === 'service' || parent === 'ui' : child === 'entity' && parent === 'datastore';

interface Index {
  elements: Map<string, Element>;
  operations: Map<string, { operation: Operation; owner: Element }>;
  fields: Map<string, { field: Field; owner: Element }>;
}

const indexes = new WeakMap<Element[], Index>();

/** Finds elements, operations and fields by ID. Built once per state of the elements. */
export function indexOf({ elements }: Design): Index {
  let index = indexes.get(elements);
  if (!index) {
    index = { elements: new Map(), operations: new Map(), fields: new Map() };
    for (const owner of elements) {
      index.elements.set(owner.id, owner);
      for (const operation of owner.operations ?? []) index.operations.set(operation.id, { operation, owner });
      for (const field of owner.fields ?? []) index.fields.set(field.id, { field, owner });
    }
    indexes.set(elements, index);
  }
  return index;
}

export function addElement(design: Design, kind: ElementKind, parent?: string): [Design, string] {
  const [id, counters] = nextId(design, 'EL');
  const container = parent && indexOf(design).elements.get(parent);
  const element: Element = {
    id,
    kind,
    name: KIND_NAMES[kind],
    ...(container && canContain(container.kind, kind) && { parent }),
    description: '',
    satisfies: [],
  };
  return [{ ...design, counters, elements: [...design.elements, element] }, id];
}

export function updateElement(design: Design, id: string, patch: Partial<Omit<Element, 'id'>>): Design {
  const old = indexOf(design).elements.get(id);
  if (!old) return design;
  const kind = patch.kind ?? old.kind;
  if (kind !== old.kind) {
    design = removeItems(design, [
      ...(hasOperations(kind) ? [] : (old.operations ?? [])).map((operation) => operation.id),
      ...(hasFields(kind) ? [] : (old.fields ?? [])).map((field) => field.id),
    ]);
  }
  const changed = { ...design, elements: replace(design.elements, id, (item) => ({ ...item, ...patch })) };
  if (!('kind' in patch || 'parent' in patch)) return changed;
  // A changed kind can make a place invalid, both for the element and for what lies in it.
  const { elements } = indexOf(changed);
  return {
    ...changed,
    elements: changed.elements.map((element) => {
      if (!('parent' in element)) return element;
      const { parent, ...rest } = element;
      const container = parent && elements.get(parent);
      return container && canContain(container.kind, element.kind) ? element : rest;
    }),
  };
}

function updateOwner(design: Design, ownerId: string, change: (owner: Element) => Element): Design {
  return { ...design, elements: replace(design.elements, ownerId, change) };
}

export function addOperation(design: Design, ownerId: string): [Design, string] {
  const [id, counters] = nextId(design, `OP-${ownerId.slice(3)}`);
  const added = updateOwner(design, ownerId, (owner) => ({
    ...owner,
    operations: [...(owner.operations ?? []), { id, name: '', output: '' }],
  }));
  return [{ ...added, counters }, id];
}

export function updateOperation(design: Design, id: string, patch: Partial<Omit<Operation, 'id'>>): Design {
  const found = indexOf(design).operations.get(id);
  if (!found) return design;
  return updateOwner(design, found.owner.id, (owner) => ({
    ...owner,
    operations: replace(owner.operations!, id, (operation) => ({ ...operation, ...patch })),
  }));
}

/** Moves an operation between a service and its modules. It keeps its ID, so nothing loses track of it. */
export function moveOperation(design: Design, id: string, ownerId: string): Design {
  const found = indexOf(design).operations.get(id);
  if (!found || found.owner.id === ownerId) return design;
  const removed = updateOwner(design, found.owner.id, (owner) => ({
    ...owner,
    operations: owner.operations!.filter((operation) => operation.id !== id),
  }));
  return updateOwner(removed, ownerId, (owner) => ({
    ...owner,
    operations: [...(owner.operations ?? []), found.operation],
  }));
}

export function addField(design: Design, ownerId: string): [Design, string] {
  const [id, counters] = nextId(design, `F-${ownerId.slice(3)}`);
  const added = updateOwner(design, ownerId, (owner) => ({
    ...owner,
    fields: [...(owner.fields ?? []), { id, name: '', type: '' }],
  }));
  return [{ ...added, counters }, id];
}

export function updateField(design: Design, id: string, patch: Partial<Omit<Field, 'id'>>): Design {
  const found = indexOf(design).fields.get(id);
  if (!found) return design;
  return updateOwner(design, found.owner.id, (owner) => ({
    ...owner,
    fields: replace(owner.fields!, id, (field) => ({ ...field, ...patch })),
  }));
}

/** The operations that take or return each field. */
export function fieldUses(design: Design): Map<string, Operation[]> {
  const uses = new Map<string, Operation[]>();
  for (const { operation } of indexOf(design).operations.values()) {
    const fields = [...(operation.inputs ?? []), ...(operation.outputs ?? [])].map(({ field }) => field);
    for (const field of new Set(fields)) {
      if (field) uses.set(field, [...(uses.get(field) ?? []), operation]);
    }
  }
  return uses;
}

/**
 * Deletes items of any kind together with everything that points to them. Modules go with the
 * element they are part of. Data objects stay, because they describe the data and not the place
 * where it is stored.
 */
export function removeItems(design: Design, ids: Iterable<string>): Design {
  const gone = new Set(ids);
  if (gone.size === 0) return design;
  for (const element of design.elements) {
    if (element.kind === 'module' && element.parent && gone.has(element.parent)) gone.add(element.id);
  }
  for (const element of design.elements) {
    if (!gone.has(element.id)) continue;
    for (const { id } of [...(element.operations ?? []), ...(element.fields ?? [])]) gone.add(id);
  }
  for (const { id, criteria } of design.requirements) {
    if (gone.has(id)) for (const criterion of criteria) gone.add(criterion.id);
  }
  const kept = (id: string) => !gone.has(id);
  const { fields } = indexOf(design);
  // A value whose field disappears keeps the type and rule it had.
  const release = (params: Param[]) =>
    params.map((param) => {
      if (!param.field || kept(param.field)) return param;
      const { field: id, ...rest } = param;
      const field = fields.get(id)?.field;
      return { ...rest, type: field?.type ?? '', ...(field?.rule && { rule: field.rule }) };
    });
  const pointsToGone = (params?: Param[]) => params?.some(({ field }) => field && !kept(field));

  const trim = (element: Element): Element => {
    const { parent, ...rest } = element;
    const next: Element = parent && !kept(parent) ? rest : element;
    const changed =
      next !== element ||
      !element.satisfies.every(kept) ||
      element.fields?.some(({ id }) => !kept(id)) ||
      element.operations?.some(
        ({ id, inputs, outputs }) => !kept(id) || pointsToGone(inputs) || pointsToGone(outputs),
      );
    if (!changed) return element;
    return {
      ...next,
      satisfies: next.satisfies.filter(kept),
      ...(next.fields && { fields: next.fields.filter(({ id }) => kept(id)) }),
      ...(next.operations && {
        operations: next.operations
          .filter(({ id }) => kept(id))
          .map((operation) => ({
            ...operation,
            ...(operation.inputs && { inputs: release(operation.inputs) }),
            ...(operation.outputs && { outputs: release(operation.outputs) }),
          })),
      }),
    };
  };

  return {
    ...design,
    elements: design.elements.filter((element) => kept(element.id)).map(trim),
    relations: design.relations.filter(({ id, from, to }) => kept(id) && kept(from) && kept(to)),
    requirements: design.requirements
      .filter(({ id }) => kept(id))
      .map((item) => ({ ...item, criteria: item.criteria.filter(({ id }) => kept(id)) })),
    decisions: design.decisions
      .filter(({ id }) => kept(id))
      .map((item) => ({ ...item, affects: item.affects.filter(kept) })),
    questions: design.questions
      .filter(({ id }) => kept(id))
      .map((item) => (item.resultsIn ? { ...item, resultsIn: item.resultsIn.filter(kept) } : item)),
    tasks: design.tasks
      .filter(({ id }) => kept(id))
      .map((task) => ({
        ...task,
        dependsOn: task.dependsOn.filter(kept),
        builds: task.builds.filter(kept),
        criteria: task.criteria.filter(kept),
        // The text of a constraint still holds when its source is gone.
        constraints: task.constraints.map((item) => (kept(item.source) ? item : { ...item, source: '' })),
      })),
    views: design.views
      .filter((view) => !view.scope || kept(view.scope))
      .map((view) => ({ ...view, nodes: view.nodes.filter((node) => kept(node.element)) })),
  };
}

function defaultRelationKind(from: ElementKind, to: ElementKind): RelationKind {
  if (from === 'entity' && to === 'entity') return 'references';
  if (from === 'actor') return 'uses';
  if (to === 'entity') return 'reads';
  if (to === 'datastore') return 'writes';
  return 'calls';
}

export function addRelation(design: Design, from: string, to: string): [Design, string] | undefined {
  // The whole software behaves like a service.
  const kindOf = (id: string) => (id === SYSTEM ? 'service' : indexOf(design).elements.get(id)?.kind);
  const source = kindOf(from);
  const target = kindOf(to);
  if (!source || !target || from === to) return undefined;
  const [id, counters] = nextId(design, 'REL');
  const relation: Relation = { id, from, to, kind: defaultRelationKind(source, target) };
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

export function addRequirement(design: Design, title = ''): [Design, string] {
  const [id, counters] = nextId(design, 'REQ');
  return [{ ...design, counters, requirements: [...design.requirements, { id, title, criteria: [] }] }, id];
}

export function updateRequirement(design: Design, id: string, patch: Partial<Omit<Requirement, 'id'>>): Design {
  return { ...design, requirements: replace(design.requirements, id, (item) => ({ ...item, ...patch })) };
}

export function addCriterion(design: Design, requirementId: string, text = ''): [Design, string] {
  const [id, counters] = nextId(design, `AC-${requirementId.slice(4)}`);
  const requirements = replace(design.requirements, requirementId, (item) => ({
    ...item,
    criteria: [...item.criteria, { id, text }],
  }));
  return [{ ...design, counters, requirements }, id];
}

export function updateCriterion(design: Design, id: string, text: string): Design {
  return {
    ...design,
    requirements: design.requirements.map((item) =>
      item.criteria.some((criterion) => criterion.id === id)
        ? { ...item, criteria: replace(item.criteria, id, (criterion) => ({ ...criterion, text })) }
        : item,
    ),
  };
}

export function addDecision(design: Design): [Design, string] {
  const [id, counters] = nextId(design, 'DEC');
  const decision: Decision = { id, title: '', reason: '', alternatives: [], affects: [] };
  return [{ ...design, counters, decisions: [...design.decisions, decision] }, id];
}

export function updateDecision(design: Design, id: string, patch: Partial<Omit<Decision, 'id'>>): Design {
  return { ...design, decisions: replace(design.decisions, id, (item) => ({ ...item, ...patch })) };
}

export function addQuestion(design: Design, question = '', blocking = false): [Design, string] {
  const [id, counters] = nextId(design, 'Q');
  return [{ ...design, counters, questions: [...design.questions, { id, question, blocking }] }, id];
}

export function updateQuestion(design: Design, id: string, patch: Partial<Omit<Question, 'id'>>): Design {
  return {
    ...design,
    questions: replace(design.questions, id, (old) => {
      const { answer, ...rest } = { ...old, ...patch };
      return { ...rest, ...(answer && { answer }) };
    }),
  };
}

export function addTask(design: Design): [Design, string] {
  const [id, counters] = nextId(design, 'TASK');
  const task: Task = {
    id,
    title: '',
    goal: '',
    dependsOn: [],
    builds: [],
    criteria: [],
    constraints: [],
    outOfScope: '',
    verify: '',
  };
  return [{ ...design, counters, tasks: [...design.tasks, task] }, id];
}

export function updateTask(design: Design, id: string, patch: Partial<Omit<Task, 'id'>>): Design {
  return { ...design, tasks: replace(design.tasks, id, (item) => ({ ...item, ...patch })) };
}

const rounded = (positions: Map<string, Position>) =>
  [...positions].map(([element, { x, y }]) => ({ element, x: Math.round(x), y: Math.round(y) }));

/** Moves elements within a free view and adds those that it does not show yet. */
export function placeInView(design: Design, viewId: string, positions: Map<string, Position>): Design {
  return {
    ...design,
    views: replace(design.views, viewId, (view) => {
      const placed = new Map(rounded(positions).map((node) => [node.element, node]));
      const nodes = view.nodes.map((node) => placed.get(node.element) ?? node);
      const known = new Set(view.nodes.map((node) => node.element));
      return { ...view, nodes: [...nodes, ...[...placed.values()].filter((node) => !known.has(node.element))] };
    }),
  };
}

/** Keeps the arrangement of a level or an opened element. */
export function arrangeScope(design: Design, scope: string, positions: Map<string, Position>): Design {
  const nodes = rounded(positions);
  const view = design.views.find((candidate) => candidate.scope === scope);
  if (view) return { ...design, views: replace(design.views, view.id, (old) => ({ ...old, nodes })) };
  const [id, counters] = nextId(design, 'VIEW');
  return { ...design, counters, views: [...design.views, { id, name: '', scope, nodes }] };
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
