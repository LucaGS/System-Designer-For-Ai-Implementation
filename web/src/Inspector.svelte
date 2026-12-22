<script lang="ts">
  import {
    CARDINALITIES,
    KIND_NAMES,
    RELATION_KINDS,
    RELATION_NAMES,
    SYSTEM,
    addOperation,
    canContain,
    hasFields,
    hasOperations,
    hideFromView,
    indexOf,
    moveOperation,
    removeItems,
    removeView,
    renameView,
    updateElement,
    updateOperation,
    updateProject,
    updateRelation,
    type Cardinality,
    type Element,
    type ElementKind,
    type Operation,
    type Project,
    type Relation,
    type RelationKind,
    type View,
  } from './lib/model';
  import { canOpen } from './lib/levels';
  import type { DesignStore } from './lib/store.svelte';

  let {
    store,
    view,
    place,
    selection,
    onopen,
  }: {
    store: DesignStore;
    /** The open view, if it is a free one. */
    view: View | undefined;
    place: string;
    selection: string[];
    onopen: (id: string) => void;
  } = $props();

  const FREE_KINDS: ElementKind[] = ['actor', 'ui', 'service', 'datastore', 'external'];

  const design = $derived(store.design);
  const selected = $derived(new Set(selection));
  const elements = $derived(design.elements.filter(({ id }) => selected.has(id)));
  const relations = $derived(design.relations.filter(({ id }) => selected.has(id)));
  const operations = $derived(
    selection.flatMap((id) => indexOf(design).operations.get(id)?.operation ?? []),
  );
  const count = $derived(elements.length + relations.length + operations.length);
  const element = $derived(count === 1 ? elements[0] : undefined);
  const relation = $derived(count === 1 ? relations[0] : undefined);

  const operation = $derived(count === 1 ? operations[0] : undefined);
  const openable = $derived(count === 1 ? selection.find((id) => id !== place && canOpen(design, id)) : undefined);

  const nameOf = (id: string) =>
    (id === SYSTEM ? design.project.name : indexOf(design).elements.get(id)?.name) || id;

  /** Where an operation can lie: in the service or in one of its modules. */
  const operationHomes = $derived.by(() => {
    if (!operation) return [];
    const { owner } = indexOf(design).operations.get(operation.id)!;
    const service = owner.kind === 'module' ? owner.parent : owner.id;
    return design.elements.filter(
      ({ id, kind, parent }) => id === owner.id || id === service || (kind === 'module' && parent === service),
    );
  });

  // The keys join typing in one field into one undo step.
  const setElement = (id: string, patch: Partial<Element>, key?: string) =>
    store.change(updateElement(design, id, patch), key && `${id}.${key}`);
  const setRelation = (id: string, patch: Partial<Relation>, key?: string) =>
    store.change(updateRelation(design, id, patch), key && `${id}.${key}`);
  const setProject = (patch: Partial<Project>, key?: string) =>
    store.change(updateProject(design, patch), key && `project.${key}`);

  const setOperation = (id: string, patch: Partial<Operation>, key?: string) =>
    store.change(updateOperation(design, id, patch), key && `${id}.${key}`);

  function createOperation(owner: Element) {
    const [next, id] = addOperation(design, owner.id);
    store.change(next);
    onopen(id);
  }

  const split = (text: string, separator: string) =>
    text
      .split(separator)
      .map((part) => part.trim())
      .filter(Boolean);
</script>

<div class="inspector">
  {#if element}
    <h2>{element.id}</h2>
    <label class="field">
      Name
      <input
        readonly={store.readonly}
        value={element.name}
        oninput={(event) => setElement(element.id, { name: event.currentTarget.value }, 'name')}
      />
    </label>
    {#if FREE_KINDS.includes(element.kind)}
      <label class="field">
        Art
        <select
          disabled={store.readonly}
          value={element.kind}
          onchange={(event) =>
            setElement(element.id, { kind: event.currentTarget.value as ElementKind })}
        >
          {#each FREE_KINDS as kind (kind)}<option value={kind}>{KIND_NAMES[kind]}</option>{/each}
        </select>
      </label>
    {:else}
      <label class="field">
        {KIND_NAMES[element.kind]} in
        <select
          disabled={store.readonly}
          value={element.parent ?? ''}
          onchange={(event) =>
            setElement(element.id, { parent: event.currentTarget.value || undefined })}
        >
          <option value="">noch nicht zugeordnet</option>
          {#each design.elements.filter(({ kind }) => canContain(kind, element.kind)) as home (home.id)}
            <option value={home.id}>{home.name || home.id}</option>
          {/each}
        </select>
      </label>
    {/if}
    <label class="field">
      Beschreibung
      <textarea
        readonly={store.readonly}
        value={element.description}
        oninput={(event) =>
          setElement(element.id, { description: event.currentTarget.value }, 'description')}
      ></textarea>
    </label>

    {#if hasFields(element.kind) && element.id !== place}
      <p class="note">
        {element.fields?.length === 1 ? '1 Feld' : `${element.fields?.length ?? 0} Felder`}, zum
        {store.readonly ? 'Ansehen' : 'Bearbeiten'} öffnen.
      </p>
    {/if}

    {#if hasOperations(element.kind)}
      <section>
        <h3>Operationen</h3>
        {#if element.operations?.length}
          <ul>
            {#each element.operations as { id, name } (id)}
              <li><button class="link" onclick={() => onopen(id)}>{name || id}</button></li>
            {/each}
          </ul>
        {/if}
        {#if !store.readonly}
          <button class="button" onclick={() => createOperation(element)}>Operation hinzufügen</button>
        {/if}
      </section>
    {/if}

    {#if design.requirements.length > 0}
      <fieldset>
        <legend>Erfüllt</legend>
        {#each design.requirements as { id, title } (id)}
          <label class="check">
            <input
              disabled={store.readonly}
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
  {:else if operation}
    <h2>{operation.id}</h2>
    <label class="field">
      Name
      <input
        readonly={store.readonly}
        value={operation.name}
        placeholder="z. B. POST /api/links"
        oninput={(event) => setOperation(operation.id, { name: event.currentTarget.value }, 'name')}
      />
    </label>
    {#if operationHomes.length > 1}
      <label class="field">
        Operation in
        <select
          disabled={store.readonly}
          value={indexOf(design).operations.get(operation.id)!.owner.id}
          onchange={(event) =>
            store.change(moveOperation(design, operation.id, event.currentTarget.value))}
        >
          {#each operationHomes as home (home.id)}
            <option value={home.id}>{home.name || home.id}</option>
          {/each}
        </select>
      </label>
    {/if}
    <label class="field">
      Eingabe in Worten
      <input
        readonly={store.readonly}
        value={operation.input ?? ''}
        oninput={(event) => setOperation(operation.id, { input: event.currentTarget.value }, 'input')}
      />
    </label>
    <label class="field">
      Ausgabe in Worten
      <input
        readonly={store.readonly}
        value={operation.output}
        oninput={(event) =>
          setOperation(operation.id, { output: event.currentTarget.value }, 'output')}
      />
    </label>
    <label class="field">
      Fehler, mit Komma getrennt
      <input
        readonly={store.readonly}
        value={operation.errors?.join(', ') ?? ''}
        onchange={(event) =>
          setOperation(operation.id, { errors: split(event.currentTarget.value, ',') })}
      />
    </label>
  {:else if relation}
    <h2>{relation.id}</h2>
    <p>Von <strong>{nameOf(relation.from)}</strong> zu <strong>{nameOf(relation.to)}</strong></p>
    <label class="field">
      Art
      <select
        disabled={store.readonly}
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
        readonly={store.readonly}
        value={relation.label ?? ''}
        placeholder={RELATION_NAMES[relation.kind]}
        oninput={(event) => setRelation(relation.id, { label: event.currentTarget.value }, 'label')}
      />
    </label>
    {#if relation.kind === 'references'}
      <label class="field">
        Anzahl
        <select
          disabled={store.readonly}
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
    {#if !store.readonly}
      <button
        class="button"
        onclick={() => setRelation(relation.id, { from: relation.to, to: relation.from })}
        >Richtung umkehren</button
      >
    {/if}
  {:else if count > 1}
    <h2>{count} ausgewählt</h2>
    {#if relations.length > 0}
      <ul>
        {#each relations as { id, from, to, kind, label } (id)}
          <li>{nameOf(from)} {label || RELATION_NAMES[kind]} {nameOf(to)}</li>
        {/each}
      </ul>
    {/if}
  {:else}
    <h2>Software</h2>
    <label class="field">
      Name
      <input
        readonly={store.readonly}
        value={design.project.name}
        oninput={(event) => setProject({ name: event.currentTarget.value }, 'name')}
      />
    </label>
    <label class="field">
      Ziel
      <textarea
        readonly={store.readonly}
        value={design.project.goal}
        oninput={(event) => setProject({ goal: event.currentTarget.value }, 'goal')}
      ></textarea>
    </label>
    <label class="field">
      Für wen
      <input
        readonly={store.readonly}
        value={design.project.audience}
        oninput={(event) => setProject({ audience: event.currentTarget.value }, 'audience')}
      />
    </label>
    <label class="field">
      Tech-Stack, ein Eintrag je Zeile
      <textarea
        readonly={store.readonly}
        value={design.project.stack.join('\n')}
        onchange={(event) => setProject({ stack: split(event.currentTarget.value, '\n') })}
      ></textarea>
    </label>
    <label class="field">
      Nicht enthalten, ein Eintrag je Zeile
      <textarea
        readonly={store.readonly}
        value={design.project.nonGoals.join('\n')}
        onchange={(event) => setProject({ nonGoals: split(event.currentTarget.value, '\n') })}
      ></textarea>
    </label>

    {#if view}
    <section>
      <h2>Ansicht</h2>
      <label class="field">
        Name
        <input
          readonly={store.readonly}
          value={view.name}
          oninput={(event) =>
            store.change(renameView(design, view.id, event.currentTarget.value), `${view.id}.name`)}
        />
      </label>
      {#if !store.readonly}
        <button class="button" onclick={() => store.change(removeView(design, view.id))}
          >Ansicht löschen</button
        >
        <p class="note">Die Bausteine bleiben im Entwurf erhalten.</p>
      {/if}
    </section>
    {/if}
  {/if}

  {#if count > 0 && (openable || !store.readonly)}
    <footer>
      {#if openable}
        <button class="button primary" onclick={() => onopen(openable)}>Öffnen</button>
      {/if}
      {#if view && elements.length > 0 && !store.readonly}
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
      {#if !store.readonly}
        <button class="button" onclick={() => store.change(removeItems(design, selection))}
          >Löschen</button
        >
      {/if}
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

  ul {
    display: grid;
    gap: 0.3rem;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 0.9375rem;
    overflow-wrap: anywhere;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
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
