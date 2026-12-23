import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { SYSTEM, addElement, emptyDesign } from './model';
import { search } from './search';

const example = JSON.parse(
  readFileSync(new URL('../../../docs/beispiel-link-sammlung/design.json', import.meta.url), 'utf8'),
);

test('finds elements, their parts and the plan', () => {
  const ids = (text: string) => search(example, text).hits.map(({ id }) => id);
  expect(ids('api-server')).toEqual(['EL-3']);
  expect(ids('req-1')[0]).toBe('REQ-1');
  expect(ids('suche tags')).toContain('TASK-2');
  expect(ids('  ')).toEqual([]);
  expect(ids('gibt es nicht')).toEqual([]);
});

test('says where a hit is', () => {
  const field = search(example, 'url').hits.find(({ note }) => note.startsWith('Feld'));
  expect(field?.note).toMatch(/^Feld in ./);
});

test('puts exact names first and counts what it leaves out', () => {
  let design = emptyDesign('Shop');
  for (let i = 0; i < 40; i++) [design] = addElement(design, 'service', SYSTEM);
  design = { ...design, elements: design.elements.map((element, i) => ({ ...element, name: i === 39 ? 'order' : `order ${i}` })) };
  const { hits, more } = search(design, 'Order');
  expect(hits[0]?.name).toBe('order');
  expect(hits).toHaveLength(30);
  expect(more).toBe(10);
});
