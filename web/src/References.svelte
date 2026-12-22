<script lang="ts">
  let {
    label,
    options,
    value,
    readonly,
    onchange,
  }: {
    label: string;
    options: { id: string; name: string }[];
    value: string[];
    readonly: boolean;
    onchange: (value: string[]) => void;
  } = $props();

  const free = $derived(options.filter(({ id }) => !value.includes(id)));
  const nameOf = (id: string) => options.find((option) => option.id === id)?.name ?? '';

  function add(event: Event & { currentTarget: HTMLSelectElement }) {
    onchange([...value, event.currentTarget.value]);
    event.currentTarget.value = '';
  }
</script>

<div class="references">
  <span class="label">{label}</span>
  {#each value as id (id)}
    <span class="chip">
      <span>{id} {nameOf(id)}</span>
      {#if !readonly}
        <button aria-label="{id} aus „{label}“ entfernen" onclick={() => onchange(value.filter((other) => other !== id))}
          >×</button
        >
      {/if}
    </span>
  {:else}
    {#if readonly}<span class="label">nichts</span>{/if}
  {/each}
  {#if !readonly && free.length > 0}
    <select class="button" aria-label="Zu „{label}“ hinzufügen" onchange={add}>
      <option value="">Hinzufügen</option>
      {#each free as { id, name } (id)}<option value={id}>{id} {name}</option>{/each}
    </select>
  {/if}
</div>

<style>
  .references {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.9375rem;
  }

  .label {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .chip {
    display: flex;
    max-width: 100%;
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  .chip span {
    overflow: hidden;
    padding: 0.2rem 0.5rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chip button {
    padding: 0 0.5rem;
    border: 0;
    border-left: 1px solid var(--line);
    background: none;
    cursor: pointer;
  }

  select {
    max-width: 9rem;
    padding: 0.2rem 0.4rem;
  }
</style>
