// The functions with which an AI works on a design. The AI in the app and the MCP server offer the
// same ones, see docs/ki-und-mcp.md. The server runs this file, see src/engine.ts.
import { checkDesign } from './check';
import { exportFiles } from './export';
import * as model from './model';
import {
  CARDINALITIES,
  ELEMENT_KINDS,
  KIND_NAMES,
  RELATION_KINDS,
  SYSTEM,
  indexOf,
  type Design,
  type Element,
  type Operation,
  type Param,
} from './model';

type Schema = Record<string, unknown>;

export interface Tool {
  name: string;
  title: string;
  description: string;
  inputSchema: Schema;
  /** Whether it leaves the design as it is. */
  readOnly: boolean;
}

/** A mistake in a call. The text tells the AI how to do it right. */
export class ToolError extends Error {}

const text = (description?: string): Schema => ({ type: 'string', ...(description && { description }) });
const flag = (description: string): Schema => ({ type: 'boolean', description });
const oneOf = (values: readonly string[], description?: string): Schema => ({
  type: 'string',
  enum: values,
  ...(description && { description }),
});
const listOf = (items: Schema, description?: string): Schema => ({
  type: 'array',
  items,
  ...(description && { description }),
});
const object = (properties: Record<string, Schema>, required: string[] = []): Schema => ({
  type: 'object',
  properties,
  required,
  additionalProperties: false,
});

const id = text('Nur zum Ändern: ID von etwas Vorhandenem. Ohne ID entsteht etwas Neues.');
const elementRef = text('ID oder genauer Name eines Bausteins');
const param = object(
  {
    name: text(),
    field: text('Zugehöriges Feld als ID (F-5.1) oder als Datenobjekt.Feld. Typ und Regel stehen dann nur dort.'),
    type: text('Nur ohne field'),
    rule: text('Nur ohne field'),
    optional: { type: 'boolean' },
  },
  ['name'],
);

const LISTS = 'Eine angegebene Liste ersetzt die bisherige.';

interface Definition extends Tool {
  run: (design: Design, args: any) => { design: Design; result: unknown };
}

const define = (
  name: string,
  title: string,
  description: string,
  inputSchema: Schema,
  run: Definition['run'],
  readOnly = false,
): Definition => ({ name, title, description, inputSchema, run, readOnly });

const saving = (
  name: string,
  title: string,
  description: string,
  item: Schema,
  save: (design: Design, item: any) => [Design, unknown],
): Definition =>
  define(name, title, description, object({ items: { ...listOf(item), minItems: 1 } }, ['items']), (design, { items }) => {
    const saved: unknown[] = [];
    for (const entry of items) {
      const [next, result] = save(design, entry);
      design = next;
      saved.push(result);
    }
    return { design, result: { saved } };
  });

const DEFINITIONS: Definition[] = [
  define(
    'read_design',
    'Entwurf lesen',
    'Liefert den ganzen Entwurf mit allen IDs: Projekt, Anforderungen, Bausteine, Beziehungen, Entscheidungen, Fragen, Aufgaben und, falls vorhanden, feste Regeln. Regeln sind verbindlich und lassen sich nicht ändern.',
    object({}),
    (design) => {
      const { views, counters, ...rest } = design;
      return { design, result: rest };
    },
    true,
  ),
  define(
    'check_design',
    'Entwurf prüfen',
    'Nennt, was vor dem Export noch fehlt oder nicht zusammenpasst. „error“ sperrt den Export, „warning“ nicht.',
    object({}),
    (design) => ({ design, result: { findings: checkDesign(design) } }),
    true,
  ),
  define(
    'read_export',
    'Dateien für Claude Code lesen',
    'Liefert die erzeugten Markdown-Dateien, mit denen Claude Code die Software umsetzt. Ohne path kommt die Liste der Dateien in der Reihenfolge der Umsetzung, mit path der Inhalt einer Datei.',
    object({ path: text('Zum Beispiel prompts/01-links-speichern.md') }),
    (design, { path }) => {
      const errors = checkDesign(design).filter(({ severity }) => severity === 'error');
      if (errors.length > 0) {
        throw new ToolError(`Der Export ist gesperrt. ${errors.map((finding) => finding.text).join(' ')}`);
      }
      const files = exportFiles(design);
      if (!path) return { design, result: { files: files.map((file) => ({ path: file.path, task: file.task })) } };
      const file = files.find((candidate) => candidate.path === path);
      if (!file) throw new ToolError(`Es gibt keine Datei ${path}. Rufe read_export ohne path auf, um alle zu sehen.`);
      return { design, result: file };
    },
    true,
  ),
  define(
    'update_project',
    'Projekt beschreiben',
    `Ändert Angaben zur ganzen Software. ${LISTS} Was fehlt, bleibt.`,
    object({
      name: text(),
      goal: text('Was die Software erreichen soll, in ein bis zwei Sätzen'),
      audience: text('Für wen sie ist'),
      nonGoals: listOf(text(), 'Was ausdrücklich nicht dazugehört, je Eintrag ein Stichwort oder ein Satz'),
      stack: listOf(text(), 'Sprachen, Frameworks und Dienste mit Version'),
      commands: listOf(object({ name: text(), command: text() }, ['name', 'command']), 'Befehle zum Prüfen und Starten der fertigen Software'),
    }),
    (design, patch) => ({ design: model.updateProject(design, patch), result: 'ok' }),
  ),
  saving(
    'save_requirements',
    'Anforderungen speichern',
    'Legt Anforderungen mit ihren Kriterien an oder ändert sie. Nicht genannte Kriterien bleiben. Ein Kriterium beschreibt beobachtbares Verhalten mit konkreten Werten.',
    object(
      {
        id,
        title: text(),
        criteria: listOf(object({ id, text: text() }, ['text'])),
      },
      ['title'],
    ),
    (design, { id: given, title, criteria = [] }) => {
      let requirement = find(design.requirements, given, 'title', title);
      let next = design;
      let key = requirement?.id;
      if (key) next = model.updateRequirement(next, key, { title });
      else [next, key] = model.addRequirement(next, title);
      const ids: string[] = [];
      for (const criterion of criteria) {
        requirement = next.requirements.find((item) => item.id === key)!;
        let criterionId = find(requirement.criteria, criterion.id, 'text', criterion.text)?.id;
        if (criterionId) next = model.updateCriterion(next, criterionId, criterion.text);
        else [next, criterionId] = model.addCriterion(next, key!, criterion.text);
        ids.push(criterionId);
      }
      return [next, { id: key, title, criteria: ids }];
    },
  ),
  saving(
    'save_elements',
    'Bausteine speichern',
    `Legt Bausteine des Diagramms an oder ändert sie, samt Operationen und Feldern. actor: Person oder Rolle, ui: Oberfläche, service: laufender Teil mit Logik, datastore: Speicher, external: fremdes System, module: Teil eines service oder einer ui, entity: Datenobjekt in einem datastore. operations haben nur service, external und module, fields nur entity. Nicht genannte Operationen und Felder bleiben. ${LISTS.replace('Liste', 'Liste satisfies, files, inputs, outputs oder errors')} Lege Datenobjekte vor den Operationen an, die ihre Felder verwenden.`,
    object(
      {
        id,
        kind: oneOf(ELEMENT_KINDS),
        name: text(),
        parent: text('Nur bei module und entity: ID oder genauer Name des Bausteins, in dem es liegt'),
        description: text('Wofür er zuständig ist'),
        satisfies: listOf(text(), 'IDs der Anforderungen, zu denen er beiträgt'),
        files: listOf(text(), 'Nur für Bausteine, die es im Code schon gibt: Pfade der Dateien, in denen er steht'),
        operations: listOf(
          object(
            {
              id,
              name: text('Zum Beispiel POST /api/links'),
              input: text('Eingabe in Worten'),
              inputs: listOf(param),
              output: text('Ergebnis bei Erfolg in Worten'),
              outputs: listOf(param),
              errors: listOf(text(), 'Zum Beispiel 409 duplicate_url'),
            },
            ['name'],
          ),
        ),
        fields: listOf(object({ id, name: text(), type: text(), rule: text('Zum Beispiel eindeutig') }, ['name', 'type'])),
      },
      ['name'],
    ),
    saveElement,
  ),
  saving(
    'save_relations',
    'Beziehungen speichern',
    'Verbindet Bausteine oder ändert Verbindungen. actor uses ui, ui calls service, service reads oder writes datastore. Zwischen Datenobjekten references mit cardinality.',
    object({
      id,
      from: text('ID oder genauer Name eines Bausteins, SYSTEM steht für die ganze Software'),
      to: text('Wie from'),
      kind: oneOf(RELATION_KINDS),
      label: text('Was ausgetauscht wird, zum Beispiel HTTP und JSON'),
      cardinality: oneOf(CARDINALITIES, 'Nur bei references'),
    }),
    (design, { id: given, from, to, ...patch }) => {
      const end = (value: string) => (value === SYSTEM ? SYSTEM : element(design, value).id);
      const ends = { ...(from && { from: end(from) }), ...(to && { to: end(to) }) };
      if (given) {
        exists(design.relations, given);
        return [model.updateRelation(design, given, { ...ends, ...patch }), { id: given }];
      }
      if (!ends.from || !ends.to) throw new ToolError('Eine neue Beziehung braucht from und to.');
      const same = design.relations.find(
        (item) => item.from === ends.from && item.to === ends.to && (!patch.kind || item.kind === patch.kind),
      );
      if (same) return [model.updateRelation(design, same.id, patch), { id: same.id }];
      const added = model.addRelation(design, ends.from, ends.to);
      if (!added) throw new ToolError('Ein Baustein lässt sich nicht mit sich selbst verbinden.');
      return [model.updateRelation(added[0], added[1], patch), { id: added[1], ...ends }];
    },
  ),
  saving(
    'save_decisions',
    'Entscheidungen speichern',
    `Hält fest, warum etwas so ist und was verworfen wurde. ${LISTS}`,
    object(
      {
        id,
        title: text(),
        reason: text(),
        alternatives: listOf(object({ option: text(), rejectedBecause: text() }, ['option', 'rejectedBecause'])),
        affects: listOf(text(), 'Betroffene Bausteine, Operationen oder Felder als ID, Bausteine auch mit genauem Namen'),
      },
      ['title'],
    ),
    (design, { id: given, affects, ...patch }) => {
      let next = design;
      let key = find(design.decisions, given, 'title', patch.title)?.id;
      if (!key) [next, key] = model.addDecision(next);
      const targets = affects && {
        affects: unique(
          affects.map((target: string) => {
            const { operations, fields } = indexOf(design);
            return operations.has(target) || fields.has(target) ? target : element(design, target).id;
          }),
        ),
      };
      return [model.updateDecision(next, key, { ...patch, ...targets }), { id: key, title: patch.title }];
    },
  ),
  saving(
    'save_questions',
    'Fragen speichern',
    'Hält offene Fragen fest oder trägt Antworten ein. Beantworte nur, was der Nutzer selbst beantwortet hat.',
    object(
      {
        id,
        question: text(),
        blocking: flag('Ob ohne Antwort keine sinnvolle Umsetzung möglich ist'),
        answer: text(),
        resultsIn: listOf(text(), 'IDs der Entscheidungen, die daraus entstanden sind'),
      },
      ['question'],
    ),
    (design, { id: given, ...patch }) => {
      for (const decision of patch.resultsIn ?? []) exists(design.decisions, decision);
      let next = design;
      let key = find(design.questions, given, 'question', patch.question)?.id;
      if (!key) [next, key] = model.addQuestion(next);
      const resultsIn = patch.resultsIn && { resultsIn: unique(patch.resultsIn) };
      return [model.updateQuestion(next, key, { ...patch, ...resultsIn }), { id: key }];
    },
  ),
  saving(
    'save_tasks',
    'Aufgaben speichern',
    `Legt die Schritte der Umsetzung an oder ändert sie. Aus jeder Aufgabe wird ein Prompt für Claude Code. Sie lässt sich in einer Sitzung umsetzen und danach prüfen. ${LISTS} Jedes Kriterium braucht eine Aufgabe, die es nachweist, jeder neue Baustein eine, die ihn baut.`,
    object(
      {
        id,
        title: text(),
        goal: text('Was danach funktioniert, in ein bis zwei Sätzen'),
        dependsOn: listOf(text(), 'Aufgaben, die vorher fertig sein müssen, als ID oder genauer Titel'),
        builds: listOf(elementRef, 'Bausteine, die sie baut oder ändert'),
        criteria: listOf(text(), 'IDs der Kriterien, die sie nachweist'),
        constraints: listOf(
          object({ text: text(), source: text('Woraus die Vorgabe folgt: eine ID, der genaue Name eines Bausteins oder project.stack') }, ['text']),
          'Vorgaben, die nicht schon im Entwurf stehen. Sie legen Grenzen fest, nicht den Weg.',
        ),
        outOfScope: text('Was spätere Aufgaben übernehmen'),
        verify: text('Welche Befehle laufen und welche Ausgabe Claude zeigen soll'),
      },
      ['title'],
    ),
    (design, { id: given, dependsOn, builds, criteria, constraints, ...patch }) => {
      let next = design;
      let key = find(design.tasks, given, 'title', patch.title)?.id;
      if (!key) [next, key] = model.addTask(next);
      const known = design.requirements.flatMap((requirement) => requirement.criteria);
      for (const criterion of criteria ?? []) exists(known, criterion);
      return [
        model.updateTask(next, key, {
          ...patch,
          ...(dependsOn && {
            dependsOn: unique(
              dependsOn.map((other: string) => {
                const task = design.tasks.find((item) => item.id === other || item.title === other);
                if (!task) throw new ToolError(`Es gibt keine Aufgabe „${other}“. Lege sie zuerst an.`);
                return task.id;
              }),
            ),
          }),
          ...(builds && { builds: unique(builds.map((target: string) => element(design, target).id)) }),
          ...(criteria && { criteria: unique(criteria) }),
          ...(constraints && {
            constraints: constraints.map((item: { text: string; source?: string }) => ({
              text: item.text,
              source: source(design, item.source),
            })),
          }),
        }),
        { id: key, title: patch.title },
      ];
    },
  ),
  define(
    'remove_items',
    'Löschen',
    'Löscht Anforderungen, Kriterien, Bausteine, Operationen, Felder, Beziehungen, Entscheidungen, Fragen oder Aufgaben samt allen Verweisen darauf. Module werden mit ihrem Baustein gelöscht.',
    object({ ids: { ...listOf(text()), minItems: 1 } }, ['ids']),
    (design, { ids }) => {
      const known = allIds(design);
      for (const target of ids) if (!known.has(target)) throw new ToolError(`Es gibt kein ${target}.`);
      return { design: model.removeItems(design, ids), result: 'ok' };
    },
  ),
];

export const TOOLS: Tool[] = DEFINITIONS.map(({ run, ...tool }) => tool);

/** Expects arguments that match the schema of the tool. After an error, nothing has changed. */
export function callTool(design: Design, name: string, args: unknown): { design: Design; result: unknown } {
  const tool = DEFINITIONS.find((candidate) => candidate.name === name);
  if (!tool) throw new ToolError(`Es gibt kein Werkzeug ${name}.`);
  return tool.run(design, args);
}

const unique = (items: string[]) => [...new Set(items)];

function exists<T extends { id: string }>(items: T[], target: string): T {
  const item = items.find((candidate) => candidate.id === target);
  if (!item) throw new ToolError(`Es gibt kein ${target}.`);
  return item;
}

/** Finds by ID or else by name, so that a repeated call changes an item instead of doubling it. */
function find<T extends { id: string }>(items: T[], target: string | undefined, key: keyof T, value: unknown) {
  return target ? exists(items, target) : items.find((item) => item[key] === value);
}

function element(design: Design, target: string): Element {
  const byId = indexOf(design).elements.get(target);
  if (byId) return byId;
  const named = design.elements.filter(({ name }) => name === target);
  if (named.length === 1) return named[0]!;
  throw new ToolError(
    named.length === 0
      ? `Es gibt keinen Baustein „${target}“. Lege ihn zuerst an.`
      : `Mehrere Bausteine heißen „${target}“: ${named.map((item) => item.id).join(', ')}. Nimm die ID.`,
  );
}

/** What a constraint follows from. */
function source(design: Design, given = ''): string {
  const target = given.trim();
  if (!target || target.startsWith('project.') || allIds(design).has(target)) return target;
  return design.rules?.some(({ id }) => id === target) ? target : element(design, target).id;
}

function allIds(design: Design): Set<string> {
  const { elements, operations, fields } = indexOf(design);
  return new Set([
    ...elements.keys(),
    ...operations.keys(),
    ...fields.keys(),
    ...design.requirements.flatMap((item) => [item.id, ...item.criteria.map((criterion) => criterion.id)]),
    ...[...design.relations, ...design.decisions, ...design.questions, ...design.tasks].map((item) => item.id),
  ]);
}

function saveElement(design: Design, item: any): [Design, unknown] {
  const { id: given, kind, name, parent, description, satisfies, files, operations = [], fields = [] } = item;
  const old: Element | undefined = given
    ? exists(design.elements, given)
    : design.elements.find((other) => other.name === name && (!kind || other.kind === kind));
  const finalKind = kind ?? old?.kind;
  if (!finalKind) throw new ToolError(`Der neue Baustein „${name}“ braucht kind.`);
  if (operations.length > 0 && !model.hasOperations(finalKind)) {
    throw new ToolError(`„${name}“ ist ${KIND_NAMES[finalKind as Element['kind']]} und kann keine Operationen haben.`);
  }
  if (fields.length > 0 && !model.hasFields(finalKind)) throw new ToolError(`Nur Datenobjekte haben Felder, nicht „${name}“.`);
  for (const requirement of satisfies ?? []) exists(design.requirements, requirement);
  const home = parent && element(design, parent);
  if (home && !model.canContain(home.kind, finalKind)) {
    throw new ToolError(`${KIND_NAMES[finalKind as Element['kind']]} „${name}“ kann nicht in ${KIND_NAMES[home.kind as Element['kind']]} „${home.name}“ liegen.`);
  }

  let next = design;
  let key = old?.id;
  if (!key) [next, key] = model.addElement(next, finalKind, home?.id);
  next = model.updateElement(next, key, {
    name,
    ...(kind && { kind }),
    ...(home && { parent: home.id }),
    ...(description !== undefined && { description }),
    ...(satisfies && { satisfies: unique(satisfies) }),
    ...(files && { origin: files.length > 0 ? { files: unique(files) } : undefined }),
  });
  const own = () => indexOf(next).elements.get(key!)!;

  const fieldIds: string[] = [];
  for (const { id: fieldId, ...patch } of fields) {
    let target = find(own().fields ?? [], fieldId, 'name', patch.name)?.id;
    if (!target) [next, target] = model.addField(next, key);
    next = model.updateField(next, target, patch);
    fieldIds.push(target);
  }
  const operationIds: string[] = [];
  for (const { id: operationId, inputs, outputs, ...patch } of operations) {
    let target = find<Operation>(own().operations ?? [], operationId, 'name', patch.name)?.id;
    if (!target) [next, target] = model.addOperation(next, key);
    next = model.updateOperation(next, target, {
      ...patch,
      ...(inputs && { inputs: params(next, inputs) }),
      ...(outputs && { outputs: params(next, outputs) }),
    });
    operationIds.push(target);
  }
  return [
    next,
    {
      id: key,
      name,
      ...(operationIds.length > 0 && { operations: operationIds }),
      ...(fieldIds.length > 0 && { fields: fieldIds }),
    },
  ];
}

function params(design: Design, items: Param[]): Param[] {
  const { fields } = indexOf(design);
  return items.map(({ field, type, rule, ...rest }) => {
    if (!field) return { ...rest, type: type ?? '', ...(rule && { rule }) };
    if (fields.has(field)) return { ...rest, field };
    const dot = field.lastIndexOf('.');
    // A module often has the name of the data it works on, but only the data has fields.
    const data = { ...design, elements: design.elements.filter(({ kind }) => kind === 'entity') };
    const owner = dot > 0 ? element(data, field.slice(0, dot)) : undefined;
    const found = owner?.fields?.find(({ name }) => name === field.slice(dot + 1));
    if (!found) throw new ToolError(`Es gibt kein Feld „${field}“. Lege es zuerst an oder gib type statt field an.`);
    return { ...rest, field: found.id };
  });
}
