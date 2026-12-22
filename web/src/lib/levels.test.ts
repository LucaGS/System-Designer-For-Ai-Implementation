import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { CONTEXT, addableKinds, canOpen, levelOf, pathTo, placeExists, sceneAt, type Placed } from './levels';
import { SYSTEM, addElement, addRelation, addView, emptyDesign, moveOperation, placeInView, type Design } from './model';

const example: Design = JSON.parse(
  readFileSync(new URL('../../../docs/beispiel-link-sammlung/design.json', import.meta.url), 'utf8'),
);
const ids = (cards: Placed[]) => cards.map(({ id }) => id);

function overlaps(cards: Placed[]) {
  return cards.flatMap((a, i) =>
    cards
      .slice(i + 1)
      .filter((b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height)
      .map((b) => `${a.id} ${b.id}`),
  );
}

test('every level of the example shows its part', () => {
  expect(ids(sceneAt(example, CONTEXT).inside)).toEqual(['EL-1', SYSTEM]);

  const system = sceneAt(example, SYSTEM);
  expect(ids(system.inside)).toEqual(['EL-2', 'EL-3', 'EL-4']);
  expect(ids(system.around)).toEqual(['EL-1']);

  const service = sceneAt(example, 'EL-3');
  expect(ids(service.inside).sort()).toEqual(['OP-3.1', 'OP-3.2', 'OP-3.3']);
  expect(ids(service.around)).toEqual(['EL-2', 'EL-4']);
  const [caller, store] = service.around;
  expect(caller!.x).toBeLessThan(service.frame!.x);
  expect(store!.x).toBeGreaterThan(service.frame!.x + service.frame!.width);

  expect(ids(sceneAt(example, 'EL-4').inside)).toEqual(['EL-5', 'EL-6']);
});

test('places know their level and the way to them', () => {
  expect([CONTEXT, SYSTEM, 'EL-3', 'OP-3.1', 'EL-5'].map((place) => levelOf(example, place))).toEqual([1, 2, 3, 4, 4]);
  expect(pathTo(example, 'OP-3.1')).toEqual([CONTEXT, SYSTEM, 'EL-3', 'OP-3.1']);
  expect(pathTo(example, 'EL-5')).toEqual([CONTEXT, SYSTEM, 'EL-4', 'EL-5']);
  expect(['EL-1', 'EL-99', 'OP-3.9', 'VIEW-1', ''].filter((place) => placeExists(example, place))).toEqual([]);
});

test('a neighbour of a module is what lies next to it, not what contains it', () => {
  let [design, search] = addElement(example, 'module', 'EL-3');
  let tags: string;
  [design, tags] = addElement(design, 'module', 'EL-3');
  [design] = addRelation(design, search, tags)!;
  [design] = addRelation(design, search, 'EL-5')!;
  design = moveOperation(design, 'OP-3.2', search);
  const scene = sceneAt(design, search);
  expect(ids(scene.inside)).toEqual(['OP-3.2']);
  expect(ids(scene.around)).toEqual([tags, 'EL-4']);
  expect(pathTo(design, 'OP-3.2')).toEqual([CONTEXT, SYSTEM, 'EL-3', search, 'OP-3.2']);
});

test('only what has an inside can be opened', () => {
  const [design, page] = addElement(example, 'module', 'EL-2');
  expect(['EL-1', 'EL-2', 'EL-5', 'OP-3.1', page].filter((id) => canOpen(design, id))).toEqual(['EL-2', 'EL-5', 'OP-3.1']);
  expect(addableKinds(design, 'EL-3')).toEqual(['module', 'operation']);
  expect(addableKinds(design, 'EL-2')).toEqual(['module']);
  expect(addableKinds(design, 'EL-4')).toEqual(['entity']);
});

test('cards do not cover each other, whether arranged or not', () => {
  let design = emptyDesign('Groß');
  for (const kind of ['ui', 'service', 'datastore', 'external', 'actor'] as const) {
    for (let i = 0; i < 9; i++) [design] = addElement(design, kind);
  }
  for (const place of [CONTEXT, SYSTEM]) {
    const { inside, around } = sceneAt(design, place);
    expect(overlaps([...inside, ...around])).toEqual([]);
  }
  // A new element goes below those that have been arranged.
  const [added] = addElement(example, 'service');
  expect(overlaps(sceneAt(added, SYSTEM).inside)).toEqual([]);
});

test('a free view shows exactly what was put into it', () => {
  const [design, view] = addView(example);
  const filled = placeInView(design, view, new Map([['EL-6', { x: 5, y: 6 }], ['EL-3', { x: 400, y: 0 }]]));
  const scene = sceneAt(filled, view);
  expect(scene.inside.map(({ id, x, y }) => [id, x, y])).toEqual([['EL-6', 5, 6], ['EL-3', 400, 0]]);
  expect(scene).not.toHaveProperty('frame');
});
