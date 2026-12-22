import { canContain, type Design, type Element, type Relation } from './model';

/** A design as version 1 stored it: without levels and without IDs for operations and fields. */
interface OldDesign extends Omit<Design, 'schemaVersion' | 'elements' | 'relations'> {
  schemaVersion: 1;
  elements: (Omit<Element, 'operations' | 'fields' | 'parent'> & {
    operations?: Omit<NonNullable<Element['operations']>[number], 'id'>[];
    fields?: Omit<NonNullable<Element['fields']>[number], 'id'>[];
  })[];
  relations: (Omit<Relation, 'kind'> & { kind: Relation['kind'] | 'stores' })[];
}

/** Brings a stored design to the current version. The server keeps the old one until the next change. */
export function upgrade(stored: Design | OldDesign): Design {
  if (stored.schemaVersion === 2) return stored;
  const counters = { ...stored.counters };
  const number = <T,>(prefix: string, items: T[]) => {
    if (items.length > 0) counters[prefix] = items.length;
    return items.map((item, index) => ({ id: `${prefix}.${index + 1}`, ...item }));
  };

  const kinds = new Map(stored.elements.map(({ id, kind }) => [id, kind]));
  const parents = new Map<string, string>();
  const relations = stored.relations.flatMap(({ kind, ...relation }): Relation[] => {
    if (kind !== 'stores') return [{ ...relation, kind }];
    const from = kinds.get(relation.from);
    const to = kinds.get(relation.to);
    if (from && to && canContain(from, to) && !parents.has(relation.to)) {
      parents.set(relation.to, relation.from);
      return [];
    }
    // For example a second place where the same data is kept.
    return [{ ...relation, kind: 'writes', label: relation.label || 'speichert' }];
  });

  const elements = stored.elements.map(({ operations, fields, ...element }): Element => {
    const parent = parents.get(element.id);
    return {
      ...element,
      ...(parent && { parent }),
      ...(operations && { operations: number(`OP-${element.id.slice(3)}`, operations) }),
      ...(fields && { fields: number(`F-${element.id.slice(3)}`, fields) }),
    };
  });

  // A view that shows exactly one level becomes the arrangement of that level.
  const taken = new Set<string>();
  const views = stored.views.map((view) => {
    const shown = view.nodes.map((node) => node.element);
    const scope = [...levels(elements)].find(
      ([place, ids]) => !taken.has(place) && ids.length === shown.length && ids.every((id) => shown.includes(id)),
    )?.[0];
    if (!scope) return view;
    taken.add(scope);
    return { ...view, name: '', scope };
  });

  return { ...stored, schemaVersion: 2, counters, elements, relations, views };
}

function levels(elements: Element[]): Map<string, string[]> {
  const result = new Map<string, string[]>();
  const add = (place: string, id: string) => result.set(place, [...(result.get(place) ?? []), id]);
  for (const { id, kind, parent } of elements) {
    if (parent) add(parent, id);
    else if (kind !== 'entity') add('SYSTEM', id);
  }
  return result;
}
