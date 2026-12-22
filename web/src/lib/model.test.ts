import { readFileSync } from 'node:fs';
import Ajv from 'ajv/dist/2020';
import { describe, expect, test } from 'vitest';
import * as model from './model';
import type { Design } from './model';

const read = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
const matchesSchema = new Ajv().compile(read('../../../schema/design.schema.json'));
const example: Design = read('../../../docs/beispiel-link-sammlung/design.json');
const origin = { x: 0, y: 0 };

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
  for (const kind of model.ELEMENT_KINDS) {
    [design] = model.addElement(design, 'VIEW-1', kind, { x: 1.4, y: 2.6 });
  }
  for (const from of design.elements) {
    for (const to of design.elements) {
      design = model.addRelation(design, from.id, to.id)?.[0] ?? design;
    }
  }
  expect(design.relations).toHaveLength(30);
  expectValid(design);
});

test('a deleted ID is not used again', () => {
  const [first, id] = model.addElement(model.emptyDesign('Neu'), 'VIEW-1', 'ui', origin);
  const [, next] = model.addElement(model.removeItems(first, [id]), 'VIEW-1', 'ui', origin);
  expect([id, next]).toEqual(['EL-1', 'EL-2']);
});

describe('deleting an element', () => {
  const design = model.removeItems(example, ['EL-4']);

  test('removes everything that points to it', () => {
    expect(design.relations.map((relation) => relation.id)).toEqual(['REL-1', 'REL-2', 'REL-7']);
    expect(design.views[0]!.nodes.map((node) => node.element)).toEqual(['EL-1', 'EL-2', 'EL-3']);
    expect(design.decisions[0]!.affects).toEqual([]);
    expect(design.tasks[0]!.builds).toEqual(['EL-3', 'EL-5']);
    expectValid(design);
  });

  test('leaves the old design untouched', () => {
    expect(example.elements).toHaveLength(6);
  });
});

test('changing the kind drops details that no longer apply', () => {
  const design = model.updateElement(example, 'EL-3', { kind: 'ui' });
  expect(design.elements[2]).not.toHaveProperty('operations');
  expectValid(design);
});

test('only references keep a cardinality', () => {
  const design = model.updateRelation(example, 'REL-7', { kind: 'uses' });
  expect(design.relations[6]).not.toHaveProperty('cardinality');
  expectValid(design);
});

test('an element cannot relate to itself', () => {
  expect(model.addRelation(example, 'EL-1', 'EL-1')).toBeUndefined();
});

test('moving changes one view only', () => {
  const [design, view] = model.addView(example);
  const shown = model.showInView(design, view, 'EL-1', origin);
  const moved = model.moveElements(shown, view, new Map([['EL-1', { x: 10, y: 20 }]]));
  expect(moved.views[2]!.nodes).toEqual([{ element: 'EL-1', x: 10, y: 20 }]);
  expect(moved.views[0]).toEqual(example.views[0]);
  expectValid(moved);
});
