import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import type { BuildTask, Tests } from './api';
import type { Design } from './model';
import { hasNext, marksOf } from './progress';

const design: Design = JSON.parse(
  readFileSync(new URL('../../../docs/beispiel-link-sammlung/design.json', import.meta.url), 'utf8'),
);
const passed: Tests = { passed: ['ok'], failed: [], skipped: [] };
const failed: Tests = { passed: ['ok'], failed: ['broken'], skipped: [] };
const skipped: Tests = { passed: [], failed: [], skipped: ['later'] };

const tasks = (status: BuildTask['status'], tests: (id: string) => Tests | null): BuildTask[] =>
  design.tasks.map((task) => ({
    id: task.id,
    title: task.title,
    status,
    waitsFor: [],
    fingerprint: '',
    builtFingerprint: '',
    summary: null,
    commit: null,
    updatedAt: null,
    criteria: task.criteria.map((id) => ({ id, text: id, evidence: null, tests: tests(id) })),
    questions: [],
  }));
const states = (list: BuildTask[]) => new Set([...marksOf(design, list).values()].map(({ state }) => state));

test('elements show how far the tasks that build them are', () => {
  expect(states(tasks('open', () => null))).toEqual(new Set());
  expect(states(tasks('working', () => null))).toEqual(new Set(['working']));
  expect(states(tasks('reported', () => null))).toEqual(new Set(['built']));
  expect(states(tasks('reported', () => skipped))).toEqual(new Set(['built']));
  expect(states(tasks('accepted', () => passed))).toEqual(new Set(['proven']));
});

test('a failed test marks the elements of its criterion and what contains them', () => {
  const id = design.tasks[0]!.criteria[0]!;
  const marks = marksOf(design, tasks('accepted', (criterion) => (criterion === id ? failed : passed)));
  const red = [...marks].filter(([, { state }]) => state === 'failed').map(([element]) => element);
  expect(red.length).toBeGreaterThan(0);
  expect(red.length).toBeLessThan(marks.size);
  for (const element of red) {
    expect(marks.get(element)!.text).toBe(`${id} fehlgeschlagen`);
    const parent = design.elements.find((item) => item.id === element)?.parent;
    if (parent) expect(red).toContain(parent);
  }
});

test('Claude Code has something to do unless every task is done, waits or asks', () => {
  const [first, second] = tasks('open', () => null) as [BuildTask, BuildTask];
  const waiting = { ...second, waitsFor: [first.id] };
  const question = { id: 'q', question: 'Welche Farbe?', answer: null };
  expect(hasNext([first, waiting])).toBe(true);
  expect(hasNext([{ ...first, status: 'reported' }, waiting])).toBe(false);
  expect(hasNext([{ ...first, status: 'working' }])).toBe(true);
  expect(hasNext([{ ...first, status: 'working', questions: [question] }, waiting])).toBe(false);
  expect(hasNext([{ ...first, questions: [{ ...question, answer: 'Blau' }] }])).toBe(true);
  expect(hasNext([])).toBe(false);
});
