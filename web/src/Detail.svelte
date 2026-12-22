<script lang="ts">
  import {
    addField,
    fieldUses,
    indexOf,
    removeItems,
    updateField,
    type Field,
  } from './lib/model';
  import type { DesignStore } from './lib/store.svelte';
  import Params from './Params.svelte';

  let { store, place, onopen }: { store: DesignStore; place: string; onopen: (id: string) => void } =
    $props();

  const design = $derived(store.design);
  const operation = $derived(indexOf(design).operations.get(place)?.operation);
  const entity = $derived(indexOf(design).elements.get(place));
  const uses = $derived(fieldUses(design));

  const setField = (id: string, patch: Partial<Field>) =>
    store.change(updateField(design, id, patch), `${id}.${Object.keys(patch)}`);
</script>

<div class="detail">
  {#if operation}
    <h1>{operation.name || 'Ohne Namen'}</h1>
    <Params {store} {operation} side="inputs" {onopen} />
    <Params {store} {operation} side="outputs" {onopen} />
  {:else if entity}
    <h1>{entity.name || 'Ohne Namen'}</h1>
    <section>
      <h2>Felder</h2>
      {#if entity.fields?.length}
        <div class="scroll">
          <table class="sheet">
            <thead>
              <tr>
                <th>ID</th><th>Name</th><th>Typ</th><th class="rule">Regel</th><th>Verwendet in</th>
                <th><span class="hidden">Entfernen</span></th>
              </tr>
            </thead>
            <tbody>
              {#each entity.fields as field (field.id)}
                <tr>
                  <td class="linked id">{field.id}</td>
                  <td>
                    <input
                      readonly={store.readonly}
                      class="cell"
                      aria-label="Name"
                      value={field.name}
                      oninput={(event) => setField(field.id, { name: event.currentTarget.value })}
                    />
                  </td>
                  <td>
                    <input
                      readonly={store.readonly}
                      class="cell"
                      aria-label="Typ"
                      value={field.type}
                      oninput={(event) => setField(field.id, { type: event.currentTarget.value })}
                    />
                  </td>
                  <td>
                    <input
                      readonly={store.readonly}
                      class="cell"
                      aria-label="Regel"
                      placeholder="z. B. eindeutig"
                      value={field.rule ?? ''}
                      oninput={(event) => setField(field.id, { rule: event.currentTarget.value })}
                    />
                  </td>
                  <td class="linked">
                    {#each uses.get(field.id) ?? [] as user (user.id)}
                      <button class="link" onclick={() => onopen(user.id)}>{user.name || user.id}</button>
                    {:else}
                      keiner Operation
                    {/each}
                  </td>
                  <td>
                    {#if !store.readonly}
                      <button
                        class="button quiet"
                        aria-label="{field.name || field.id} entfernen"
                        onclick={() => store.change(removeItems(design, [field.id]))}>Entfernen</button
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
          <button class="button" onclick={() => store.change(addField(design, entity.id)[0])}
            >Feld hinzufügen</button
          >
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .detail {
    display: grid;
    align-content: start;
    gap: 2rem;
    height: 100%;
    padding: 1.5rem;
    overflow-y: auto;
    background: var(--sheet);
  }

  h1 {
    font-size: 1.5rem;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }

  .detail :global {
    section {
      display: grid;
      gap: 0.75rem;
      min-width: 0;
    }

    h2 {
      font-size: 1.125rem;
    }

    .scroll {
      overflow-x: auto;
    }

    .sheet {
      width: 100%;
      min-width: 44rem;
      border-collapse: collapse;
    }

    th,
    td {
      padding: 0.35rem 0.75rem 0.35rem 0;
      border-bottom: 1px solid var(--line);
      text-align: left;
      vertical-align: baseline;
    }

    th {
      font-size: 0.875rem;
      font-weight: 400;
      color: var(--ink-soft);
    }

    .rule {
      width: 30%;
    }

    .linked {
      font-size: 0.9375rem;
      overflow-wrap: break-word;
    }

    .id {
      white-space: nowrap;
    }

    .link {
      display: block;
      padding: 0;
      border: 0;
      background: none;
      font-size: 0.875rem;
      text-align: left;
      text-decoration: underline;
      cursor: pointer;
    }

    .actions {
      display: flex;
      flex-wrap: wrap;
      gap: 0.5rem;
    }

    .hidden {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }
  }
</style>
