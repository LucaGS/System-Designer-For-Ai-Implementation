import { readFileSync } from 'node:fs';
import Ajv from 'ajv/dist/2020';
import { describe, expect, test } from 'vitest';
import * as model from './model';
import type { Design } from './model';

const read = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
const matchesSchema = new Ajv().compile(read('../../../schema/design.schema.json'));
const example: Design = read('../../../docs/beispiel-link-sammlung/design.json');
const inputsOf = (design: Design, id: string) => model.indexOf(design).operations.get(id)!.operation.inputs;

function expectValid(design: Design) {
  matchesSchema(design);
  expect(matchesSchema.errors).toBeNull();
}

test('an empty design and the example match the schema', () => {
  expectValid(model.emptyDesign('Neu'));
  expectValid(example);
});

test('every kind of element and relation matches the schema', () => {
  let design = model.emptyDesign('Neu');
  for (const kind of model.ELEMENT_KINDS) [design] = model.addElement(design, kind);
  const ids = [model.SYSTEM, ...design.elements.map(({ id }) => id)];
  for (const from of ids) {
    for (const to of ids) design = model.addRelation(design, from, to)?.[0] ?? design;
  }
  expect(design.relations).toHaveLength(56);
  expectValid(design);
});

test('a deleted ID is not used again', () => {
  const [first, id] = model.addElement(model.emptyDesign('Neu'), 'ui');
  const [, next] = model.addElement(model.removeItems(first, [id]), 'ui');
  expect([id, next]).toEqual(['EL-1', 'EL-2']);

  const [field, fieldId] = model.addField(example, 'EL-6');
  const [again, nextFieldId] = model.addField(model.removeItems(field, [fieldId]), 'EL-6');
  expect([fieldId, nextFieldId]).toEqual(['F-6.2', 'F-6.3']);
  expectValid(again);
});

describe('deleting', () => {
  test('a datastore removes what points to it and keeps the data objects', () => {
    const design = model.removeItems(example, ['EL-4']);
    expect(design.relations.map((relation) => relation.id)).toEqual(['REL-1', 'REL-2', 'REL-7']);
    expect(design.elements.map(({ id, parent }) => [id, parent])).toEqual([
      ['EL-1', undefined],
      ['EL-2', undefined],
      ['EL-3', undefined],
      ['EL-5', undefined],
      ['EL-6', undefined],
    ]);
    expect(design.views.map(({ scope }) => scope)).toEqual(['SYSTEM']);
    expect(design.decisions[0]!.affects).toEqual([]);
    expect(design.tasks[0]!.builds).toEqual(['EL-3', 'EL-5']);
    expectValid(design);
    expect(example.elements).toHaveLength(6);
  });

  test('a service removes its modules', () => {
    const [design, id] = model.addElement(example, 'module', 'EL-3');
    expect(model.removeItems(design, ['EL-3']).elements.some((element) => element.id === id)).toBe(false);
  });

  test('a field leaves its type and rule with the values that used it', () => {
    const design = model.removeItems(example, ['F-5.3']);
    expect(inputsOf(design, 'OP-3.1')![1]).toEqual({
      name: 'title',
      type: 'string',
      rule: 'ohne Leerraum am Rand, 1 bis 200 Zeichen',
    });
    expect(inputsOf(design, 'OP-3.1')![0]).toEqual({ name: 'url', field: 'F-5.2' });
    expectValid(design);
  });
});

test('changing the kind drops details that no longer apply', () => {
  const [withModule, id] = model.addElement(example, 'module', 'EL-3');
  const ui = model.updateElement(withModule, 'EL-3', { kind: 'ui' });
  expect(ui.elements[2]!.operations ?? []).toEqual([]);
  expect(model.indexOf(ui).elements.get(id)!.parent).toBe('EL-3');
  const external = model.updateElement(withModule, 'EL-3', { kind: 'external' });
  expect(model.indexOf(external).elements.get(id)).not.toHaveProperty('parent');
  expectValid(external);
});

test('an element only lies where it can', () => {
  expect(model.addElement(example, 'entity', 'EL-3')[0].elements.at(-1)).not.toHaveProperty('parent');
  const moved = model.updateElement(example, 'EL-5', { parent: 'EL-2' });
  expect(moved.elements[4]).not.toHaveProperty('parent');
});

test('an operation keeps its ID when it moves to a module', () => {
  const [design, id] = model.addElement(example, 'module', 'EL-3');
  const moved = model.moveOperation(design, 'OP-3.2', id);
  expect(model.indexOf(moved).operations.get('OP-3.2')!.owner.id).toBe(id);
  expect(moved.elements[2]!.operations).toHaveLength(2);
  expectValid(moved);
});

test('a field knows the operations that use it', () => {
  const uses = model.fieldUses(example);
  expect(uses.get('F-5.3')!.map(({ id }) => id)).toEqual(['OP-3.1', 'OP-3.2']);
  expect(uses.get('F-6.1')!.map(({ id }) => id)).toEqual(['OP-3.2', 'OP-3.3']);
});

test('only references keep a cardinality', () => {
  const at = example.relations.findIndex(({ id }) => id === 'REL-7');
  const design = model.updateRelation(example, 'REL-7', { kind: 'uses' });
  expect(design.relations[at]).not.toHaveProperty('cardinality');
  expectValid(design);
});

test('an element cannot relate to itself', () => {
  expect(model.addRelation(example, 'EL-1', 'EL-1')).toBeUndefined();
});

test('moving changes one view only', () => {
  const [design, view] = model.addView(example);
  const shown = model.placeInView(design, view, new Map([['EL-1', { x: 0, y: 0 }]]));
  const moved = model.placeInView(shown, view, new Map([['EL-1', { x: 10.4, y: 20 }]]));
  expect(moved.views[2]!.nodes).toEqual([{ element: 'EL-1', x: 10, y: 20 }]);
  expect(moved.views[0]).toEqual(example.views[0]);
  expectValid(moved);
});

test('the arrangement of a level is kept once', () => {
  const positions = new Map([['SYSTEM', { x: 1, y: 2 }]]);
  const once = model.arrangeScope(example, 'CONTEXT', positions);
  const twice = model.arrangeScope(once, 'CONTEXT', new Map([['SYSTEM', { x: 3, y: 4 }]]));
  expect(twice.views).toHaveLength(3);
  expect(twice.views[2]).toEqual({ id: 'VIEW-3', name: '', scope: 'CONTEXT', nodes: [{ element: 'SYSTEM', x: 3, y: 4 }] });
  expectValid(twice);
});
