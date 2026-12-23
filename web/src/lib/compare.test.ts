import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import type { BuildTask } from './api';
import { checkDesign } from './check';
import { compare, order, routeOf } from './compare';
import { emptyDesign, type Design, type Element } from './model';

const example: Design = JSON.parse(
  readFileSync(new URL('../../../docs/beispiel-link-sammlung/design.json', import.meta.url), 'utf8'),
);
const done = example.tasks.map(({ id }) => ({ id, status: 'accepted', criteria: [] }) as unknown as BuildTask);
const repository = { url: 'https://github.com/a/b', commit: 'f'.repeat(40) };

/** What the import finds in the code of the example. */
function scanned(...routes: string[]): Design {
  const element = (id: string, kind: Element['kind'], name: string): Element => ({
    id,
    kind,
    name,
    description: '',
    satisfies: [],
    origin: { files: ['package.json'] },
  });
  const design = emptyDesign('links');
  return {
    ...design,
    project: { ...design.project, repository },
    elements: [
      {
        ...element('EL-1', 'service', 'links'),
        operations: ['POST /api/links', 'GET /api/links', 'GET /api/tags', ...routes].map((name, index) => ({
          id: `OP-1.${index + 1}`,
          name,
          output: '',
        })),
      },
      element('EL-2', 'datastore', 'SQLite'),
      { ...element('EL-3', 'entity', 'links'), parent: 'EL-2', fields: ['id', 'url', 'title', 'created_at'].map((name, index) => ({ id: `F-3.${index + 1}`, name, type: 'text' })) },
      { ...element('EL-4', 'entity', 'tags'), parent: 'EL-2', fields: [{ id: 'F-4.1', name: 'name', type: 'text' }] },
    ],
    relations: [
      { id: 'REL-1', from: 'EL-1', to: 'EL-2', kind: 'reads' },
      { id: 'REL-2', from: 'EL-1', to: 'EL-2', kind: 'writes' },
    ],
  };
}

test('code that follows the design has no differences', () => {
  const { findings, notes } = compare(example, scanned(), done);
  expect(findings).toEqual([]);
  expect(notes).toEqual(['Im Code nicht erkannt: „Weboberfläche“. Das kann auch am Vergleich liegen.']);
});

test('an interface added by hand is a difference, and taking it over changes nothing else', () => {
  const code = scanned('DELETE /api/links/:id');
  const { findings } = compare(example, code, done);
  expect(findings.map(({ type, title }) => [type, title])).toEqual([
    ['added', 'Schnittstelle DELETE /api/links/:id in „API-Server“'],
  ]);

  const next = findings[0]!.accept(example);
  expect(compare(next, code, done).findings).toEqual([]);
  const service = next.elements.find(({ id }) => id === 'EL-3')!;
  const added = service.operations!.pop()!;
  expect(added).toMatchObject({ id: 'OP-3.4', name: 'DELETE /api/links/:id' });
  expect(next).toEqual({ ...example, counters: next.counters, project: { ...example.project, repository } });
});

test('Claude Code gets one task for all differences that the code should lose', () => {
  const code = scanned('DELETE /api/links/:id', 'GET /debug');
  let design = example;
  for (const finding of compare(design, code, done).findings) design = order(design, finding, done);
  expect(design.tasks).toHaveLength(example.tasks.length + 1);
  expect(design.tasks.at(-1)!.constraints).toHaveLength(2);
  expect(checkDesign(design).filter(({ severity }) => severity === 'error')).toEqual([]);
  expect(compare(design, code, done).findings.map(({ task }) => task)).toEqual(['TASK-4', 'TASK-4']);
});

test('what is missing only counts once its tasks are done', () => {
  const code = scanned();
  code.elements[0]!.operations!.pop();
  expect(compare(example, code).findings).toEqual([]);
  const [finding] = compare(example, code, done).findings;
  expect(finding).toMatchObject({ type: 'missing', title: 'Schnittstelle GET /api/tags in „API-Server“' });
  expect(compare(finding!.accept(example), code, done).findings).toEqual([]);
});

test('an element with another name can be connected, and a new one comes with its relations', () => {
  const code = scanned();
  code.elements.push({ ...code.elements[1]!, id: 'EL-5', name: 'Redis', origin: { files: ['compose.yaml'] } });
  code.relations.push({ id: 'REL-3', from: 'EL-1', to: 'EL-5', kind: 'reads' });
  const { findings } = compare(example, code, done);
  const redis = findings.find(({ title }) => title.includes('Redis'))!;

  const next = redis.accept(example);
  const added = next.elements.at(-1)!;
  expect(added).toMatchObject({ id: 'EL-7', name: 'Redis' });
  expect(next.relations.at(-1)).toMatchObject({ from: 'EL-3', to: 'EL-7', kind: 'reads' });

  const sqlite = findings.find(({ title }) => title.includes('SQLite'))!;
  const connected = sqlite.same!.choose(example, 'EL-4');
  expect(compare(connected, code, done).findings.map(({ title }) => title)).toEqual(['Datenspeicher „Redis“']);
});

test('an imported design equals its code, and changed types are found', () => {
  const code = scanned('GET /health');
  expect(compare(code, code).findings).toEqual([]);
  const changed = structuredClone(code);
  changed.elements[2]!.fields![1]!.type = 'varchar';
  const [finding] = compare(code, changed).findings;
  expect(finding).toMatchObject({ type: 'changed', title: 'Feld links.url' });
  expect(compare(finding!.accept(code), changed).findings).toEqual([]);
});

test('every difference has a key of its own, also when names repeat', () => {
  const code = scanned('GET /api/users/{id}', 'GET /api/users/{name}');
  const user = { ...code.elements[2]!, name: 'User' };
  code.elements.push({ ...user, id: 'EL-5' }, { ...user, id: 'EL-6' });
  const keys = compare(example, code, done).findings.map(({ key }) => key);
  expect(new Set(keys).size).toBe(keys.length);
  expect(keys.filter((key) => key.includes('users'))).toHaveLength(1);
});

test('routes are the same whatever their parameters are called', () => {
  expect(routeOf('GET /api/links/{linkId}/')).toBe(routeOf('get /api/Links/:id'));
  expect(routeOf('Link speichern')).toBeUndefined();
});
