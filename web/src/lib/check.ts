// Finds what is still missing before a design can be exported, see docs/entwurfsmodell.md.
import { KIND_NAMES, SYSTEM, indexOf, type Design, type Element } from './model';

export interface Finding {
  /** Errors block the export, warnings do not. */
  severity: 'error' | 'warning';
  text: string;
  /** What has to change, for a link to it. */
  id: string;
}

export function checkDesign(design: Design): Finding[] {
  const findings: Finding[] = [];
  const error = (id: string, text: string) => findings.push({ severity: 'error', id, text });
  const warning = (id: string, text: string) => findings.push({ severity: 'warning', id, text });
  const { project, requirements, elements, relations, decisions, questions, tasks } = design;
  const index = indexOf(design);

  const known = new Set<string>();
  const define = (id: string) => (known.has(id) ? error(id, `${id} ist doppelt vergeben.`) : known.add(id));
  for (const { id, criteria } of requirements) [id, ...criteria.map((item) => item.id)].forEach(define);
  for (const { id, operations, fields } of elements) {
    [id, ...(operations ?? []).map((item) => item.id), ...(fields ?? []).map((item) => item.id)].forEach(define);
  }
  for (const { id } of [...relations, ...decisions, ...questions, ...tasks]) define(id);

  const refer = (from: string, targets: (string | undefined)[]) => {
    for (const target of targets) {
      if (target && !known.has(target)) error(from, `${from} verweist auf ${target}, das es nicht gibt.`);
    }
  };
  for (const { id, parent, satisfies, operations } of elements) {
    refer(id, [parent, ...satisfies]);
    for (const operation of operations ?? []) {
      refer(operation.id, [...(operation.inputs ?? []), ...(operation.outputs ?? [])].map(({ field }) => field));
    }
  }
  for (const { id, from, to } of relations) refer(id, [from, to].filter((end) => end !== SYSTEM));
  for (const { id, affects } of decisions) refer(id, affects);
  for (const { id, resultsIn } of questions) refer(id, resultsIn ?? []);
  for (const { id, dependsOn, builds, criteria } of tasks) refer(id, [...dependsOn, ...builds, ...criteria]);

  const need = (id: string, value: string, text: string) => {
    if (!value.trim()) error(id, text);
  };
  need('project', project.name, 'Die Software hat keinen Namen.');
  need('project', project.goal, 'Das Ziel der Software fehlt.');
  if (tasks.length === 0) error('tasks', 'Es gibt noch keine Aufgabe, aus der ein Prompt entstehen kann.');

  const proven = new Set(tasks.flatMap(({ criteria }) => criteria));
  for (const { id, title, criteria } of requirements) {
    need(id, title, `${id} hat keinen Titel.`);
    if (criteria.length === 0) error(id, `${id} hat kein Kriterium, an dem man die Erfüllung erkennt.`);
    for (const criterion of criteria) {
      need(criterion.id, criterion.text, `${criterion.id} hat keinen Text.`);
      if (!proven.has(criterion.id)) error(criterion.id, `${criterion.id} wird von keiner Aufgabe nachgewiesen.`);
    }
  }

  const built = new Set(tasks.flatMap(({ builds }) => builds));
  const isBuilt = ({ id, kind, parent }: Element) =>
    built.has(id) || (kind === 'module' && parent !== undefined && built.has(parent));
  for (const element of elements) {
    const { id, kind, name, satisfies, origin, operations, fields } = element;
    need(id, name, `${id} hat keinen Namen.`);
    for (const operation of operations ?? []) need(operation.id, operation.name, `${operation.id} hat keinen Namen.`);
    for (const field of fields ?? []) need(field.id, field.name, `${field.id} hat keinen Namen.`);
    if (kind === 'actor' || kind === 'external' || origin) continue;
    if (!isBuilt(element)) error(id, `${KIND_NAMES[kind]} „${name}“ (${id}) wird von keiner Aufgabe gebaut.`);
    // A module does its part of what the element around it is for.
    const { parent } = element;
    if (satisfies.length === 0 && !(kind === 'module' && parent && index.elements.get(parent)?.satisfies.length)) {
      warning(id, `${KIND_NAMES[kind]} „${name}“ (${id}) erfüllt keine Anforderung.`);
    }
  }

  for (const { id, title, reason, alternatives } of decisions) {
    need(id, title, `${id} hat keinen Titel.`);
    need(id, reason, `${id} hat keine Begründung.`);
    if (alternatives.length === 0) warning(id, `${id} nennt keine verworfene Alternative.`);
  }
  for (const { id, question, blocking, answer } of questions) {
    need(id, question, `${id} hat keinen Text.`);
    if (answer) continue;
    if (blocking) error(id, `${id} ist offen und muss vor dem Export geklärt werden.`);
    else warning(id, `${id} ist noch offen.`);
  }
  for (const { id, title, goal, verify } of tasks) {
    need(id, title, `${id} hat keinen Titel.`);
    need(id, goal, `${id} hat kein Ziel.`);
    need(id, verify, `${id} nennt keinen Nachweis, den Claude am Ende zeigen soll.`);
  }
  const { waiting } = inOrder(design);
  if (waiting.length > 0) {
    error(waiting[0]!, `Diese Aufgaben warten im Kreis aufeinander: ${waiting.join(', ')}.`);
  }
  return findings;
}

/** Tasks in the order in which they can be done, and those that never can because of a circle. */
export function inOrder({ tasks }: Design): { ordered: string[]; waiting: string[] } {
  const ids = new Set(tasks.map(({ id }) => id));
  const done = new Set<string>();
  let left = tasks;
  while (left.length > 0) {
    // One at a time, so that independent tasks keep the order they have in the design.
    const next = left.find(({ dependsOn }) => dependsOn.every((id) => done.has(id) || !ids.has(id)));
    if (!next) break;
    done.add(next.id);
    left = left.filter((task) => task !== next);
  }
  return { ordered: [...done], waiting: left.map(({ id }) => id) };
}
