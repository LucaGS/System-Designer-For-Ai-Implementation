import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { expect, test } from 'vitest';
import { checkDesign, inOrder } from './check';
import { exportFiles, releaseTasks, slug } from './export';
import * as model from './model';
import type { Design } from './model';

const folder = new URL('../../../docs/beispiel-link-sammlung/', import.meta.url);
const example: Design = JSON.parse(readFileSync(new URL('design.json', folder), 'utf8'));
const texts = (design: Design, severity: 'error' | 'warning') =>
  checkDesign(design).filter((finding) => finding.severity === severity).map(({ text }) => text);
const contentOf = (design: Design, path: string) => exportFiles(design).find((file) => file.path === path)!.content;

// `UPDATE_EXPORT=1 npx vitest run export` writes the example again after a change of the format.
test('the example in the docs is what the export creates', () => {
  const target = new URL('export/', folder);
  const files = exportFiles(example);
  if (process.env.UPDATE_EXPORT) {
    rmSync(target, { recursive: true, force: true });
    for (const { path, content } of files) {
      const url = new URL(path, target);
      mkdirSync(dirname(url.pathname), { recursive: true });
      writeFileSync(url, content);
    }
  }
  const existing = readdirSync(target, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile());
  expect(existing).toHaveLength(files.length);
  for (const { path, content } of files) expect(readFileSync(new URL(path, target), 'utf8'), path).toBe(content);
});

test('tasks from the app do not point to files that only the download has', () => {
  const files = exportFiles(example, true);
  expect(files.map(({ path }) => path)).toEqual(['CLAUDE.md', 'docs/entwurf.md', 'docs/entscheidungen.md']);
  expect(files[0]!.content).not.toContain('prompts/');
  for (const { text } of releaseTasks(example)) expect(text).not.toContain('## Vorher lesen');
});

test('the example can be exported without findings', () => {
  expect(checkDesign(example)).toEqual([]);
});

test('every rule finds what it is for', () => {
  const change = (edit: (design: Design) => void) => {
    const design = structuredClone(example);
    edit(design);
    return texts(design, 'error').join('\n');
  };
  expect(change((d) => (d.elements[1]!.id = 'EL-1'))).toContain('EL-1 ist doppelt vergeben');
  expect(change((d) => (d.elements[1]!.satisfies = ['REQ-9']))).toContain('EL-2 verweist auf REQ-9');
  expect(change((d) => (d.requirements[0]!.criteria = []))).toContain('REQ-1 hat kein Kriterium');
  expect(change((d) => (d.tasks[0]!.criteria = ['AC-1.1']))).toContain('AC-1.2 wird von keiner Aufgabe');
  expect(change((d) => (d.tasks[2]!.builds = []))).toContain('Weboberfläche');
  expect(change((d) => (d.tasks[0]!.dependsOn = ['TASK-3']))).toContain('im Kreis');
  expect(change((d) => delete d.questions[0]!.answer)).toContain('Q-1 ist offen');
  expect(change((d) => (d.decisions[0]!.reason = ' '))).toContain('DEC-1 hat keine Begründung');
  expect(change((d) => (d.tasks = []))).toContain('noch keine Aufgabe');
});

test('warnings do not block', () => {
  const design = structuredClone(example);
  design.elements[1]!.satisfies = [];
  design.decisions[0]!.alternatives = [];
  design.questions[0] = { id: 'Q-1', question: 'Und?', blocking: false };
  expect(texts(design, 'error')).toEqual([]);
  expect(texts(design, 'warning')).toHaveLength(3);
});

test('imported parts need no task, and an existing CLAUDE.md is left alone', () => {
  const design = structuredClone(example);
  design.project.repository = { url: 'https://github.com/octo/demo', commit: 'a'.repeat(40) };
  design.elements[1]!.origin = { files: ['web/index.html'] };
  design.tasks[2]!.builds = [];
  expect(texts(design, 'error')).toEqual([]);
  expect(exportFiles(design)[0]!.path).toBe('.claude/rules/entwurf.md');

  design.tasks[2]!.builds = ['EL-2'];
  const task = contentOf(design, 'prompts/03-weboberflaeche-bauen.md');
  expect(task).toContain('Diese Aufgabe erweitert EL-2 Weboberfläche');
  expect(task).toContain('Im Code gibt es schon EL-2');
});

test('modules belong to the task of their service', () => {
  let [design, id] = model.addElement(example, 'module', 'EL-3');
  design = model.updateElement(design, id, { name: 'Suche' });
  expect(checkDesign(design)).toEqual([]);
  expect(contentOf(design, 'prompts/01-links-speichern-und-auflisten.md')).toContain(`EL-5, ${id}\n`);
});

test('tasks are ordered by what they depend on', () => {
  const design = { ...example, tasks: example.tasks.toReversed() };
  expect(inOrder(design)).toEqual({ ordered: ['TASK-1', 'TASK-2', 'TASK-3'], waiting: [] });
});

test('text cannot break tables, diagrams or file names', () => {
  let design = model.updateField(example, 'F-6.1', { rule: 'a | b\nc', type: "enum('a', 'b')" });
  design = model.updateElement(design, 'EL-2', { name: 'Die "Seite"' });
  const text = contentOf(design, 'docs/entwurf.md');
  expect(text).toContain('| a \\| b c |');
  expect(text).toContain('EL-2["Die #quot;Seite#quot;"]');
  expect(slug('../Über: Größe & Maß?')).toBe('ueber-groesse-mass');
});

test('texts with several lines stay in their list and code blocks end', () => {
  const design = structuredClone(example);
  design.project.nonGoals = ['Konten. Alles ist öffentlich', 'Tags'];
  design.tasks[0]!.constraints = [{ text: 'Beispiel:\n```\na\n```', source: 'EL-3' }];
  const task = contentOf(design, 'prompts/01-links-speichern-und-auflisten.md');
  expect(task).toContain('- Beispiel:\n  ```\n  a\n  ```\n  (EL-3)\n');
  expect(contentOf(design, 'docs/entwurf.md')).toContain('**Nicht enthalten:**\n  - Konten. Alles ist öffentlich\n  - Tags\n');
});

test('a module with a task of its own does not belong to the task of its part', () => {
  let [design, id] = model.addElement(example, 'module', 'EL-3');
  design = model.updateElement(design, id, { name: 'Suche' });
  design = model.updateTask(design, 'TASK-2', { builds: [...design.tasks[1]!.builds, id] });
  expect(releaseTasks(design)[0]!.text).not.toContain(`### ${id}`);
  expect(releaseTasks(design)[1]!.text).toContain(`### ${id}`);
});

test('a task gets what tasks before it built in a neighbour, but not what comes later', () => {
  let [design, id] = model.addElement(example, 'module', 'EL-3');
  design = model.updateElement(design, id, { name: 'Suche' });
  const tasks = design.tasks.map((task) => (task.id === 'TASK-2' ? { ...task, builds: [...task.builds, id] } : task));
  const texts = releaseTasks({ ...design, tasks }).map((task) => task.text);
  expect(texts.map((text) => text.includes(`### ${id}`))).toEqual([false, true, true]);
  expect(contentOf({ ...design, tasks }, 'prompts/03-weboberflaeche-bauen.md')).toContain(`EL-3, ${id}`);
});

test('existing data next to a task stays out unless its fields are used', () => {
  const design = structuredClone(example);
  expect(releaseTasks(design)[1]!.text).toContain('### EL-5');
  for (const element of design.elements) if (element.kind === 'entity') element.origin = { files: ['schema.sql'] };
  const [first] = releaseTasks({ ...design, tasks: [{ ...design.tasks[0]!, builds: ['EL-6'] }] });
  expect(first!.text).not.toContain('### EL-5');
  expect(first!.text).toContain('### EL-6');
});

test('a constraint names the file of the rule it follows from', () => {
  const design = structuredClone(example);
  design.rules = [{ id: 'RULE-1', file: 'stil.md', content: 'Kurz.' }];
  design.tasks[0]!.constraints = [{ text: 'Kurze Namen', source: 'RULE-1' }];
  expect(releaseTasks(design)[0]!.text).toContain('- Kurze Namen (.claude/rules/stil.md).');
});

test('own rules go out unchanged and cannot leave their folder', () => {
  const rules = ['clean-code.md', 'Clean-Code.md', '../../entwurf.md'].map((file, index) => ({
    id: `RULE-${index + 1}`,
    file,
    content: `---\npaths: "*.ts"\n---\n${index}`,
  }));
  const files = exportFiles({ ...example, rules }).filter(({ path }) => path.startsWith('.claude/'));
  expect(files.map(({ path }) => path)).toEqual([
    '.claude/rules/clean-code.md',
    '.claude/rules/Clean-Code-rule-2.md',
    '.claude/rules/entwurf-regeln.md',
  ]);
  expect(files[1]!.content).toBe(rules[1]!.content);
});

test('a released task holds everything it refers to', () => {
  const [first] = releaseTasks(example);
  expect(first!.id).toBe('TASK-1');
  expect(first!.criteria.map(({ id }) => id)).toEqual(['AC-1.1', 'AC-1.2', 'AC-1.3']);
  for (const part of ['# Links speichern', '### EL-3 API-Server', '### EL-5 Link', '## DEC-1']) expect(first!.text).toContain(part);
});

test('the fingerprint of a task changes only with what concerns it', () => {
  const prints = (design: Design) => releaseTasks(design).map((task) => task.fingerprint);
  const before = prints(example);
  expect(new Set(before).size).toBe(before.length);
  // The database returns the keys of objects in another order.
  const reordered = JSON.parse(JSON.stringify(example), (_, value) =>
    value && typeof value === 'object' && !Array.isArray(value) ? Object.fromEntries(Object.entries(value).reverse()) : value,
  );
  expect(prints(reordered)).toEqual(before);
  expect(prints(model.updateProject(example, { audience: 'Andere' }))).toEqual(before);
  // Only the web page belongs to the last task alone.
  const page = prints(model.updateElement(example, 'EL-2', { description: 'Zwei Seiten' }));
  expect(page.map((print, index) => print !== before[index])).toEqual([false, false, true]);
  // The rule of a field also concerns tasks whose operations take it.
  expect(prints(model.updateField(example, 'F-6.1', { rule: 'frei' }))[1]).not.toBe(before[1]);
});
