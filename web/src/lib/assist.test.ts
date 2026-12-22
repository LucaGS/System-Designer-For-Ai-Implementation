import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { readEvents } from './api';
import { applyProposal, type Proposal } from './assist.svelte';
import { differences } from './diff';
import { addElement, removeItems, updateElement, updateProject, type Design } from './model';
import { callTool } from './tools';

const example: Design = JSON.parse(
  readFileSync(new URL('../../../docs/beispiel-link-sammlung/design.json', import.meta.url), 'utf8'),
);
const calls = [
  { name: 'save_elements', args: { items: [{ kind: 'external', name: 'Mailversand' }] } },
  { name: 'save_relations', args: { items: [{ from: 'EL-3', to: 'EL-7' }] } },
];
const design = calls.reduce((result, { name, args }) => callTool(result, name, args).design, example);
const proposal: Proposal = { base: example, design, calls, differences: [], state: 'open' };

test('a proposal fits a design that was edited in the meantime', () => {
  expect(applyProposal(example, proposal)).toBe(design);
  const edited = updateProject(example, { name: 'Neu' });
  const applied = applyProposal(edited, proposal)!;
  expect(applied.project.name).toBe('Neu');
  expect(applied.elements.at(-1)).toMatchObject({ id: 'EL-7', name: 'Mailversand' });
});

test('a proposal is not applied to the wrong element', () => {
  expect(applyProposal(addElement(example, 'ui')[0], proposal)).toBeUndefined();
  expect(applyProposal(removeItems(example, ['EL-3']), proposal)).toBeUndefined();
});

test('differences name what was added, changed and removed', () => {
  let after = updateElement(design, 'EL-2', { name: 'App', description: '' });
  after = removeItems(after, ['REL-1']);
  expect(differences(example, after)).toEqual([
    {
      type: 'changed',
      id: 'EL-2',
      title: 'Oberfläche App',
      details: ['Name: Weboberfläche → App', 'Beschreibung: Eine Seite mit Formular, Suchfeld, Tag-Auswahl und Liste. → leer'],
    },
    { type: 'added', id: 'EL-7', title: 'Fremdsystem Mailversand', details: [] },
    { type: 'added', id: 'REL-8', title: 'API-Server ruft auf Mailversand', details: [] },
    { type: 'removed', id: 'REL-1', title: 'Nutzer bedient Weboberfläche', details: [] },
  ]);
  expect(differences(example, example)).toEqual([]);
});

test('events are read even when they arrive in pieces', async () => {
  const text = ': ping\n\nevent: step\ndata: "Prüfen"\n\nevent: answer\ndata: {"reply":"Ü"}\n\n';
  const bytes = new TextEncoder().encode(text);
  const body = new ReadableStream<Uint8Array>({
    start(controller) {
      for (const byte of bytes) controller.enqueue(new Uint8Array([byte]));
      controller.close();
    },
  });
  const events = [];
  for await (const event of readEvents(body)) events.push(event);
  expect(events).toEqual([
    { event: 'step', data: 'Prüfen' },
    { event: 'answer', data: { reply: 'Ü' } },
  ]);
});
