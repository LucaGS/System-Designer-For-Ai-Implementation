import { afterEach, beforeEach, expect, test, vi, type MockInstance } from 'vitest';
import { ApiError, api, type Access } from './api';
import { emptyDesign, updateProject } from './model';
import { DesignStore } from './store.svelte';

const start = emptyDesign('Neu');
const named = (name: string) => updateProject(start, { name });
let update: MockInstance<typeof api.update>;

function open(access: Access = 'owner') {
  return new DesignStore({ id: 'a', version: 1, document: start, access });
}

beforeEach(() => {
  vi.useFakeTimers();
  let version = 1;
  update = vi.spyOn(api, 'update').mockImplementation(async () => ({ version: ++version }));
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

test('typing is one undo step', () => {
  const store = open();
  store.change(named('A'), 'name');
  store.change(named('AB'), 'name');
  store.undo();
  expect(store.design).toBe(start);
  store.redo();
  expect(store.design.project.name).toBe('AB');
});

test('changes in quick succession are saved once', async () => {
  const store = open();
  store.change(named('A'));
  store.change(named('B'));
  expect(store.saveState).toBe('pending');
  await vi.runAllTimersAsync();
  expect(update).toHaveBeenCalledExactlyOnceWith('a', 1, named('B'));
  expect(store.saveState).toBe('saved');
});

test('a change during saving is saved afterwards with the new version', async () => {
  const store = open();
  store.change(named('A'));
  const flushed = store.flush();
  store.change(named('B'));
  await flushed;
  await vi.runAllTimersAsync();
  expect(update.mock.calls.map(([, version]) => version)).toEqual([1, 2]);
  expect(update).toHaveBeenLastCalledWith('a', 2, named('B'));
});

test('saving is retried when the server cannot be reached', async () => {
  update.mockRejectedValueOnce(new ApiError('offline', 'nicht erreichbar'));
  const store = open();
  store.change(named('A'));
  await vi.advanceTimersByTimeAsync(1000);
  expect(store.saveState).toBe('failed');
  await vi.runAllTimersAsync();
  expect(store.saveState).toBe('saved');
});

test('a conflict stops saving until this window overwrites', async () => {
  update.mockRejectedValueOnce(new ApiError('conflict', 'geändert'));
  vi.spyOn(api, 'read').mockResolvedValue({ id: 'a', version: 7, document: start, access: 'owner' });
  const store = open();
  store.change(named('A'));
  await vi.runAllTimersAsync();
  store.change(named('B'));
  await vi.runAllTimersAsync();
  expect(update).toHaveBeenCalledTimes(1);
  expect(store.saveState).toBe('conflict');

  await store.overwrite();
  expect(update).toHaveBeenLastCalledWith('a', 7, named('B'));
  expect(store.saveState).toBe('saved');
});

test('a design that may only be read does not change', async () => {
  const store = open('viewer');
  store.change(named('A'));
  await vi.runAllTimersAsync();
  expect(store.design).toBe(start);
  expect(update).not.toHaveBeenCalled();
});

test('saving stops when access was taken away', async () => {
  update.mockRejectedValue(new ApiError('forbidden', 'Dafür fehlt dir die Berechtigung.'));
  const store = open();
  store.change(named('A'));
  await vi.runAllTimersAsync();
  store.change(named('B'));
  await vi.runAllTimersAsync();
  expect(store.saveState).toBe('no-access');
  expect(update).toHaveBeenCalledTimes(1);
});
