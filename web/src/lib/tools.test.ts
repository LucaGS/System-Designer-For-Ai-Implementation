import { readFileSync } from 'node:fs';
import Ajv from 'ajv/dist/2020';
import { expect, test } from 'vitest';
import { checkDesign } from './check';
import { exportFiles } from './export';
import { emptyDesign, type Design } from './model';
import { TOOLS, ToolError, callTool } from './tools';

const read = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
const ajv = new Ajv();
const matchesSchema = ajv.compile(read('../../../schema/design.schema.json'));
const example: Design = read('../../../docs/beispiel-link-sammlung/design.json');

/** Calls tools one after the other, the way the server does it. */
function build(design: Design, calls: [string, unknown][]) {
  let result: any;
  for (const [name, args] of calls) {
    const tool = TOOLS.find((candidate) => candidate.name === name)!;
    expect(ajv.validate(tool.inputSchema, args), `${name}: ${ajv.errorsText()}`).toBe(true);
    ({ design, result } = callTool(design, name, args));
  }
  matchesSchema(design);
  expect(matchesSchema.errors).toBeNull();
  return { design, result };
}

const CALLS: [string, unknown][] = [
  ['update_project', { goal: 'Notizen teilen.', stack: ['Go 1.26'], commands: [{ name: 'Prüfen', command: 'go test ./...' }] }],
  ['save_requirements', { items: [{ title: 'Notiz speichern', criteria: [{ text: 'Eine leere Notiz ergibt 400.' }] }] }],
  [
    'save_elements',
    {
      items: [
        { kind: 'actor', name: 'Nutzer' },
        { kind: 'datastore', name: 'Datenbank', satisfies: ['REQ-1'] },
        {
          kind: 'entity',
          name: 'Notiz',
          parent: 'Datenbank',
          satisfies: ['REQ-1'],
          fields: [{ name: 'text', type: 'string', rule: '1 bis 500 Zeichen' }],
        },
        {
          kind: 'service',
          name: 'API',
          satisfies: ['REQ-1'],
          operations: [{ name: 'POST /notes', inputs: [{ name: 'text', field: 'Notiz.text' }], output: '201', errors: ['400'] }],
        },
      ],
    },
  ],
  ['save_relations', { items: [{ from: 'Nutzer', to: 'API' }, { from: 'API', to: 'Datenbank', kind: 'writes' }] }],
  [
    'save_decisions',
    { items: [{ title: 'Kein ORM', reason: 'Eine Tabelle.', alternatives: [{ option: 'GORM', rejectedBecause: 'Zu groß.' }], affects: ['API'] }] },
  ],
  ['save_questions', { items: [{ question: 'Gibt es Konten?', blocking: true, answer: 'Nein.' }] }],
  [
    'save_tasks',
    {
      items: [
        { title: 'Speichern', goal: 'Es geht.', builds: ['API', 'Datenbank', 'Notiz'], criteria: ['AC-1.1'], constraints: [{ text: 'Eine Datei.' }], verify: 'go test ./...' },
        { title: 'Aufräumen', goal: 'Es ist schön.', dependsOn: ['Speichern'], verify: 'go vet' },
      ],
    },
  ],
];

test('a whole design can be built from nothing', () => {
  const { design } = build(emptyDesign('Notizen'), CALLS);
  expect(checkDesign(design)).toEqual([]);
  expect(exportFiles(design).map(({ path }) => path)).toContain('prompts/02-aufraeumen.md');
  expect(design.elements[3]!.operations![0]!.inputs).toEqual([{ name: 'text', field: 'F-3.1' }]);
  expect(design.tasks[1]!.dependsOn).toEqual(['TASK-1']);
});

test('the same calls again change nothing', () => {
  const { design } = build(emptyDesign('Notizen'), CALLS);
  expect(build(design, CALLS).design).toEqual(design);
});

test('existing items are changed by ID and keep what is not mentioned', () => {
  const { design } = build(example, [
    ['save_elements', { items: [{ id: 'EL-3', name: 'Server', operations: [{ id: 'OP-3.3', name: 'GET /api/labels' }] }] }],
    ['remove_items', { ids: ['REQ-4', 'TASK-1'] }],
  ]);
  const server = design.elements.find(({ id }) => id === 'EL-3')!;
  expect(server).toMatchObject({ name: 'Server', kind: 'service', satisfies: ['REQ-1', 'REQ-2', 'REQ-3'] });
  expect(server.operations!.map(({ name }) => name)).toEqual(['POST /api/links', 'GET /api/links', 'GET /api/labels']);
  expect(design.elements.find(({ id }) => id === 'EL-2')!.satisfies).toEqual([]);
  expect(design.tasks.map(({ dependsOn }) => dependsOn)).toEqual([[], ['TASK-2']]);
  expect(design.tasks[1]!.criteria).toEqual([]);
});

test('parts that the import missed can be added as existing', () => {
  const { design } = build(example, [
    ['save_elements', { items: [{ kind: 'module', name: 'Link', parent: 'EL-3', files: ['src/links.ts'] }] }],
    // A module and the data it works on may share a name.
    ['save_elements', { items: [{ id: 'EL-3', name: 'API-Server', operations: [{ name: 'GET /x', inputs: [{ name: 'u', field: 'Link.url' }] }] }] }],
  ]);
  expect(design.elements.at(-1)!.origin).toEqual({ files: ['src/links.ts'] });
  expect(checkDesign(design).filter(({ severity }) => severity === 'error')).toEqual([]);
});

test('a reference that is given twice is kept once', () => {
  const { design } = build(emptyDesign('Notizen'), CALLS);
  const id = design.questions[0]!.id;
  const items = [{ id, question: 'Gibt es Konten?', resultsIn: ['DEC-1', 'DEC-1'] }];
  expect(callTool(design, 'save_questions', { items }).design.questions[0]!.resultsIn).toEqual(['DEC-1']);
});

test('mistakes are explained', () => {
  const attempt = (name: string, args: unknown) => () => callTool(example, name, args);
  expect(attempt('save_relations', { items: [{ from: 'EL-1', to: 'Fehlt' }] })).toThrow('keinen Baustein „Fehlt“');
  expect(attempt('save_elements', { items: [{ name: 'Neu' }] })).toThrow('braucht kind');
  expect(attempt('save_elements', { items: [{ kind: 'ui', name: 'X', fields: [{ name: 'a', type: 'b' }] }] })).toThrow('Nur Datenobjekte');
  expect(attempt('save_elements', { items: [{ kind: 'entity', name: 'X', parent: 'EL-3' }] })).toThrow('kann nicht in');
  expect(attempt('save_tasks', { items: [{ title: 'X', criteria: ['AC-9.9'] }] })).toThrow('AC-9.9');
  const constrained = (source: string) => ({ items: [{ id: 'TASK-1', title: 'X', constraints: [{ text: 'Kurz', source }] }] });
  expect(attempt('save_tasks', constrained('Fehlt'))).toThrow('keinen Baustein „Fehlt“');
  expect(build(example, [['save_tasks', constrained('API-Server')]]).design.tasks[0]!.constraints[0]!.source).toBe('EL-3');
  expect(attempt('remove_items', { ids: ['EL-99'] })).toThrow(ToolError);
  expect(() => callTool(emptyDesign('Leer'), 'read_export', {})).toThrow('gesperrt');
});

test('the generated files can be read', () => {
  const { result } = build(example, [['read_export', {}]]);
  expect(result.files).toHaveLength(6);
  expect(build(example, [['read_export', { path: 'CLAUDE.md' }]]).result.content).toContain('# Link-Sammlung');
});
