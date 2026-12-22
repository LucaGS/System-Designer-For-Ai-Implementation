<script lang="ts">
  import { onMount } from 'svelte';
  import { ROLE_NAMES, api, type Me, type Summary } from './lib/api';
  import { emptyDesign, type Design } from './lib/model';

  let { me, onsignout }: { me: Me; onsignout: () => void } = $props();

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

  function leave(design: Summary) {
    if (!confirm(`„${design.name}“ aus deiner Liste entfernen? Du hast dann keinen Zugriff mehr.`)) return;
    void attempt(async () => {
      await api.unshare(design.id, me.id);
      await load();
    });
  }

  const describe = ({ access, owner, public: isPublic }: Summary) =>
    [access !== 'owner' && `Von ${owner}, ${ROLE_NAMES[access]}`, isPublic && 'Öffentlicher Link']
      .filter(Boolean)
      .join(', ');

  function signOut() {
    void attempt(async () => {
      await api.logout();
      onsignout();
    });
  }

  onMount(load);
</script>

<main class="page">
  <header>
    <h1>Entwürfe</h1>
    <nav aria-label="Konto">
      {#if me.isAdmin}<a href="#users">Benutzer</a>{/if}
      <a href="#account">{me.name}</a>
      <button class="button quiet" onclick={signOut}>Abmelden</button>
    </nav>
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
          <div>
            <a href="#{design.id}">{design.name || 'Ohne Namen'}</a>
            {#if describe(design)}<span>{describe(design)}</span>{/if}
          </div>
          <time datetime={design.updatedAt}>{dateFormat.format(new Date(design.updatedAt))}</time>
          {#if design.access === 'owner'}
            <button
              class="button quiet"
              onclick={() => remove(design)}
              aria-label="{design.name} löschen">Löschen</button
            >
          {:else}
            <button
              class="button quiet"
              onclick={() => leave(design)}
              aria-label="{design.name} aus der Liste entfernen">Entfernen</button
            >
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</main>

<style>
  form,
  li {
    display: flex;
    gap: 0.75rem;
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

  nav {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.75rem;
  }

  nav a {
    color: inherit;
  }

  li div {
    display: grid;
    flex: 1;
    justify-items: start;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  li a {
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

  li span,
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
