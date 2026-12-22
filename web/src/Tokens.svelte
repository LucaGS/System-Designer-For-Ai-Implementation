<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Summary, type Token } from './lib/api';

  let tokens = $state.raw<Token[]>([]);
  let designs = $state.raw<Summary[]>([]);
  let name = $state('');
  let designId = $state('');
  let created = $state('');
  let copied = $state(false);
  let error = $state('');

  const command = $derived(
    `claude mcp add --transport http system-designer ${location.origin}/mcp --header "Authorization: Bearer ${created}"`,
  );
  const day = (time: string) => new Date(time).toLocaleDateString('de', { dateStyle: 'medium' });

  async function attempt(action: () => Promise<unknown>) {
    error = '';
    try {
      await action();
      tokens = await api.tokens();
    } catch (reason) {
      error = (reason as Error).message;
    }
  }

  function create(event: SubmitEvent) {
    event.preventDefault();
    void attempt(async () => {
      created = (await api.createToken(name, designId || undefined)).token;
      copied = false;
      name = '';
    });
  }

  function remove(token: Token) {
    if (!confirm(`Schlüssel „${token.name}“ löschen? Programme, die ihn benutzen, haben dann keinen Zugriff mehr.`)) return;
    void attempt(() => api.removeToken(token.id));
  }

  async function copy() {
    await navigator.clipboard.writeText(command);
    copied = true;
  }

  onMount(() => attempt(async () => (designs = await api.list())));
</script>

<section>
  <h2>Schlüssel für Claude Code und andere KI-Programme</h2>
  <p>
    Mit einem Schlüssel kann ein Programm über MCP deine Entwürfe lesen und ändern, mit denselben Rechten wie du. Behandle
    ihn wie ein Passwort.
  </p>

  <form onsubmit={create}>
    <label class="field">
      Name
      <input bind:value={name} required maxlength="40" autocomplete="off" placeholder="z. B. Laptop" />
    </label>
    <label class="field">
      Zugriff auf
      <select bind:value={designId}>
        <option value="">alle meine Entwürfe</option>
        {#each designs as design (design.id)}<option value={design.id}>nur {design.name || 'Ohne Namen'}</option>{/each}
      </select>
    </label>
    <button class="button">Schlüssel erstellen</button>
  </form>

  {#if created}
    <div class="created" role="status">
      <p>Führe das einmal im Terminal aus. Der Schlüssel darin wird nur jetzt angezeigt.</p>
      <code>{command}</code>
      <button class="button" onclick={copy}>{copied ? 'Kopiert' : 'Befehl kopieren'}</button>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if tokens.length > 0}
    <ul>
      {#each tokens as token (token.id)}
        <li>
          <span>
            <strong>{token.name}</strong>
            {{ design: '', build: 'Aufgaben umsetzen,', test: 'Testergebnisse melden,' }[token.purpose]}
            {token.design === null ? 'alle Entwürfe' : `nur ${token.design || 'Ohne Namen'}`},
            {token.lastUsedAt ? `zuletzt benutzt am ${day(token.lastUsedAt)}` : 'noch nicht benutzt'}
          </span>
          <button class="button quiet" aria-label="{token.name} löschen" onclick={() => remove(token)}>Löschen</button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section,
  .created {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
    min-width: 0;
  }

  section {
    padding-top: 1.5rem;
    border-top: 1px solid var(--line);
  }

  h2 {
    font-size: 1.25rem;
  }

  form {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.75rem;
  }

  .created {
    padding: 0.75rem 1rem;
    border-radius: 8px;
    background: var(--mark-soft);
  }

  code {
    font-size: 0.875rem;
    overflow-wrap: anywhere;
  }

  ul {
    display: grid;
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--line);
  }
</style>
