import { expect, test } from 'vitest';
import { toEdges, toNodes } from './flow';
import { CONTEXT, sceneAt } from './levels';
import { SYSTEM, addElement, addRelation, addView, emptyDesign, placeInView, updateElement, type Design } from './model';

const VIEW = 'VIEW-1';

function twoServices() {
  let [design] = addView(emptyDesign('Neu'));
  [design] = addElement(design, 'service');
  [design] = addElement(design, 'service');
  [design] = addRelation(design, 'EL-1', 'EL-2')!;
  [design] = addRelation(design, 'EL-2', 'EL-1')!;
  return placeInView(design, VIEW, new Map([['EL-1', { x: 0, y: 0 }], ['EL-2', { x: 400, y: 0 }]]));
}

const edges = (design: Design, place: string) => toEdges(design, sceneAt(design, place), []);
const lines = (design: Design, place: string) =>
  edges(design, place).map(({ source, target, label, class: style }) => [source, target, label, style]);

test('only changed nodes are replaced', () => {
  const design = twoServices();
  const before = toNodes(sceneAt(design, VIEW), []);
  const after = toNodes(sceneAt(updateElement(design, 'EL-2', { name: 'Neu' }), VIEW), before);
  expect(after[0]).toBe(before[0]);
  expect(after[1]).not.toBe(before[1]);
});

test('lines between the same elements do not cover each other', () => {
  expect(edges(twoServices(), VIEW).map((edge) => [edge.sourceHandle, edge.targetHandle])).toEqual([
    ['right', 'left'],
    ['bottom', 'bottom'],
  ]);
});

test('lines follow when an element moves to the other side', () => {
  const design = twoServices();
  const moved = placeInView(design, VIEW, new Map([['EL-2', { x: 0, y: 300 }]]));
  const [edge] = toEdges(moved, sceneAt(moved, VIEW), edges(design, VIEW));
  expect([edge?.sourceHandle, edge?.targetHandle]).toEqual(['bottom', 'top']);
});

test('relations from deeper levels are summed up', () => {
  let design = emptyDesign('Neu');
  const add = (...args: [Parameters<typeof addElement>[1], string?]) => {
    let id: string;
    [design, id] = addElement(design, ...args);
    return id;
  };
  const relate = (from: string, to: string) => ([design] = addRelation(design, from, to)!);
  const user = add('actor');
  const service = add('service');
  const search = add('module', service);
  const store = add('datastore');
  const link = add('entity', store);
  const tag = add('entity', store);
  const mail = add('external');
  relate(user, SYSTEM);
  relate(user, service);
  relate(search, link);
  relate(search, tag);
  relate(search, mail);
  relate(link, tag);

  // The user's relation to the service says nothing new on the upper level.
  expect(lines(design, CONTEXT)).toEqual([
    [user, SYSTEM, 'benutzt', undefined],
    [SYSTEM, mail, 'ruft auf', 'derived'],
  ]);
  expect(lines(design, SYSTEM)).toEqual([
    [user, SYSTEM, 'benutzt', undefined],
    [user, service, 'benutzt', undefined],
    [service, store, '2 Beziehungen', 'derived'],
    [service, mail, 'ruft auf', 'derived'],
  ]);
  expect(lines(design, service)).toEqual([
    [user, service, 'benutzt', undefined],
    [search, mail, 'ruft auf', undefined],
    [search, store, '2 Beziehungen', 'derived'],
  ]);
  expect(lines(design, store)).toEqual([
    [link, tag, 'verweist auf', undefined],
    [service, link, 'liest', 'derived'],
    [service, tag, 'liest', 'derived'],
  ]);
});
