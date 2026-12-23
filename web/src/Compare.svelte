<script lang="ts">
  import { api, type BuildTask } from './lib/api';
  import { compare, order, type Finding } from './lib/compare';
  import type { Design } from './lib/model';
  import type { DesignStore } from './lib/store.svelte';

  let {
    store,
    tasks,
    suggested = '',
    onopen,
  }: {
    store: DesignStore;
    tasks: BuildTask[];
    /** The repository that sent the latest tests. */
    suggested?: string;
    onopen: (id: string) => void;
  } = $props();

  const TYPES = { added: 'Nur im Code', missing: 'Nur im Entwurf', changed: 'Unterschiedlich' };

  let open = $state(false);
  let entered = $state<string>();
  let working = $state(false);
  let error = $state('');
  let code = $state.raw<Design>();
  let warnings = $state.raw<string[]>([]);

  const url = $derived(entered ?? store.design.project.repository?.url ?? suggested);
  const result = $derived(code && compare(store.design, code, tasks));

  async function scan(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    working = true;
    try {
      const { document, warnings: found } = await api.scan(url);
      code = document;
      warnings = found;
    } catch (reason) {
      error = (reason as Error).message;
    }
    working = false;
  }

  const accept = (finding: Finding) => store.change(finding.accept(store.design));
  const instruct = (finding: Finding) => store.change(order(store.design, finding, tasks));
</script>

<details bind:open>
  <summary>Code mit dem Entwurf vergleichen</summary>
  <p class="note">
    Hier siehst du, was im Code anders ist als geplant, zum Beispiel nach Änderungen von Hand. Du entscheidest bei jedem
    Unterschied, was gilt.
  </p>
  <form onsubmit={scan}>
    <label class="field">
      Adresse des Repositories auf GitHub
      <input
        type="url"
        required
        placeholder="https://github.com/besitzer/name"
        value={url}
        oninput={(event) => (entered = event.currentTarget.value)}
      />
    </label>
    <button class="button" disabled={working}>{working ? 'Wird verglichen' : 'Vergleichen'}</button>
  </form>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if result}
    <p role="status">
      {result.findings.length === 0
        ? 'Keine Unterschiede gefunden.'
        : result.findings.length === 1
          ? 'Ein Unterschied gefunden.'
          : `${result.findings.length} Unterschiede gefunden.`}
      {#if code?.project.repository}Stand: Commit {code.project.repository.commit.slice(0, 7)}.{/if}
    </p>
    <ul>
      {#each result.findings as finding (finding.key)}
        <li>
          <p><strong>{TYPES[finding.type]}:</strong> {finding.title}</p>
          {#if finding.detail}<p class="note">{finding.detail}</p>{/if}
          {#if finding.task}
            <p>
              Claude Code soll den Code anpassen, sobald du den Entwurf neu freigibst.
              <button class="link" onclick={() => onopen(finding.task!)}>Aufgabe ansehen</button>
            </p>
          {:else}
            <div class="actions">
              <button class="button" onclick={() => accept(finding)}>
                {finding.type === 'missing' ? 'Aus dem Entwurf löschen' : 'In den Entwurf übernehmen'}
              </button>
              <button class="button" onclick={() => instruct(finding)}>Code anpassen lassen</button>
              {#if finding.same}
                <label>
                  Oder ist es dasselbe wie
                  <select
                    value=""
                    onchange={(event) => store.change(finding.same!.choose(store.design, event.currentTarget.value))}
                  >
                    <option value="" disabled>bitte wählen</option>
                    {#each finding.same.options as { id, name } (id)}<option value={id}>{name || id}</option>{/each}
                  </select>
                </label>
              {/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    {#each [...result.notes, ...warnings] as note, index (index)}<p class="note">{note}</p>{/each}
  {/if}
</details>

<style>
  details {
    max-width: 48rem;
  }

  summary {
    cursor: pointer;
  }

  details[open] > summary {
    margin-bottom: 0.5rem;
  }

  form {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.75rem;
    margin: 0.75rem 0;
  }

  .field {
    flex: 1 1 18rem;
    min-width: 0;
  }

  ul {
    margin: 0.75rem 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    gap: 0.5rem;
    padding: 0.75rem 0;
    border-top: 1px solid var(--line);
    overflow-wrap: anywhere;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .actions,
  .actions label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }

  select {
    max-width: 100%;
  }
</style>
