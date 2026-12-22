<script lang="ts">
  import {
    CARDINALITIES,
    ELEMENT_KINDS,
    KIND_NAMES,
    RELATION_KINDS,
    RELATION_NAMES,
    hasFields,
    hasOperations,
    hideFromView,
    removeItems,
    removeView,
    renameView,
    updateElement,
    updateProject,
    updateRelation,
    type Cardinality,
    type Element,
    type ElementKind,
    type Field,
    type Operation,
    type Project,
    type Relation,
    type RelationKind,
    type View,
  } from './lib/model';
  import type { DesignStore } from './lib/store.svelte';

  let { store, view, selection }: { store: DesignStore; view: View; selection: string[] } = $props();

  const design = $derived(store.design);
  const selected = $derived(new Set(selection));
  const elements = $derived(design.elements.filter(({ id }) => selected.has(id)));
  const relations = $derived(design.relations.filter(({ id }) => selected.has(id)));
  const count = $derived(elements.length + relations.length);
  const element = $derived(count === 1 ? elements[0] : undefined);
  const relation = $derived(count === 1 ? relations[0] : undefined);

  const nameOf = (id: string) => design.elements.find((item) => item.id === id)?.name || id;

  // The keys join typing in one field into one undo step.
  const setElement = (id: string, patch: Partial<Element>, key?: string) =>
    store.change(updateElement(design, id, patch), key && `${id}.${key}`);
  const setRelation = (id: string, patch: Partial<Relation>, key?: string) =>
    store.change(updateRelation(design, id, patch), key && `${id}.${key}`);
  const setProject = (patch: Partial<Project>, key?: string) =>
    store.change(updateProject(design, patch), key && `project.${key}`);

  function setField(owner: Element, index: number, patch: Partial<Field>) {
    const fields = owner.fields!.map((field, i) => (i === index ? { ...field, ...patch } : field));
    setElement(owner.id, { fields }, `fields.${index}.${Object.keys(patch)}`);
  }

  function setOperation(owner: Element, index: number, patch: Partial<Operation>) {
    const operations = owner.operations!.map((operation, i) =>
      i === index ? { ...operation, ...patch } : operation,
    );
    setElement(owner.id, { operations }, `operations.${index}.${Object.keys(patch)}`);
  }

  const split = (text: string, separator: string) =>
    text
      .split(separator)
      .map((part) => part.trim())
      .filter(Boolean);

  const without = <T,>(items: T[], index: number) => items.filter((_, i) => i !== index);
</script>

<div class="inspector">
  {#if element}
    <h2>{element.id}</h2>
    <label class="field">
      Name
      <input
        value={element.name}
        oninput={(event) => setElement(element.id, { name: event.currentTarget.value }, 'name')}
      />
    </label>
    <label class="field">
      Art
      <select
        value={element.kind}
        onchange={(event) =>
          setElement(element.id, { kind: event.currentTarget.value as ElementKind })}
      >
        {#each ELEMENT_KINDS as kind (kind)}<option value={kind}>{KIND_NAMES[kind]}</option>{/each}
      </select>
    </label>
    <label class="field">
      Beschreibung
      <textarea
        value={element.description}
        oninput={(event) =>
          setElement(element.id, { description: event.currentTarget.value }, 'description')}
      ></textarea>
    </label>

    {#if hasFields(element.kind)}
      <section>
        <h3>Felder</h3>
        {#each element.fields ?? [] as field, index (index)}
          <div class="entry" role="group" aria-label="Feld {index + 1}">
            <input
              class="cell"
              aria-label="Name"
              placeholder="Name"
              value={field.name}
              oninput={(event) => setField(element, index, { name: event.currentTarget.value })}
            />
            <input
              class="cell"
              aria-label="Typ"
              placeholder="Typ"
              value={field.type}
              oninput={(event) => setField(element, index, { type: event.currentTarget.value })}
            />
            <input
              class="cell wide"
              aria-label="Regel"
              placeholder="Regel, z. B. eindeutig"
              value={field.rule ?? ''}
              oninput={(event) => setField(element, index, { rule: event.currentTarget.value })}
            />
            <button
              class="button quiet wide"
              onclick={() => setElement(element.id, { fields: without(element.fields!, index) })}
              >Feld entfernen</button
            >
          </div>
        {/each}
        <button
          class="button"
          onclick={() =>
            setElement(element.id, { fields: [...(element.fields ?? []), { name: '', type: '' }] })}
          >Feld hinzufügen</button
        >
      </section>
    {/if}

    {#if hasOperations(element.kind)}
      <section>
        <h3>Operationen</h3>
        {#each element.operations ?? [] as operation, index (index)}
          <div class="entry" role="group" aria-label="Operation {index + 1}">
            <input
              class="cell wide"
              aria-label="Name"
              placeholder="Name, z. B. POST /api/links"
              value={operation.name}
              oninput={(event) => setOperation(element, index, { name: event.currentTarget.value })}
            />
            <input
              class="cell wide"
              aria-label="Eingabe"
              placeholder="Eingabe"
              value={operation.input ?? ''}
              oninput={(event) => setOperation(element, index, { input: event.currentTarget.value })}
            />
            <input
              class="cell wide"
              aria-label="Ausgabe"
              placeholder="Ausgabe"
              value={operation.output}
              oninput={(event) =>
                setOperation(element, index, { output: event.currentTarget.value })}
            />
            <input
              class="cell wide"
              aria-label="Fehler, mit Komma getrennt"
              placeholder="Fehler, mit Komma getrennt"
              value={operation.errors?.join(', ') ?? ''}
              onchange={(event) =>
                setOperation(element, index, { errors: split(event.currentTarget.value, ',') })}
            />
            <button
              class="button quiet wide"
              onclick={() =>
                setElement(element.id, { operations: without(element.operations!, index) })}
              >Operation entfernen</button
            >
          </div>
        {/each}
        <button
          class="button"
          onclick={() =>
            setElement(element.id, {
              operations: [...(element.operations ?? []), { name: '', output: '' }],
            })}>Operation hinzufügen</button
        >
      </section>
    {/if}

    {#if design.requirements.length > 0}
      <fieldset>
        <legend>Erfüllt</legend>
        {#each design.requirements as { id, title } (id)}
          <label class="check">
            <input
              type="checkbox"
              checked={element.satisfies.includes(id)}
              onchange={(event) =>
                setElement(element.id, {
                  satisfies: event.currentTarget.checked
                    ? [...element.satisfies, id]
                    : element.satisfies.filter((other) => other !== id),
                })}
            />
            <span>{id} {title}</span>
          </label>
        {/each}
      </fieldset>
    {/if}
  {:else if relation}
    <h2>{relation.id}</h2>
    <p>Von <strong>{nameOf(relation.from)}</strong> zu <strong>{nameOf(relation.to)}</strong></p>
    <label class="field">
      Art
      <select
        value={relation.kind}
        onchange={(event) =>
          setRelation(relation.id, { kind: event.currentTarget.value as RelationKind })}
      >
        {#each RELATION_KINDS as kind (kind)}
          <option value={kind}>{RELATION_NAMES[kind]}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      Beschriftung
      <input
        value={relation.label ?? ''}
        placeholder={RELATION_NAMES[relation.kind]}
        oninput={(event) => setRelation(relation.id, { label: event.currentTarget.value }, 'label')}
      />
    </label>
    {#if relation.kind === 'references'}
      <label class="field">
        Anzahl
        <select
          value={relation.cardinality ?? ''}
          onchange={(event) =>
            setRelation(relation.id, {
              cardinality: (event.currentTarget.value || undefined) as Cardinality | undefined,
            })}
        >
          <option value="">nicht angegeben</option>
          {#each CARDINALITIES as cardinality (cardinality)}<option>{cardinality}</option>{/each}
        </select>
      </label>
    {/if}
    <button
      class="button"
      onclick={() => setRelation(relation.id, { from: relation.to, to: relation.from })}
      >Richtung umkehren</button
    >
  {:else if count > 1}
    <h2>{count} ausgewählt</h2>
  {:else}
    <h2>Software</h2>
    <label class="field">
      Name
      <input
        value={design.project.name}
        oninput={(event) => setProject({ name: event.currentTarget.value }, 'name')}
      />
    </label>
    <label class="field">
      Ziel
      <textarea
        value={design.project.goal}
        oninput={(event) => setProject({ goal: event.currentTarget.value }, 'goal')}
      ></textarea>
    </label>
    <label class="field">
      Für wen
      <input
        value={design.project.audience}
        oninput={(event) => setProject({ audience: event.currentTarget.value }, 'audience')}
      />
    </label>
    <label class="field">
      Tech-Stack, ein Eintrag je Zeile
      <textarea
        value={design.project.stack.join('\n')}
        onchange={(event) => setProject({ stack: split(event.currentTarget.value, '\n') })}
      ></textarea>
    </label>
    <label class="field">
      Nicht enthalten, ein Eintrag je Zeile
      <textarea
        value={design.project.nonGoals.join('\n')}
        onchange={(event) => setProject({ nonGoals: split(event.currentTarget.value, '\n') })}
      ></textarea>
    </label>

    <section>
      <h2>Ansicht</h2>
      <label class="field">
        Name
        <input
          value={view.name}
          oninput={(event) =>
            store.change(renameView(design, view.id, event.currentTarget.value), `${view.id}.name`)}
        />
      </label>
      {#if design.views.length > 1}
        <button class="button" onclick={() => store.change(removeView(design, view.id))}
          >Ansicht löschen</button
        >
        <p class="note">Die Bausteine bleiben im Entwurf erhalten.</p>
      {/if}
    </section>
  {/if}

  {#if count > 0}
    <footer>
      {#if elements.length > 0}
        <button
          class="button"
          onclick={() =>
            store.change(
              hideFromView(
                design,
                view.id,
                elements.map(({ id }) => id),
              ),
            )}>Aus Ansicht entfernen</button
        >
      {/if}
      <button class="button" onclick={() => store.change(removeItems(design, selection))}
        >Löschen</button
      >
    </footer>
  {/if}
</div>

<style>
  .inspector,
  section {
    display: grid;
    gap: 0.9rem;
    justify-items: start;
  }

  .field,
  fieldset,
  section,
  footer {
    width: 100%;
  }

  h2 {
    font-size: 1.125rem;
  }

  h3,
  legend {
    padding: 0;
    font-size: 0.9375rem;
    font-weight: 600;
  }

  section {
    padding-top: 0.9rem;
    border-top: 1px solid var(--line);
  }

  .entry {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.3rem;
    width: 100%;
  }

  .wide {
    grid-column: 1 / -1;
  }

  .entry .button {
    justify-self: start;
    padding-inline: 0;
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
  }

  .check {
    display: flex;
    gap: 0.5rem;
    margin-top: 0.4rem;
    font-size: 0.9375rem;
  }

  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    padding-top: 0.9rem;
    border-top: 1px solid var(--line);
  }
</style>
