// Lists what differs between two states of a design, for people who decide on a proposal.
import { KIND_NAMES, RELATION_NAMES, SYSTEM, indexOf, type Design } from './model';

export interface Difference {
  type: 'added' | 'changed' | 'removed';
  id: string;
  /** For example "Dienst API-Server". */
  title: string;
  /** What changed in it. */
  details: string[];
}

interface Entry {
  id: string;
  title: string;
  values: Record<string, unknown>;
}

const LABELS: Record<string, string> = {
  name: 'Name',
  title: 'Titel',
  goal: 'Ziel',
  audience: 'Für wen',
  nonGoals: 'Nicht enthalten',
  stack: 'Tech-Stack',
  commands: 'Befehle',
  description: 'Beschreibung',
  parent: 'Liegt in',
  kind: 'Art',
  satisfies: 'Erfüllt',
  text: 'Text',
  type: 'Typ',
  rule: 'Regel',
  input: 'Eingabe',
  inputs: 'Eingaben',
  output: 'Ausgabe',
  outputs: 'Ausgaben',
  errors: 'Fehler',
  label: 'Beschriftung',
  cardinality: 'Anzahl',
  from: 'Von',
  to: 'Nach',
  reason: 'Begründung',
  alternatives: 'Alternativen',
  affects: 'Betrifft',
  question: 'Frage',
  answer: 'Antwort',
  blocking: 'Muss vor dem Export geklärt sein',
  resultsIn: 'Führt zu',
  dependsOn: 'Nach',
  builds: 'Baut',
  criteria: 'Weist nach',
  constraints: 'Vorgaben',
  outOfScope: 'Nicht Teil der Aufgabe',
  verify: 'Nachweis',
};

/** Everything with an ID of its own, in the order in which people think about a design. */
function entries(design: Design): Map<string, Entry> {
  const { elements } = indexOf(design);
  const nameOf = (id: string) => (id === SYSTEM ? design.project.name : elements.get(id)?.name || id);
  const list: Entry[] = [
    { id: 'project', title: 'Projekt', values: { ...design.project } },
    ...design.requirements.flatMap(({ criteria, ...item }) => [
      { id: item.id, title: `Anforderung ${item.title}`, values: item },
      ...criteria.map((criterion) => ({ id: criterion.id, title: `Kriterium: ${criterion.text}`, values: { ...criterion } })),
    ]),
    ...design.elements.flatMap(({ operations = [], fields = [], ...item }) => [
      { id: item.id, title: `${KIND_NAMES[item.kind]} ${item.name}`, values: item },
      ...fields.map((field) => ({ id: field.id, title: `Feld ${item.name}.${field.name}`, values: { ...field } })),
      ...operations.map((operation) => ({
        id: operation.id,
        title: `Operation ${operation.name}`,
        values: { ...operation },
      })),
    ]),
    ...design.relations.map((item) => ({
      id: item.id,
      title: `${nameOf(item.from)} ${item.label || RELATION_NAMES[item.kind]} ${nameOf(item.to)}`,
      values: { ...item },
    })),
    ...design.decisions.map((item) => ({ id: item.id, title: `Entscheidung ${item.title}`, values: { ...item } })),
    ...design.questions.map((item) => ({ id: item.id, title: `Frage: ${item.question}`, values: { ...item } })),
    ...design.tasks.map((item) => ({ id: item.id, title: `Aufgabe ${item.title}`, values: { ...item } })),
  ];
  return new Map(list.map((entry) => [entry.id, entry]));
}

function show(value: unknown): string {
  if (value === undefined || value === '' || (Array.isArray(value) && value.length === 0)) return 'leer';
  if (typeof value === 'boolean') return value ? 'ja' : 'nein';
  if (!Array.isArray(value)) return String(value);
  return value
    .map((item) => (typeof item === 'object' ? Object.values(item as object).filter((part) => typeof part === 'string' && part).join(': ') : item))
    .join('; ');
}

export function differences(before: Design, after: Design): Difference[] {
  const old = entries(before);
  const next = entries(after);
  const result: Difference[] = [];
  for (const { id, title, values } of next.values()) {
    const previous = old.get(id)?.values;
    if (!previous) {
      result.push({ type: 'added', id, title, details: [] });
      continue;
    }
    const keys = [...new Set([...Object.keys(previous), ...Object.keys(values)])];
    const details = keys
      .filter((key) => show(previous[key]) !== show(values[key]) || JSON.stringify(previous[key]) !== JSON.stringify(values[key]))
      .map((key) => `${LABELS[key] ?? key}: ${show(previous[key])} → ${show(values[key])}`);
    if (details.length > 0) result.push({ type: 'changed', id, title, details });
  }
  for (const { id, title } of old.values()) {
    if (!next.has(id)) result.push({ type: 'removed', id, title, details: [] });
  }
  return result;
}
