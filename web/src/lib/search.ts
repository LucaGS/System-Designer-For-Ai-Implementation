// Finds things in a design by their name or ID.
import { KIND_NAMES, indexOf, type Design } from './model';

export interface Hit {
  id: string;
  name: string;
  /** What it is and where, for example "Datenobjekt in Datenbank". */
  note: string;
}

const MAX_HITS = 30;

/** Everything that contains all words, the best hits first. */
export function search(design: Design, text: string): { hits: Hit[]; more: number } {
  const query = text.trim().toLowerCase();
  if (!query) return { hits: [], more: 0 };
  const words = query.split(/\s+/);
  const found = everything(design)
    .map((hit) => ({ hit, rank: rankOf(hit, query, words) }))
    .filter(({ rank }) => rank < Infinity)
    .sort((a, b) => a.rank - b.rank);
  return { hits: found.slice(0, MAX_HITS).map(({ hit }) => hit), more: Math.max(0, found.length - MAX_HITS) };
}

function rankOf({ id, name }: Hit, query: string, words: string[]): number {
  const lower = name.toLowerCase();
  if (id.toLowerCase() === query || lower === query) return 0;
  if (!words.every((word) => lower.includes(word))) return Infinity;
  return lower.startsWith(query) ? 1 : 2;
}

function everything(design: Design): Hit[] {
  const { elements } = indexOf(design);
  const inside = (kind: string, owner?: string) => (owner ? `${kind} in ${owner}` : kind);
  return [
    ...design.elements.map(({ id, name, kind, parent }) => ({
      id,
      name,
      note: inside(KIND_NAMES[kind], elements.get(parent ?? '')?.name),
    })),
    ...design.elements.flatMap(({ name: owner, operations = [] }) =>
      operations.map(({ id, name }) => ({ id, name, note: inside('Operation', owner) })),
    ),
    ...design.elements.flatMap(({ name: owner, fields = [] }) =>
      fields.map(({ id, name }) => ({ id, name, note: inside('Feld', owner) })),
    ),
    ...design.requirements.map(({ id, title }) => ({ id, name: title, note: 'Anforderung' })),
    ...design.requirements.flatMap(({ title, criteria }) =>
      criteria.map(({ id, text }) => ({ id, name: text, note: inside('Kriterium', title) })),
    ),
    ...design.tasks.map(({ id, title }) => ({ id, name: title, note: 'Aufgabe' })),
    ...design.decisions.map(({ id, title }) => ({ id, name: title, note: 'Entscheidung' })),
    ...design.questions.map(({ id, question }) => ({ id, name: question, note: 'Frage' })),
  ];
}
