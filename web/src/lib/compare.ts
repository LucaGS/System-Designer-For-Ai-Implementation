// Finds where the code and the design no longer agree. See docs/github-import.md.
import type { BuildTask } from './api';
import {
  KIND_NAMES,
  RELATION_NAMES,
  addField,
  addOperation,
  addTask,
  indexOf,
  nextId,
  removeItems,
  updateElement,
  updateField,
  updateOperation,
  updateProject,
  updateTask,
  type Design,
  type Element,
  type Field,
  type Operation,
  type Relation,
} from './model';
import { isDone } from './progress';

export interface Finding {
  key: string;
  type: 'added' | 'missing' | 'changed';
  title: string;
  detail?: string;
  /** What Claude Code has to do if the design is right. */
  order: string;
  /** The elements of the design it is about. */
  about: string[];
  /** The task that already contains the order. */
  task?: string;
  /** Makes the design say what the code does. */
  accept: (design: Design) => Design;
  /** For a new element: elements of the design that it could be under another name. */
  same?: { options: Element[]; choose: (design: Design, id: string) => Design };
}

export interface Comparison {
  findings: Finding[];
  /** What the comparison could not judge. */
  notes: string[];
}

const ALIGN_TITLE = 'Code an den Entwurf anpassen';

const simple = (name: string) => name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
const singular = (name: string) => simple(name).replace(/s$/, '');

/** `GET /api/links/:id` and `GET /api/links/{linkId}` are the same. */
export function routeOf(name: string): string | undefined {
  const [, method, path] = /\b(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)\s+(\/[^\s?]*)/i.exec(name) ?? [];
  if (!method || !path) return undefined;
  const parts = path.replace(/\/+$/, '').split('/').map((part) => (/^[:{*<$[]/.test(part) ? '*' : part.toLowerCase()));
  return `${method.toUpperCase()} ${parts.join('/') || '/'}`;
}

/** An element together with the modules in it. */
const within = (design: Design, id: string) => design.elements.filter((element) => element.id === id || element.parent === id);
const operationsIn = (design: Design, id: string) =>
  within(design, id).flatMap((owner) => (owner.operations ?? []).map((operation) => ({ owner, operation })));
const routesIn = (design: Design, id: string) =>
  new Set(operationsIn(design, id).flatMap(({ operation }) => routeOf(operation.name) ?? []));

const COMPARED = ['ui', 'service', 'datastore', 'external', 'entity'] as const;

/** Which element of the design each element of the code is. */
function match(design: Design, code: Design): Map<string, string> {
  const matches = new Map<string, string>();
  const taken = new Set<string>();
  for (const kind of COMPARED) {
    const own = design.elements.filter((element) => element.kind === kind);
    const found = code.elements.filter((element) => element.kind === kind);
    const normal = kind === 'entity' ? singular : simple;
    const shared = (a: Iterable<string>, b: Iterable<string>) => {
      const other = new Set(b);
      return [...a].filter((item) => other.has(item)).length;
    };
    const measures: ((a: Element, b: Element) => number)[] = [
      (a, b) => (normal(a.name) === normal(b.name) ? 1 + shared(a.origin?.files ?? [], b.origin?.files ?? []) : 0),
      (a, b) => (kind === 'entity' ? 0 : shared(a.origin?.files ?? [], b.origin?.files ?? [])),
      (a, b) => shared(routesIn(design, a.id), routesIn(code, b.id)),
      (a) => (kind !== 'entity' && kind !== 'external' && !a.origin && own.length === 1 && found.length === 1 ? 1 : 0),
    ];
    for (const measure of measures) {
      const pairs = own
        .flatMap((a) => found.map((b) => ({ a: a.id, b: b.id, score: taken.has(a.id) || matches.has(b.id) ? 0 : measure(a, b) })))
        .filter(({ score }) => score > 0)
        .sort((x, y) => y.score - x.score);
      for (const { a, b } of pairs) {
        if (taken.has(a) || matches.has(b)) continue;
        matches.set(b, a);
        taken.add(a);
      }
    }
  }
  return matches;
}

const copyOperation = (design: Design, owner: string, { id: _, ...operation }: Operation) => {
  const [next, id] = addOperation(design, owner);
  return updateOperation(next, id, operation);
};
const copyField = (design: Design, owner: string, { id: _, ...field }: Field) => {
  const [next, id] = addField(design, owner);
  return updateField(next, id, field);
};

function copyRelation(design: Design, relation: Relation, from: string, to: string): Design {
  const [id, counters] = nextId(design, 'REL');
  return { ...design, counters, relations: [...design.relations, { ...relation, id, from, to }] };
}

/** Takes over an element of the code with all that lies in it, except for data objects. */
function copyElement(design: Design, code: Design, element: Element, parent?: string): [Design, string] {
  const [id, counters] = nextId(design, 'EL');
  const { operations = [], fields = [], parent: _, ...rest } = element;
  let next: Design = { ...design, counters, elements: [...design.elements, { ...rest, id, ...(parent && { parent }) }] };
  for (const operation of operations) next = copyOperation(next, id, operation);
  for (const field of fields) next = copyField(next, id, field);
  for (const part of code.elements) {
    if (part.parent === element.id && part.kind === 'module') [next] = copyElement(next, code, part, id);
  }
  return [next, id];
}

export function compare(design: Design, code: Design, tasks: BuildTask[] = []): Comparison {
  const matches = match(design, code);
  const { elements } = indexOf(design);
  const inCode = indexOf(code).elements;
  const findings: Finding[] = [];
  const notes: string[] = [];
  const finished = new Set(tasks.filter(isDone).map(({ id }) => id));
  const waiting = design.tasks.filter(({ id }) => !finished.has(id));
  let planned = 0;

  const add = (finding: Omit<Finding, 'task'>) => {
    const task = waiting.find(({ constraints }) => constraints.some(({ text }) => text === finding.order));
    const accept = (current: Design) => {
      const next = finding.accept(current);
      return code.project.repository ? updateProject(next, { repository: code.project.repository }) : next;
    };
    findings.push({ ...finding, accept, ...(task && { task: task.id }) });
  };

  /** Whether the code should have what the design says about an element. Counts what is still to come. */
  const expected = (element: Element): boolean => {
    const around = [element.id, element.parent];
    const builders = design.tasks.filter(({ builds }) => builds.some((id) => around.includes(id)));
    if (builders.some(({ id, title }) => !finished.has(id) && title !== ALIGN_TITLE)) {
      planned += 1;
      return false;
    }
    return element.origin !== undefined || builders.length > 0;
  };

  const partnerOf = (id: string): string | undefined => {
    const element = inCode.get(id);
    return element?.kind === 'module' ? matches.get(element.parent ?? '') : matches.get(id);
  };

  // Elements that only the code has.
  for (const element of code.elements) {
    if (matches.has(element.id) || element.kind === 'module') continue;
    const name = `${KIND_NAMES[element.kind]} „${element.name}“`;
    const used = new Set(matches.values());
    const options = design.elements.filter(({ id, kind }) => kind === element.kind && !used.has(id));
    const count = operationsIn(code, element.id).length;
    add({
      key: `added:${element.id}`,
      type: 'added',
      title: name,
      detail: [
        element.origin && `Gefunden in ${element.origin.files.join(', ')}.`,
        count > 0 && `${count} ${count === 1 ? 'Operation' : 'Operationen'}.`,
        element.fields && `Felder: ${element.fields.map((field) => field.name).join(', ')}.`,
      ]
        .filter(Boolean)
        .join(' '),
      order: `Entferne ${name} aus dem Code. Der Entwurf sieht das nicht vor.`,
      about: [],
      accept: (current) => {
        const [next, id] = copyElement(current, code, element, element.parent && matches.get(element.parent));
        const idOf = (end: string) => (end === element.id ? id : partnerOf(end));
        return code.relations.reduce((result, relation) => {
          if (relation.from !== element.id && relation.to !== element.id) return result;
          const [from, to] = [idOf(relation.from), idOf(relation.to)];
          return from && to ? copyRelation(result, relation, from, to) : result;
        }, next);
      },
      ...(options.length > 0 && {
        same: {
          options,
          // The files connect the two from now on, whatever their names.
          choose: (current: Design, id: string) => updateElement(current, id, { origin: element.origin ?? { files: [] } }),
        },
      }),
    });
  }

  for (const [codeId, id] of matches) {
    const element = elements.get(id)!;
    const found = inCode.get(codeId)!;
    const name = element.name || id;

    if (element.kind === 'service' || element.kind === 'external') {
      const theirs = operationsIn(code, codeId);
      const ours = operationsIn(design, id);
      const known = routesIn(design, id);
      const existing = routesIn(code, codeId);
      if (existing.size === 0) {
        if (known.size > 0) notes.push(`Im Code von „${name}“ wurden keine Schnittstellen erkannt.`);
        continue;
      }
      for (const { owner, operation } of theirs) {
        const route = routeOf(operation.name);
        if (!route || known.has(route)) continue;
        known.add(route);
        const module = within(design, id).find((part) => part.kind === 'module' && simple(part.name) === simple(owner.name));
        add({
          key: `added:${id}:${route}`,
          type: 'added',
          title: `Schnittstelle ${operation.name} in „${name}“`,
          order: `Entferne \`${operation.name}\` aus „${name}“. Der Entwurf sieht die Schnittstelle nicht vor.`,
          about: [id],
          accept: (current) => copyOperation(current, module?.id ?? id, operation),
        });
      }
      for (const { owner, operation } of ours) {
        const route = routeOf(operation.name);
        if (!route || existing.has(route) || !expected(owner)) continue;
        add({
          key: `missing:${operation.id}`,
          type: 'missing',
          title: `Schnittstelle ${operation.name} in „${name}“`,
          order: `Ergänze \`${operation.name}\` in „${name}“, wie der Entwurf sie beschreibt. Im Code fehlt sie.`,
          about: [owner.id],
          accept: (current) => removeItems(current, [operation.id]),
        });
      }
    }

    if (element.kind === 'entity' && found.fields?.length) {
      const existing = new Map(found.fields.map((field) => [simple(field.name), field]));
      const known = new Set((element.fields ?? []).map((field) => simple(field.name)));
      for (const field of found.fields) {
        if (known.has(simple(field.name))) continue;
        known.add(simple(field.name));
        add({
          key: `added:${id}:${field.name}`,
          type: 'added',
          title: `Feld ${name}.${field.name}`,
          detail: `Typ ${field.type}`,
          order: `Entferne das Feld \`${field.name}\` aus „${name}“. Der Entwurf sieht es nicht vor.`,
          about: [id],
          accept: (current) => copyField(current, id, field),
        });
      }
      for (const field of element.fields ?? []) {
        const other = existing.get(simple(field.name));
        // Lists of plain values usually have a table of their own.
        if (!other && !field.type.endsWith('[]') && expected(element)) {
          add({
            key: `missing:${field.id}`,
            type: 'missing',
            title: `Feld ${name}.${field.name}`,
            order: `Ergänze das Feld \`${field.name}\` in „${name}“, wie der Entwurf es beschreibt. Im Code fehlt es.`,
            about: [id],
            accept: (current) => removeItems(current, [field.id]),
          });
        }
        // Other designs name types in words of their own.
        if (other && element.origin && simple(other.type) !== simple(field.type)) {
          add({
            key: `changed:${field.id}`,
            type: 'changed',
            title: `Feld ${name}.${field.name}`,
            detail: `Typ im Code: ${other.type}, im Entwurf: ${field.type || 'leer'}`,
            order: `Gib dem Feld \`${field.name}\` in „${name}“ den Typ \`${field.type}\`. Im Code ist er \`${other.type}\`.`,
            about: [id],
            accept: (current) => updateField(current, field.id, { type: other.type }),
          });
        }
      }
    }
  }

  // Relations between elements that both sides know.
  const top = (id: string) => elements.get(id)?.parent ?? id;
  const connected = new Set(
    design.relations.flatMap(({ from, to, kind }) =>
      kind === 'references' ? [`${from} ${to}`, `${to} ${from}`] : [`${top(from)} ${top(to)}`],
    ),
  );
  for (const relation of code.relations) {
    const [from, to] = [partnerOf(relation.from), partnerOf(relation.to)];
    if (!from || !to || from === to || connected.has(`${from} ${to}`)) continue;
    // Reading and writing the same database are one difference.
    connected.add(`${from} ${to}`);
    const [source, target] = [elements.get(from)!.name, elements.get(to)!.name];
    const same = code.relations.filter((other) => partnerOf(other.from) === from && partnerOf(other.to) === to);
    add({
      key: `added:${from}:${to}`,
      type: 'added',
      title: `„${source}“ ${same.map(({ kind }) => RELATION_NAMES[kind]).join(' und ')} „${target}“`,
      order: `Löse die Verbindung von „${source}“ zu „${target}“. Der Entwurf sieht sie nicht vor.`,
      about: [from],
      accept: (current) => same.reduce((result, other) => copyRelation(result, other, from, to), current),
    });
  }

  // Elements that only the design has. What was never found can also be something the import does not see.
  const matched = new Set(matches.values());
  const unseen: string[] = [];
  for (const element of design.elements) {
    if (matched.has(element.id) || !(COMPARED as readonly string[]).includes(element.kind)) continue;
    if (!expected(element)) continue;
    const name = `${KIND_NAMES[element.kind]} „${element.name}“`;
    if (!element.origin) {
      unseen.push(`„${element.name}“`);
      continue;
    }
    add({
      key: `missing:${element.id}`,
      type: 'missing',
      title: name,
      detail: element.origin.files.length > 0 ? `War in ${element.origin.files.join(', ')}.` : undefined,
      order: `Ergänze ${name}, wie der Entwurf es beschreibt. Im Code fehlt das.`,
      about: [element.id],
      accept: (current) => removeItems(current, [element.id]),
    });
  }
  if (unseen.length > 0) notes.push(`Im Code nicht erkannt: ${unseen.join(', ')}. Das kann auch am Vergleich liegen.`);
  if (planned > 0) notes.push('Teile, deren Aufgaben noch nicht umgesetzt sind, zählen nicht als Abweichung.');
  return { findings, notes };
}

/** Puts the order into a task for Claude Code. All orders share one until it is started. */
export function order(design: Design, { order: text, about }: Finding, tasks: BuildTask[]): Design {
  const started = new Set(tasks.filter(({ status }) => status !== 'open').map(({ id }) => id));
  let next = design;
  let task = design.tasks.find(({ id, title }) => title === ALIGN_TITLE && !started.has(id));
  if (!task) {
    let id: string;
    [next, id] = addTask(design);
    next = updateTask(next, id, {
      title: ALIGN_TITLE,
      goal: 'Der Code entspricht wieder dem Entwurf.',
      outOfScope: 'Alles, was hier nicht genannt ist.',
      verify: 'Alle Tests laufen ohne Fehler. Tests für Entferntes sind gelöscht, für Ergänztes gibt es neue.',
    });
    task = next.tasks.find((item) => item.id === id)!;
  }
  return updateTask(next, task.id, {
    builds: [...new Set([...task.builds, ...about])],
    constraints: [...task.constraints, { text, source: about[0] ?? '' }],
  });
}
