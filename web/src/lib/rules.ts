// The user's own rules: Markdown files that the AI follows and that end up in .claude/rules of the export.

import { nextId, type Design, type Rule } from './model';

export const MAX_RULES = 50;
export const MAX_RULE_LENGTH = 60_000;
/** Claude Code loads rules completely. Above this many lines Anthropic expects them to be followed less well. */
export const LONG_RULE_LINES = 200;

/** The export writes its own overview to this file. */
const RESERVED = 'entwurf.md';

export interface MarkdownFile {
  file: string;
  content: string;
}

export interface ImportResult {
  design: Design;
  added: string[];
  replaced: string[];
  /** Files that were already there with the same content. */
  unchanged: string[];
  errors: string[];
}

const sameFile = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Turns any name into one the schema accepts. Empty if nothing usable is left. */
export function cleanFileName(name: string): string {
  const stem = name
    // macOS stores umlauts in file names as two characters.
    .normalize('NFC')
    .trim()
    .replace(/\.(md|markdown)$/i, '')
    .replace(/[^\p{L}\p{N}_.-]+/gu, '-')
    .replace(/^[-.]+|[-.]+$/g, '');
  const short = [...stem].slice(0, 97).join('');
  if (!short) return '';
  return sameFile(`${short}.md`, RESERVED) ? 'entwurf-regeln.md' : `${short}.md`;
}

/** Reads a Markdown file and throws an error for the user if it is not one. */
export async function readMarkdown(file: File): Promise<MarkdownFile> {
  if (!/\.(md|markdown)$/i.test(file.name)) throw new Error(`„${file.name}“ ist keine .md-Datei.`);
  // A character takes at most four bytes, so larger files need not be read.
  if (file.size > MAX_RULE_LENGTH * 4) throw new Error(tooLong(file.name));
  let content: string;
  try {
    content = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
  } catch {
    throw new Error(`„${file.name}“ ist nicht lesbar. Speichere die Datei als UTF-8 und versuche es erneut.`);
  }
  return { file: file.name, content };
}

const tooLong = (name: string) =>
  `„${name}“ ist zu lang. Erlaubt sind ${MAX_RULE_LENGTH.toLocaleString('de')} Zeichen je Datei.`;

/** Adds files as rules. A file with a known name replaces the content of that rule, which keeps its ID. */
export function importRules(design: Design, files: MarkdownFile[]): ImportResult {
  const result: ImportResult = { design, added: [], replaced: [], unchanged: [], errors: [] };
  for (const { file: original, content } of files) {
    const file = cleanFileName(original);
    const rules = result.design.rules ?? [];
    const existing = rules.find((rule) => sameFile(rule.file, file));
    if (!file) result.errors.push(`„${original}“ hat keinen brauchbaren Dateinamen.`);
    else if (!content.trim()) result.errors.push(`„${original}“ ist leer.`);
    // The database cannot store this character, and it only appears in files that are not text.
    else if (content.includes('\0')) result.errors.push(`„${original}“ ist keine Textdatei.`);
    else if (content.length > MAX_RULE_LENGTH) result.errors.push(tooLong(original));
    else if (existing?.content === content) result.unchanged.push(existing.file);
    else if (existing) {
      result.design = updateRule(result.design, existing.id, content);
      result.replaced.push(existing.file);
    } else if (rules.length >= MAX_RULES) {
      result.errors.push(`„${original}“ passt nicht mehr dazu. Erlaubt sind ${MAX_RULES} Regeln je Entwurf.`);
    } else {
      const [id, counters] = nextId(result.design, 'RULE');
      result.design = { ...result.design, counters, rules: [...rules, { id, file, content }] };
      result.added.push(file);
    }
  }
  return result;
}

const change = (design: Design, id: string, patch: Partial<Rule>): Design => ({
  ...design,
  rules: design.rules?.map((rule) => (rule.id === id ? { ...rule, ...patch } : rule)),
});

export const updateRule = (design: Design, id: string, content: string) => change(design, id, { content });

/** Returns nothing if the name is unusable or belongs to another rule. */
export function renameRule(design: Design, id: string, name: string): Design | undefined {
  const file = cleanFileName(name);
  const taken = design.rules?.some((rule) => rule.id !== id && sameFile(rule.file, file));
  return file && !taken ? change(design, id, { file }) : undefined;
}

export const removeRule = (design: Design, id: string): Design => ({
  ...design,
  rules: design.rules?.filter((rule) => rule.id !== id),
});

/** Whether the rule only applies to some files, which Claude Code reads from `paths` in the frontmatter. */
export function hasPaths(content: string): boolean {
  const frontmatter = /^---[ \t]*\r?\n([\s\S]*?)\r?\n---[ \t]*(\r?\n|$)/.exec(content)?.[1];
  return frontmatter !== undefined && /^paths[ \t]*:/m.test(frontmatter);
}

export const lineCount = (content: string) => content.replace(/\r?\n$/, '').split('\n').length;
