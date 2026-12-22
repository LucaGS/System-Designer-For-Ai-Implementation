<script lang="ts">
  import { indexOf, updateOperation, type Operation, type Param } from './lib/model';
  import type { DesignStore } from './lib/store.svelte';

  let {
    store,
    operation,
    side,
    onopen,
  }: {
    store: DesignStore;
    operation: Operation;
    side: 'inputs' | 'outputs';
    onopen: (id: string) => void;
  } = $props();

  const title = $derived(side === 'inputs' ? 'Eingabe' : 'Ausgabe');
  const params = $derived(operation[side] ?? []);
  const fields = $derived(indexOf(store.design).fields);
  const entities = $derived(store.design.elements.filter((element) => element.fields?.length));

  const setParams = (next: Param[], key?: string) =>
    store.change(
      updateOperation(store.design, operation.id, { [side]: next }),
      key && `${operation.id}.${side}.${key}`,
    );

  const setParam = (index: number, patch: Partial<Param>, key?: string) =>
    setParams(
      params.map((param, i) => (i === index ? { ...param, ...patch } : param)),
      key && `${index}.${key}`,
    );

  /** Type and rule move to the field when a value is linked, and back when the link is cut. */
  function link(index: number, id: string) {
    const { field: old, type, rule, ...rest } = params[index]!;
    const previous = old ? fields.get(old)?.field : { type, rule };
    const next: Param = id
      ? { ...rest, name: rest.name || fields.get(id)!.field.name, field: id }
      : { ...rest, type: previous?.type ?? '', ...(previous?.rule && { rule: previous.rule }) };
    setParams(params.map((param, i) => (i === index ? next : param)));
  }

  function takeOver(event: Event & { currentTarget: HTMLSelectElement }) {
    const entity = entities.find(({ id }) => id === event.currentTarget.value);
    event.currentTarget.value = '';
    const known = new Set(params.map((param) => param.field));
    const added = (entity?.fields ?? []).filter(({ id }) => !known.has(id));
    if (added.length > 0) setParams([...params, ...added.map(({ id, name }) => ({ name, field: id }))]);
  }
</script>

<section>
  <h2>{title}</h2>
  {#if params.length > 0}
    <div class="scroll">
      <table class="sheet">
        <thead>
          <tr>
            <th>Name</th><th>Gehört zu</th><th>Typ</th><th class="rule">Regel</th><th>Optional</th>
            <th><span class="hidden">Entfernen</span></th>
          </tr>
        </thead>
        <tbody>
          {#each params as param, index (index)}
            {const source = $derived(param.field ? fields.get(param.field) : undefined)}
            <tr>
              <td>
                <input
                  readonly={store.readonly}
                  class="cell"
                  aria-label="Name"
                  value={param.name}
                  oninput={(event) => setParam(index, { name: event.currentTarget.value }, 'name')}
                />
              </td>
              <td>
                <select
                  disabled={store.readonly}
                  class="cell"
                  aria-label="Gehört zu"
                  value={param.field ?? ''}
                  onchange={(event) => link(index, event.currentTarget.value)}
                >
                  <option value="">keinem Feld</option>
                  {#each entities as entity (entity.id)}
                    <optgroup label={entity.name || entity.id}>
                      {#each entity.fields! as field (field.id)}
                        <option value={field.id}>{entity.name}.{field.name || field.id}</option>
                      {/each}
                    </optgroup>
                  {/each}
                </select>
              </td>
              {#if source}
                <td class="linked">{source.field.type}</td>
                <td class="linked">
                  {source.field.rule ?? ''}
                  <button class="link" onclick={() => onopen(source.owner.id)}
                    >In {source.owner.name || source.owner.id} {store.readonly ? 'ansehen' : 'ändern'}</button
                  >
                </td>
              {:else}
                <td>
                  <input
                    readonly={store.readonly}
                    class="cell"
                    aria-label="Typ"
                    value={param.type ?? ''}
                    oninput={(event) => setParam(index, { type: event.currentTarget.value }, 'type')}
                  />
                </td>
                <td>
                  <input
                    readonly={store.readonly}
                    class="cell"
                    aria-label="Regel"
                    value={param.rule ?? ''}
                    oninput={(event) => setParam(index, { rule: event.currentTarget.value }, 'rule')}
                  />
                </td>
              {/if}
              <td>
                <input
                  disabled={store.readonly}
                  type="checkbox"
                  aria-label="Optional"
                  checked={param.optional ?? false}
                  onchange={(event) => setParam(index, { optional: event.currentTarget.checked })}
                />
              </td>
              <td>
                {#if !store.readonly}
                  <button
                    class="button quiet"
                    aria-label="{param.name || 'Wert'} entfernen"
                    onclick={() => setParams(params.filter((_, i) => i !== index))}>Entfernen</button
                  >
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
  {#if !store.readonly}
    <div class="actions">
      <button class="button" onclick={() => setParams([...params, { name: '', type: '' }])}
        >Wert hinzufügen</button
      >
      {#if entities.length > 0}
        <select class="button" aria-label="{title}: Felder übernehmen" onchange={takeOver}>
          <option value="">Felder übernehmen aus …</option>
          {#each entities as entity (entity.id)}
            <option value={entity.id}>{entity.name || entity.id}</option>
          {/each}
        </select>
      {/if}
    </div>
  {/if}
</section>
