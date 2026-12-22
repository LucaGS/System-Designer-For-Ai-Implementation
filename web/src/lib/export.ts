// Turns a design into the files that Claude Code works with, see docs/ausgabeformat.md.
import { inOrder } from './check';
import {
  KIND_NAMES,
  RELATION_NAMES,
  SYSTEM,
  indexOf,
  type Cardinality,
  type Decision,
  type Design,
  type Element,
  type ElementKind,
  type Operation,
  type Param,
  type Relation,
  type Task,
} from './model';
import { cleanFileName } from './rules';

export interface ExportFile {
  path: string;
  content: string;
  /** The task a prompt belongs to. */
  task?: string;
}

/** Above these numbers a diagram is unreadable, and tools refuse to draw it. */
const MAX_DIAGRAM_ELEMENTS = 80;
const MAX_FILES = 10;

/**
 * Expects a design in which `checkDesign` finds no errors. With `fromApp` Claude Code fetches the tasks
 * from the app, so there are no files for them.
 */
export function exportFiles(design: Design, fromApp = false): ExportFile[] {
  const { ordered } = inOrder(design);
  const tasks = ordered.map((id) => design.tasks.find((task) => task.id === id)!);
  const digits = Math.max(2, String(tasks.length).length);
  return [
    { path: rulesPath(design), content: rules(design, fromApp) },
    ...ownRules(design),
    { path: 'docs/entwurf.md', content: overview(design) },
    { path: 'docs/entscheidungen.md', content: decisions(design) },
    ...(fromApp ? [] : tasks).map((task, index) => ({
      path: `prompts/${String(index + 1).padStart(digits, '0')}-${slug(task.title) || slug(task.id)}.md`,
      content: prompt(design, task),
      task: task.id,
    })),
  ];
}

/** A repository that already exists can have a CLAUDE.md of its own. Claude Code reads both files. */
const rulesPath = ({ project }: Design) => (project.repository ? '.claude/rules/entwurf.md' : 'CLAUDE.md');

/** Where each rule goes, by its ID. The server accepts any file name, so it is made safe here. */
function ruleFiles({ rules = [] }: Design): Map<string, string> {
  const taken = new Set<string>();
  return new Map(
    rules.map(({ id, file }) => {
      let name = cleanFileName(file) || `${slug(id)}.md`;
      if (taken.has(name.toLowerCase())) name = `${name.slice(0, -3)}-${slug(id)}.md`;
      taken.add(name.toLowerCase());
      return [id, `.claude/rules/${name}`];
    }),
  );
}

/** The user's rules go out unchanged. */
function ownRules(design: Design): ExportFile[] {
  const files = ruleFiles(design);
  return (design.rules ?? []).map(({ id, content }) => ({ path: files.get(id)!, content }));
}

const page = (...blocks: (string | false | undefined)[]) => `${blocks.filter(Boolean).join('\n\n')}\n`;
const lines = (items: string[]) => items.join('\n');
/** Further lines are indented, so that lists and code in an item stay part of it. */
const item = (text: string) => `- ${text.replace(/\n(?=.)/g, '\n  ')}`;
const list = (items: string[]) => lines(items.map(item));
/** "a, b und c" */
const and = (items: string[]) =>
  items.length < 2 ? items.join('') : `${items.slice(0, -1).join(', ')} und ${items.at(-1)}`;
const FENCE = '```';
const sentence = (text: string) =>
  /[.!?:]$/.test(text.trim()) || text.trim().endsWith(FENCE) ? text.trim() : `${text.trim()}.`;
/** Joins short entries in one line. Entries that are sentences or contain commas get a line each. */
const enumeration = (items: string[]) =>
  items.some((item) => /,|[.!?](\s|$)/.test(item)) ? `\n${list(items)}` : ` ${sentence(items.join(', '))}`;
/** One line that does not break out of a table. */
const cell = (text: string) => text.trim().replace(/\s*\n\s*/g, ' ').replaceAll('|', '\\|');
const code = (text: string) => (text ? `\`${cell(text)}\`` : '');
const table = (head: string[], rows: string[][]) =>
  lines([head, head.map(() => '---'), ...rows].map((row) => `| ${row.join(' | ')} |`));

export function slug(text: string): string {
  const letters: Record<string, string> = { ä: 'ae', ö: 'oe', ü: 'ue', ß: 'ss' };
  return text
    .toLowerCase()
    .replace(/[äöüß]/g, (letter) => letters[letter]!)
    .normalize('NFD')
    .replace(/\p{Mark}/gu, '')
    .replace(/[^a-z0-9]+/g, '-')
    .slice(0, 60)
    .replace(/^-|-$/g, '');
}

function rules(design: Design, fromApp: boolean): string {
  const { project, tasks } = design;
  const commands = project.commands?.filter(({ command }) => command) ?? [];
  // This file takes up context in every session, so a long list is cut down to what concerns several parts.
  const general =
    design.decisions.length <= 20 ? design.decisions : design.decisions.filter(({ affects }) => affects.length !== 1);
  return page(
    `# ${project.name}`,
    sentence(project.goal),
    `Der Entwurf steht in \`docs/entwurf.md\`, die Begründungen in \`docs/entscheidungen.md\`. IDs wie \`REQ-1\` oder \`${tasks[0]?.id ?? 'TASK-1'}\` verweisen dorthin oder auf die Aufgaben ${fromApp ? 'im System Designer, die der MCP-Server „aufgaben“ liefert' : 'in \`prompts/\`'}.`,
    commands.length > 0 &&
      `## Befehle\n\n${list(commands.map(({ name, command }) => (name ? `${name}: \`${command}\`` : `\`${command}\``)))}`,
    general.length > 0 &&
      `## Entscheidungen\n\nDas ist Absicht, auch wenn es anders ginge:\n\n${list(general.map(({ id, title }) => `${title} (${id})`))}`,
    '## Abweichungen\n\nWenn eine Vorgabe im Entwurf nicht umsetzbar ist oder sich widerspricht, halte an und frage nach. Ändere den Entwurf nicht selbst.',
  );
}

function overview(design: Design): string {
  const { project, requirements, questions } = design;
  const answered = questions.filter(({ answer }) => answer);
  const open = questions.filter(({ answer }) => !answer);
  const facts = [
    `**Ziel:** ${sentence(project.goal)}`,
    project.audience && `**Für wen:** ${sentence(project.audience)}`,
    project.nonGoals.length > 0 && `**Nicht enthalten:**${enumeration(project.nonGoals)}`,
    project.stack.length > 0 && `**Stack:**${enumeration(project.stack)}`,
    project.repository &&
      `**Bestehender Code:** ${project.repository.url}, Stand \`${project.repository.commit.slice(0, 12)}\`.`,
  ];
  return page(
    `# Entwurf: ${project.name}`,
    list(facts.filter((fact) => typeof fact === 'string' && fact !== '') as string[]),
    requirements.length > 0 && '## Anforderungen',
    ...requirements.map(
      ({ id, title, criteria }) =>
        `### ${id} ${title}\n\n${list(criteria.map((item) => `**${item.id}** ${item.text}`))}`,
    ),
    diagrams(design),
    design.elements.length > 0 &&
      `## Bausteine${project.repository ? '\n\nTeile davon hat ein Import im Code gefunden. Was er nicht erkannt hat, zum Beispiel Eingaben und Fehler, fehlt hier und steht nur im Code.' : ''}`,
    ...inPlace(design).map((element) => describe(design, element)),
    answered.length > 0 &&
      `## Geklärte Fragen\n\n${list(
        answered.map(({ id, question, answer, resultsIn }) =>
          [
            `**${id}** ${question} **${sentence(answer!)}**`,
            resultsIn?.length ? `Daraus ${resultsIn.length > 1 ? 'wurden' : 'wurde'} ${and(resultsIn)}.` : '',
          ]
            .join(' ')
            .trim(),
        ),
      )}`,
    open.length > 0 &&
      `## Offene Fragen\n\nSteht bei einer Frage eine Annahme, gilt sie bis zu einer Antwort. Sonst frage nach, wenn eine Aufgabe davon abhängt.\n\n${list(open.map(({ id, question }) => `**${id}** ${question}`))}`,
  );
}

/** Every element, each followed by what lies in it. */
function inPlace({ elements }: Design): Element[] {
  const children = new Map<string | undefined, Element[]>();
  const ids = new Set(elements.map(({ id }) => id));
  for (const element of elements) {
    const parent = element.parent && ids.has(element.parent) ? element.parent : undefined;
    children.set(parent, [...(children.get(parent) ?? []), element]);
  }
  const below = (id?: string): Element[] =>
    (children.get(id) ?? []).flatMap((element) => [element, ...below(element.id)]);
  return below();
}

function describe(design: Design, element: Element): string {
  const { elements } = indexOf(design);
  const { id, kind, name, description, parent, satisfies, origin, operations, fields } = element;
  const nameOf = (other: string) => (other === SYSTEM ? design.project.name : (elements.get(other)?.name ?? other));
  const home = parent && elements.get(parent);
  const files = origin?.files ?? [];
  const about = [
    description.trim() && sentence(description),
    home && `Liegt in ${home.id} ${home.name}.`,
    satisfies.length > 0 && `Erfüllt ${and(satisfies)}.`,
  ].filter(Boolean);
  const connections = joined(design.relations.filter(({ from, to }) => from === id || to === id)).map(
    ({ from, to, label }) => {
      const end = (other: string) => (other === SYSTEM ? nameOf(other) : `${other} ${nameOf(other)}`);
      return `${end(from)} → ${end(to)}: ${label}`;
    },
  );
  return [
    `### ${id} ${name} (${KIND_NAMES[kind]})`,
    about.join(' '),
    origin &&
      (files.length > 0
        ? `Gibt es schon im Code: ${files.slice(0, MAX_FILES).map(code).join(', ')}${files.length > MAX_FILES ? ` und ${files.length - MAX_FILES} weitere Dateien` : ''}.`
        : 'Gibt es schon im Code.'),
    operations?.length && operationTable(operations),
    fields?.length &&
      table(
        ['ID', 'Feld', 'Typ', 'Regel'],
        fields.map((field) => [field.id, code(field.name), cell(field.type), cell(field.rule ?? '')]),
      ),
    connections.length > 0 && `Verbindungen:\n\n${list(connections)}`,
  ]
    .filter(Boolean)
    .join('\n\n');
}

function operationTable(operations: Operation[]): string {
  const names = (params?: Param[]) =>
    params?.length ? code(`{ ${params.map(({ name, optional }) => name + (optional ? '?' : '')).join(', ')} }`) : '';
  const summary = table(
    ['ID', 'Operation', 'Eingabe', 'Erfolg', 'Fehler'],
    operations.map(({ id, name, input, inputs, output, outputs, errors }) => [
      id,
      code(name),
      cell(input ?? '') || names(inputs),
      cell(output) || names(outputs),
      (errors ?? []).map(code).join(', '),
    ]),
  );
  const values = (title: string, params?: Param[]) =>
    params?.length
      ? `${title} ${params
          .map(({ name, field, type, rule, optional }) => {
            const details = [optional && 'optional', field, type, rule].filter(Boolean).join(', ');
            return code(name) + (details && ` (${details})`);
          })
          .join(', ')}.`
      : '';
  const details = operations.flatMap(({ id, inputs, outputs }) => {
    const text = [values('Eingabe', inputs), values('Ausgabe', outputs)].filter(Boolean).join(' ');
    return text ? [`${id}: ${text}`] : [];
  });
  return details.length > 0 ? `${summary}\n\n${list(details)}` : summary;
}

/** Joins relations that run between the same two ends in the same direction. */
function joined(relations: Pick<Relation, 'from' | 'to' | 'kind' | 'label'>[]) {
  const labels = new Map<string, { from: string; to: string; labels: Set<string> }>();
  for (const { from, to, kind, label } of relations) {
    const key = `${from} ${to}`;
    const entry = labels.get(key) ?? { from, to, labels: new Set() };
    entry.labels.add(label || RELATION_NAMES[kind]);
    labels.set(key, entry);
  }
  return [...labels.values()].map(({ from, to, labels }) => {
    const texts = [...labels];
    // "a und b, nur bei c" would say that c holds for both.
    return { from, to, label: texts.some((text) => text.includes(',')) ? texts.join(' / ') : and(texts) };
  });
}

const SHAPES: Partial<Record<ElementKind, [string, string]>> = {
  actor: ['([', '])'],
  datastore: ['[(', ')]'],
  external: ['[[', ']]'],
};
const CARDINALITY_LINES: Record<Cardinality, string> = {
  '1:1': '||--||',
  '1:n': '||--o{',
  'n:1': '}o--||',
  'n:m': '}o--o{',
};
const quoted = (text: string) => `"${text.replace(/\s+/g, ' ').replaceAll('"', '#quot;')}"`;
/** Mermaid allows only simple words for the types and names of fields. */
const word = (text: string) => text.trim().replace(/[^\p{L}\p{N}_[\]()-]+/gu, '_').replace(/^(?!\p{L})/u, '_');

function diagrams(design: Design): string {
  const { elements } = indexOf(design);
  const blocks: string[] = [];
  const draw = (source: string[]) => blocks.push(`\`\`\`mermaid\n${lines(source)}\n\`\`\``);

  const parts = design.elements.filter(({ kind }) => kind !== 'entity' && kind !== 'module');
  if (parts.length > 0 && parts.length <= MAX_DIAGRAM_ELEMENTS) {
    // The diagram shows running parts, so what lies in them counts for the part itself.
    const outer = (id: string) => elements.get(id)?.parent ?? id;
    const drawn = new Set([SYSTEM, ...parts.map(({ id }) => id)]);
    const edges = design.relations
      .map((relation) => ({ ...relation, from: outer(relation.from), to: outer(relation.to) }))
      .filter(({ from, to }) => from !== to && drawn.has(from) && drawn.has(to));
    const usesSystem = edges.some(({ from, to }) => from === SYSTEM || to === SYSTEM);
    draw([
      'flowchart LR',
      ...(usesSystem ? [`  ${SYSTEM}[${quoted(design.project.name)}]`] : []),
      ...parts.map(({ id, kind, name }) => {
        const [open, close] = SHAPES[kind] ?? ['[', ']'];
        return `  ${id}${open}${quoted(name)}${close}`;
      }),
      ...joined(edges).map(({ from, to, label }) => `  ${from} -->|${quoted(label)}| ${to}`),
    ]);
  }

  const entities = design.elements.filter(({ kind }) => kind === 'entity');
  if (entities.length > 0 && entities.length <= MAX_DIAGRAM_ELEMENTS) {
    const isEntity = (id: string) => elements.get(id)?.kind === 'entity';
    draw([
      'erDiagram',
      ...entities.flatMap(({ id, name, fields }) => [
        `  ${id}[${quoted(name)}] {`,
        ...(fields ?? []).map((field) => `    ${word(field.type || 'offen')} ${word(field.name)}`),
        '  }',
      ]),
      ...design.relations
        .filter(({ kind, from, to }) => kind === 'references' && isEntity(from) && isEntity(to))
        .map(({ from, to, kind, label, cardinality }) => {
          const text = label || RELATION_NAMES[kind];
          return `  ${from} ${CARDINALITY_LINES[cardinality ?? 'n:m']} ${to} : ${quoted(cardinality ? text : `${text} (Anzahl offen)`)}`;
        }),
    ]);
  }
  return blocks.length > 0 ? `## Diagramm\n\n${blocks.join('\n\n')}` : '';
}

function describeDecision(design: Design, { id, title, reason, alternatives, affects }: Decision): string {
  const { elements, operations, fields } = indexOf(design);
  const nameOf = (id: string) =>
    (elements.get(id) ?? operations.get(id)?.operation ?? fields.get(id)?.field)?.name ?? '';
  const sources = design.questions.filter(({ resultsIn }) => resultsIn?.includes(id)).map((item) => item.id);
  return `## ${id} ${title}\n\n${list([
    ...(affects.length > 0 ? [`**Betrifft:** ${affects.map((item) => `${item} ${nameOf(item)}`.trim()).join(', ')}`] : []),
    ...(sources.length > 0 ? [`**Entstanden aus:** ${sources.join(', ')}`] : []),
    `**Grund:** ${sentence(reason)}`,
    ...alternatives.map(({ option, rejectedBecause }) =>
      rejectedBecause ? `**Verworfen:** ${option}. ${sentence(rejectedBecause)}` : `**Verworfen:** ${sentence(option)}`,
    ),
  ])}`;
}

function decisions(design: Design): string {
  return page(
    '# Entscheidungen',
    design.decisions.length === 0 && 'Es sind keine festgehalten.',
    ...design.decisions.map((decision) => describeDecision(design, decision)),
  );
}

/** What a task is about: the elements it builds, the decisions on them and the criteria it proves. */
function subject(design: Design, task: Task) {
  const { elements } = indexOf(design);
  const built = task.builds.flatMap((id) => elements.get(id) ?? []);
  // A module that has a task of its own belongs there.
  const planned = new Set(design.tasks.flatMap(({ builds }) => builds));
  const inside = design.elements.filter(
    ({ id, parent, kind }) => kind === 'module' && parent && task.builds.includes(parent) && !planned.has(id),
  );
  const touched = new Set(
    [...built, ...inside].flatMap(({ id, operations, fields }) => [
      id,
      ...(operations ?? []).map((item) => item.id),
      ...(fields ?? []).map((item) => item.id),
    ]),
  );
  const sources = new Set(task.constraints.map(({ source }) => source));
  const relevant = design.decisions.filter(({ id, affects }) => sources.has(id) || affects.some((item) => touched.has(item)));
  const requirements = design.requirements.filter(({ criteria }) => criteria.some(({ id }) => task.criteria.includes(id)));
  const criteria = requirements.flatMap((item) => item.criteria).filter(({ id }) => task.criteria.includes(id));
  return { built, inside, touched, relevant, requirements, criteria };
}

/** What only tasks after this one build. It would distract here. */
function laterThan(design: Design, task: Task): Set<string> {
  const { ordered } = inOrder(design);
  const position = ordered.indexOf(task.id);
  const later = design.tasks.filter(({ id }) => ordered.indexOf(id) > position);
  const earlier = design.tasks.filter(({ id }) => ordered.indexOf(id) <= position);
  const known = new Set(earlier.flatMap(({ builds }) => builds));
  return new Set(later.flatMap(({ builds }) => builds).filter((id) => !known.has(id)));
}

/**
 * Modules that a task before this one built in a neighbour. A page that calls a service needs the
 * operations of its modules, while its relation only leads to the service.
 */
function preparedIn(design: Design, task: Task, neighbours: Set<string>): string[] {
  const before = design.tasks.filter(({ id }) => task.dependsOn.includes(id)).flatMap(({ builds }) => builds);
  return design.elements
    .filter(({ id, kind, parent }) => kind === 'module' && parent && neighbours.has(parent) && before.includes(id))
    .map(({ id }) => id);
}

export interface ReleasedTask {
  id: string;
  title: string;
  dependsOn: string[];
  criteria: { id: string; text: string }[];
  /** The prompt together with the parts of the design it refers to. */
  text: string;
  /** Changes when the task would have to be done differently. */
  fingerprint: string;
}

/** What Claude Code gets when it fetches its tasks from the app. Expects a design without errors. */
export function releaseTasks(design: Design): ReleasedTask[] {
  return inOrder(design).ordered.map((id) => {
    const task = design.tasks.find((item) => item.id === id)!;
    const { built, inside, relevant, criteria } = subject(design, task);
    const fields = new Set(
      [...built, ...inside].flatMap(({ operations = [] }) =>
        operations.flatMap(({ inputs = [], outputs = [] }) => [...inputs, ...outputs].flatMap(({ field }) => field ?? [])),
      ),
    );
    const own = new Set([...built, ...inside]);
    const next = new Set(
      design.relations.flatMap(({ from, to }) => [
        ...(task.builds.includes(from) ? [to] : []),
        ...(task.builds.includes(to) ? [from] : []),
      ]),
    );
    for (const module of preparedIn(design, task, next)) next.add(module);
    const later = laterThan(design, task);
    const around = design.elements.filter(
      (element) =>
        !own.has(element) &&
        element.kind !== 'actor' &&
        ((next.has(element.id) &&
          // Data that is there already can be read in the code, new data only here.
          (element.origin ? element.kind !== 'entity' : !later.has(element.id))) || element.fields?.some((field) => fields.has(field.id))),
    );
    return {
      id,
      title: task.title,
      dependsOn: task.dependsOn,
      criteria: criteria.map(({ id, text }) => ({ id, text })),
      text: page(
        prompt(design, task, true).trim(),
        '# Auszug aus dem Entwurf',
        ...[...own, ...around].map((element) => describe(design, element)),
        ...relevant.map((decision) => describeDecision(design, decision)),
      ),
      fingerprint: fingerprint([
        [task.title, task.goal, task.outOfScope, task.verify, task.constraints.map(({ text }) => text)],
        criteria.map(({ id, text }) => [id, text]),
        [...own].map(({ id, kind, name, description, operations = [], fields = [] }) => [
          [id, kind, name, description],
          operations.map(({ name, input, inputs, output, outputs, errors }) => [name, input, values(inputs), output, values(outputs), errors]),
          fields.map(({ name, type, rule }) => [name, type, rule]),
        ]),
        relevant.map(({ id, title, reason }) => [id, title, reason]),
        // Rules of fields that lie in other elements but pass through the operations of this task.
        [...fields].map((field) => {
          const found = indexOf(design).fields.get(field)?.field;
          return [field, found?.name, found?.type, found?.rule];
        }),
      ]),
    };
  });
}

const values = (params: Param[] = []) =>
  params.map(({ name, field, type, rule, optional }) => [name, field, type, rule, optional]);

/**
 * A short sum of lists of texts, not made to withstand attacks. Takes lists and no objects, because the
 * database does not keep the order of keys.
 */
function fingerprint(parts: unknown[]): string {
  let a = 0xdeadbeef;
  let b = 0x41c6ce57;
  for (const char of JSON.stringify(parts)) {
    const code = char.codePointAt(0)!;
    a = Math.imul(a ^ code, 2654435761);
    b = Math.imul(b ^ code, 1597334677);
  }
  a = Math.imul(a ^ (a >>> 16), 2246822507) ^ Math.imul(b ^ (b >>> 13), 3266489909);
  b = Math.imul(b ^ (b >>> 16), 2246822507) ^ Math.imul(a ^ (a >>> 13), 3266489909);
  return [a, b].map((half) => (half >>> 0).toString(16).padStart(8, '0')).join('');
}

/** With `complete` the parts of the design follow the prompt, so there is nothing to look up. */
function prompt(design: Design, task: Task, complete = false): string {
  const { elements } = indexOf(design);
  const { built, inside, touched, relevant, requirements, criteria } = subject(design, task);
  const { ordered } = inOrder(design);
  const earlier = new Set(
    design.tasks
      .filter(({ id }) => ordered.indexOf(id) < ordered.indexOf(task.id))
      .flatMap(({ builds }) => builds),
  );
  const later = laterThan(design, task);
  const neighbours = new Set(
    design.relations.flatMap(({ from, to }) => {
      if (touched.has(from) === touched.has(to)) return [];
      const other = touched.has(from) ? to : from;
      const neighbour = elements.get(other);
      const matters = neighbour && neighbour.kind !== 'actor' && (neighbour.origin || !later.has(other));
      return matters ? [other] : [];
    }),
  );
  for (const module of preparedIn(design, task, neighbours)) if (!touched.has(module)) neighbours.add(module);
  const isThere = ({ id, origin }: Element) => origin !== undefined || earlier.has(id);
  const added = built.filter((element) => !isThere(element)).map(({ id }) => id);
  const changed = built.filter(isThere).map(({ id }) => id);
  const imported = built.filter(({ origin }) => origin).map(({ id }) => id);
  const named = (ids: Iterable<string>) => and([...ids].map((id) => `${id} ${elements.get(id)?.name ?? ''}`.trim()));

  const constraints = task.constraints
    .filter(({ text }) => text.trim())
    .map(({ text, source }) => {
      const origin =
        ruleFiles(design).get(source) ?? source.replace(/^project\.stack$/, 'Stack').replace(/^project\..*$/, 'Projekt');
      if (!origin) return sentence(text);
      const ending = text.trim().endsWith(FENCE) ? `\n(${origin})` : ` (${origin}).`;
      return text.trim().replace(/\.$/, '') + ending;
    });

  return page(
    lines([
      '---',
      `task: ${task.id}`,
      `dependsOn: [${task.dependsOn.join(', ')}]`,
      `builds: [${task.builds.join(', ')}]`,
      `criteria: [${task.criteria.join(', ')}]`,
      `decisions: [${relevant.map(({ id }) => id).join(', ')}]`,
      '---',
    ]),
    `# ${task.title}`,
    `## Ziel\n\n${sentence(task.goal)}`,
    !complete && `## Vorher lesen\n\n${list([
      `\`docs/entwurf.md\`: ${[...requirements.map(({ id }) => id), ...built.map(({ id }) => id), ...inside.map(({ id }) => id), ...neighbours].join(', ') || 'Ziel und Diagramm'}`,
      ...(relevant.length > 0 ? [`\`docs/entscheidungen.md\`: ${relevant.map(({ id }) => id).join(', ')}`] : []),
    ])}`,
    `## Vorgaben\n\n${list([
      ...(built.length > 0
        ? [
            `Diese Aufgabe ${[added.length > 0 && `baut ${named(added)}`, changed.length > 0 && `erweitert ${named(changed)}`].filter(Boolean).join(' und ')}. Namen, Ein- und Ausgaben, Felder und Regeln stehen im Entwurf. Schränkt ein Punkt unten sie für diese Aufgabe ein, gilt der Punkt.`,
          ]
        : []),
      ...(imported.length > 0
        ? [`Im Code gibt es schon ${named(imported)}. Lies die im Entwurf genannten Dateien, bevor du etwas änderst. Was der Entwurf nennt und im Code fehlt, ist neu.`]
        : []),
      ...(neighbours.size > 0 ? [`Von ${named(neighbours)} zählt hier nur die Schnittstelle.`] : []),
      ...constraints,
    ]) || 'Keine weiteren.'}`,
    task.outOfScope.trim() && `## Nicht Teil dieser Aufgabe\n\n${sentence(task.outOfScope)}`,
    criteria.length > 0 &&
      `## Fertig, wenn\n\nPrüfe jeden Punkt mit einem Test, der die ID im Namen trägt, zum Beispiel \`${criteria[0]!.id}\` oder, wo das nicht geht, \`${criteria[0]!.id.toLowerCase().replace(/\W/g, '_')}\`. Wo kein automatischer Test möglich ist, beschreibe, wie du ihn geprüft hast.\n\n${list(criteria.map(({ id, text }) => `[ ] **${id}** ${text}`))}`,
    `## Nachweis\n\n${sentence(task.verify)}`,
  );
}
