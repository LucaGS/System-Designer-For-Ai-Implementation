import { expect, test } from 'vitest';
import { toEdges, toNodes } from './flow';
import { addElement, addRelation, emptyDesign, moveElements, updateElement } from './model';

function twoServices() {
  let [design] = addElement(emptyDesign('Neu'), 'VIEW-1', 'service', { x: 0, y: 0 });
  [design] = addElement(design, 'VIEW-1', 'service', { x: 400, y: 0 });
  [design] = addRelation(design, 'EL-1', 'EL-2')!;
  [design] = addRelation(design, 'EL-2', 'EL-1')!;
  return design;
}

test('only changed nodes are replaced', () => {
  const design = twoServices();
  const before = toNodes(design, design.views[0]!, []);
  const renamed = updateElement(design, 'EL-2', { name: 'Neu' });
  const after = toNodes(renamed, renamed.views[0]!, before);
  expect(after[0]).toBe(before[0]);
  expect(after[1]).not.toBe(before[1]);
});

test('lines between the same elements do not cover each other', () => {
  const design = twoServices();
  const sides = toEdges(design, design.views[0]!, []).map((edge) => [edge.sourceHandle, edge.targetHandle]);
  expect(sides).toEqual([
    ['right', 'left'],
    ['bottom', 'bottom'],
  ]);
});

test('lines follow when an element moves to the other side', () => {
  const design = twoServices();
  const moved = moveElements(design, 'VIEW-1', new Map([['EL-2', { x: 0, y: 300 }]]));
  const [edge] = toEdges(moved, moved.views[0]!, toEdges(design, design.views[0]!, []));
  expect([edge?.sourceHandle, edge?.targetHandle]).toEqual(['bottom', 'top']);
});
