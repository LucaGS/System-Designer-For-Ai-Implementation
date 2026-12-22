<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Summary } from './lib/api';
  import { emptyDesign, type Design } from './lib/model';

  let { onsignout }: { onsignout: () => void } = $props();

  let designs = $state.raw<Summary[]>();
  let name = $state('');
  let error = $state('');
  let url = $state('');
  let importing = $state(false);
  let imported = $state.raw<{ id: string; warnings: string[] }>();

  const dateFormat = new Intl.DateTimeFormat('de', { dateStyle: 'medium', timeStyle: 'short' });

  async function attempt(action: () => Promise<void>) {
    error = '';
    try {
      await action();
    } catch (reason) {
      error = (reason as Error).message;
    }
  }

  const load = () => attempt(async () => void (designs = await api.list()));

  const create = (design: Design) =>
    attempt(async () => {
      location.hash = (await api.create(design)).id;
    });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void create(emptyDesign(name.trim()));
  }

  async function importRepository(event: SubmitEvent) {
    event.preventDefault();
    imported = undefined;
    importing = true;
    await attempt(async () => {
      const result = await api.importFrom(url);
      if (result.warnings.length === 0) {
        location.hash = result.id;
        return;
      }
      imported = result;
      url = '';
      await load();
    });
    importing = false;
  }

  async function createExample() {
    const example = await import('../../docs/beispiel-link-sammlung/design.json');
    await create(example.default as Design);
  }

  function remove(design: Summary) {
    if (!confirm(`„${design.name}“ endgültig löschen?`)) return;
    void attempt(async () => {
      await api.remove(design.id);
      await load();
    });
  }

  function signOut() {
    void attempt(async () => {
      await api.logout();
      onsignout();
    });
  }

  onMount(load);
</script>

<main>
  <header>
    <h1>Entwürfe</h1>
    <button class="button quiet" onclick={signOut}>Abmelden</button>
  </header>

  <form onsubmit={submit}>
    <label class="field">
      Name der Software
      <input bind:value={name} required maxlength="120" />
    </label>
    <button class="button primary">Entwurf anlegen</button>
  </form>

  <form onsubmit={importRepository}>
    <label class="field">
      Aus GitHub-Repository
      <input
        bind:value={url}
        required
        maxlength="300"
        placeholder="https://github.com/besitzer/name"
        autocapitalize="off"
        spellcheck="false"
      />
    </label>
    <button class="button" disabled={importing}>
      {importing ? 'Importiert …' : 'Importieren'}
    </button>
  </form>

  {#if imported}
    <section role="status">
      <p>Der Import ist fertig. Nicht alles wurde erkannt:</p>
      <ul class="warnings">
        {#each imported.warnings as warning, index (index)}<li>{warning}</li>{/each}
      </ul>
      <a href="#{imported.id}">Entwurf öffnen</a>
    </section>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if designs?.length === 0}
    <p>
      Noch keine Entwürfe. Gib oben einen Namen ein, oder
      <button class="link" onclick={createExample}>öffne das Beispiel „Link-Sammlung“</button>.
    </p>
  {:else if designs}
    <ul>
      {#each designs as design (design.id)}
        <li>
          <a href="#{design.id}">{design.name || 'Ohne Namen'}</a>
          <time datetime={design.updatedAt}>{dateFormat.format(new Date(design.updatedAt))}</time>
          <button
            class="button quiet"
            onclick={() => remove(design)}
            aria-label="{design.name} löschen">Löschen</button
          >
        </li>
      {/each}
    </ul>
  {/if}
</main>

<style>
  main {
    display: grid;
    gap: 1.5rem;
    max-width: 44rem;
    margin: 0 auto;
    padding: 3rem 1rem;
  }

  header,
  form,
  li {
    display: flex;
    gap: 0.75rem;
  }

  header {
    align-items: baseline;
    justify-content: space-between;
  }

  h1 {
    font-size: 2rem;
    line-height: 1.2;
  }

  form {
    align-items: end;
  }

  form .field {
    flex: 1;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    align-items: center;
    padding: 0.5rem 0;
    border-top: 1px solid var(--line);
  }

  li a {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    color: inherit;
    font-weight: 600;
  }

  section {
    display: grid;
    gap: 0.5rem;
  }

  section a {
    justify-self: start;
    color: inherit;
    font-weight: 600;
  }

  .warnings {
    padding-left: 1.25rem;
    list-style: disc;
  }

  .warnings li {
    display: list-item;
    padding: 0.125rem 0;
    border: 0;
    overflow-wrap: anywhere;
  }

  time {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
