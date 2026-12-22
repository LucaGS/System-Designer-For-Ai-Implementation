import { readFileSync } from 'node:fs';
import Ajv from 'ajv/dist/2020';
import { expect, test } from 'vitest';
import type { Design } from './model';
import { upgrade } from './upgrade';

const schema = JSON.parse(readFileSync(new URL('../../../schema/design.schema.json', import.meta.url), 'utf8'));

const element = (id: string, kind: string, rest = {}) => ({ id, kind, name: id, description: '', satisfies: [], ...rest });
const node = (element: string, x: number) => ({ element, x, y: 0 });

const old = {
  schemaVersion: 1,
  counters: { EL: 5, REL: 4, VIEW: 3 },
  project: { name: 'Alt', goal: '', audience: '', nonGoals: [], stack: [], language: 'de' },
  requirements: [],
  elements: [
    element('EL-1', 'service', { operations: [{ name: 'GET /a', output: 'A' }, { name: 'GET /b', input: 'q', output: 'B' }] }),
    element('EL-2', 'datastore'),
    element('EL-3', 'datastore'),
    element('EL-4', 'entity', { fields: [{ name: 'id', type: 'int', rule: 'eindeutig' }] }),
    element('EL-5', 'entity'),
  ],
  relations: [
    { id: 'REL-1', from: 'EL-2', to: 'EL-4', kind: 'stores', label: 'speichert' },
    { id: 'REL-2', from: 'EL-3', to: 'EL-4', kind: 'stores', label: 'Kopie' },
    { id: 'REL-3', from: 'EL-1', to: 'EL-2', kind: 'reads' },
    { id: 'REL-4', from: 'EL-1', to: 'EL-5', kind: 'stores' },
  ],
  decisions: [],
  questions: [],
  tasks: [],
  views: [
    { id: 'VIEW-1', name: 'Überblick', nodes: [node('EL-1', 1), node('EL-2', 2), node('EL-3', 3)] },
    { id: 'VIEW-2', name: 'Datenmodell', nodes: [node('EL-4', 4)] },
    { id: 'VIEW-3', name: 'Gemischt', nodes: [node('EL-1', 5), node('EL-4', 6)] },
  ],
} as Parameters<typeof upgrade>[0];

test('an old design gets levels and IDs without losing anything', () => {
  const design = upgrade(old);
  const validate = new Ajv().compile(schema);
  validate(design);
  expect(validate.errors).toBeNull();

  expect(design.elements.map(({ parent }) => parent)).toEqual([undefined, undefined, undefined, 'EL-2', undefined]);
  expect(design.elements[0]!.operations).toEqual([
    { id: 'OP-1.1', name: 'GET /a', output: 'A' },
    { id: 'OP-1.2', name: 'GET /b', input: 'q', output: 'B' },
  ]);
  expect(design.elements[3]!.fields).toEqual([{ id: 'F-4.1', name: 'id', type: 'int', rule: 'eindeutig' }]);
  expect(design.counters).toMatchObject({ 'OP-1': 2, 'F-4': 1 });
  expect(design.relations.map(({ id, kind, label }) => [id, kind, label])).toEqual([
    ['REL-2', 'writes', 'Kopie'],
    ['REL-3', 'reads', undefined],
    ['REL-4', 'writes', 'speichert'],
  ]);
  expect(design.views.map(({ id, name, scope }) => [id, name, scope])).toEqual([
    ['VIEW-1', '', 'SYSTEM'],
    ['VIEW-2', '', 'EL-2'],
    ['VIEW-3', 'Gemischt', undefined],
  ]);
});

test('a current design stays the same object', () => {
  const current: Design = upgrade(old);
  expect(upgrade(current)).toBe(current);
});
