import { readFileSync } from 'node:fs';
import Ajv from 'ajv/dist/2020';
import { expect, test } from 'vitest';
import { emptyDesign } from './model';
import * as rules from './rules';

const schema = JSON.parse(readFileSync(new URL('../../../schema/design.schema.json', import.meta.url), 'utf8'));
const matchesSchema = new Ajv().compile(schema);
const add = (...files: [string, string][]) =>
  rules.importRules(emptyDesign('Neu'), files.map(([file, content]) => ({ file, content })));

test('the limits are the ones of the schema', () => {
  const { maxItems, items } = schema.properties.rules;
  expect([maxItems, items.properties.content.maxLength]).toEqual([rules.MAX_RULES, rules.MAX_RULE_LENGTH]);
});

test.each([
  ['clean-code.md', 'clean-code.md'],
  ['Clean Code (v2).MD', 'Clean-Code-v2.md'],
  ['Pru\u0308fung.markdown', 'Pr\u00fcfung.md'],
  ['../../CLAUDE.md', 'CLAUDE.md'],
  ['Entwurf.md', 'entwurf-regeln.md'],
  [`${'a'.repeat(300)}.md`, `${'a'.repeat(97)}.md`],
  ['???.md', ''],
])('%s becomes %s', (name, expected) => {
  expect(rules.cleanFileName(name)).toBe(expected);
  if (!expected) return;
  matchesSchema(add([name, 'Text']).design);
  expect(matchesSchema.errors).toBeNull();
});

test('importing a file again replaces the text and keeps the ID', () => {
  const first = add(['design.md', 'Blau'], ['code.md', 'Kurz']);
  const again = rules.importRules(first.design, [
    { file: 'Design.md', content: 'Rot' },
    { file: 'code.md', content: 'Kurz' },
  ]);
  expect(again.design.rules).toEqual([
    { id: 'RULE-1', file: 'design.md', content: 'Rot' },
    { id: 'RULE-2', file: 'code.md', content: 'Kurz' },
  ]);
  expect([again.added, again.replaced, again.unchanged]).toEqual([[], ['design.md'], ['code.md']]);
});

test('unusable files are reported and the others are still imported', () => {
  const result = add(
    ['leer.md', ' \n'],
    ['bild.md', 'PNG\0'],
    ['lang.md', 'x'.repeat(rules.MAX_RULE_LENGTH + 1)],
    ['gut.md', 'Text'],
  );
  expect(result.added).toEqual(['gut.md']);
  expect(result.errors).toHaveLength(3);
});

test('no more rules than allowed', () => {
  const files = Array.from({ length: rules.MAX_RULES + 1 }, (_, i): [string, string] => [`r${i}.md`, 'Text']);
  const result = add(...files);
  expect(result.design.rules).toHaveLength(rules.MAX_RULES);
  expect(result.errors).toHaveLength(1);
});

test('a name can only be used once, and a deleted ID does not come back', () => {
  const { design } = add(['a.md', 'A'], ['b.md', 'B']);
  expect(rules.renameRule(design, 'RULE-2', 'A')).toBeUndefined();
  expect(rules.renameRule(design, 'RULE-2', 'c')?.rules?.[1]?.file).toBe('c.md');
  const next = rules.importRules(rules.removeRule(design, 'RULE-2'), [{ file: 'b.md', content: 'B' }]);
  expect(next.design.rules?.map(({ id }) => id)).toEqual(['RULE-1', 'RULE-3']);
});

test('files are read unchanged, and other encodings are refused', async () => {
  const text = '---\r\npaths: "src/**"\r\n---\r\n# Größe\n';
  expect(await rules.readMarkdown(new File([text], 'a.md'))).toEqual({ file: 'a.md', content: text });
  await expect(rules.readMarkdown(new File([new Uint8Array([0x47, 0x72, 0xf6])], 'a.md'))).rejects.toThrow('UTF-8');
  await expect(rules.readMarkdown(new File(['x'], 'a.pdf'))).rejects.toThrow('keine .md-Datei');
});

test('recognizes rules for some files only', () => {
  expect(rules.hasPaths('---\r\npaths:\r\n  - "src/**"\r\n---\r\nText')).toBe(true);
  expect(rules.hasPaths('---\ntitle: x\n---\npaths: y')).toBe(false);
  expect(rules.hasPaths('# Titel')).toBe(false);
});
