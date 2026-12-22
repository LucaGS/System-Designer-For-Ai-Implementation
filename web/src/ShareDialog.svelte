<script lang="ts">
  import { onMount } from 'svelte';
  import { ROLES, ROLE_NAMES, api, linkTo, type Role, type Sharing } from './lib/api';
  import CopyLink from './CopyLink.svelte';

  let { id, onclose }: { id: string; onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  let sharing = $state.raw<Sharing>();
  let name = $state('');
  let role = $state<Role>('viewer');
  let error = $state('');

  async function attempt(action: () => Promise<unknown>) {
    error = '';
    try {
      await action();
    } catch (reason) {
      error = (reason as Error).message;
    }
    // Also after an error, so that a rejected choice does not stay visible.
    try {
      sharing = await api.sharing(id);
    } catch (reason) {
      sharing = undefined;
      error = (reason as Error).message;
    }
  }

  function share(event: SubmitEvent) {
    event.preventDefault();
    void attempt(async () => {
      await api.share(id, name, role);
      name = '';
    });
  }

  function removeLink() {
    if (!confirm('Link abschalten? Wer ihn hat, kann den Entwurf dann nicht mehr öffnen.')) return;
    void attempt(() => api.removePublicLink(id));
  }

  onMount(() => {
    dialog.showModal();
    void attempt(async () => {});
  });
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="share-title">
  <header>
    <h2 id="share-title">Entwurf teilen</h2>
    <button class="button quiet" onclick={() => dialog.close()}>Schließen</button>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if sharing}
    <section>
      <h3>Personen mit Konto</h3>
      <form onsubmit={share}>
        <label class="field name">
          Name
          <input
            bind:value={name}
            required
            maxlength="40"
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
          />
        </label>
        <label class="field">
          Darf
          <select bind:value={role}>
            {#each ROLES as option (option)}<option value={option}>{ROLE_NAMES[option]}</option>{/each}
          </select>
        </label>
        <button class="button primary">Teilen</button>
      </form>
      <p class="note">Wer verwalten darf, kann bearbeiten und selbst teilen, aber nicht löschen.</p>
      <ul>
        <li><strong>{sharing.owner}</strong><span class="note">Besitzer</span></li>
        {#each sharing.shares as share (share.userId)}
          <li>
            <strong>{share.name}</strong>
            <select
              class="button"
              aria-label="Rechte von {share.name}"
              value={share.role}
              onchange={(event) => {
                const changed = event.currentTarget.value as Role;
                void attempt(() => api.share(id, share.name, changed));
              }}
            >
              {#each ROLES as option (option)}<option value={option}>{ROLE_NAMES[option]}</option>{/each}
            </select>
            <button
              class="button quiet"
              aria-label="Freigabe für {share.name} beenden"
              onclick={() => attempt(() => api.unshare(id, share.userId))}>Entfernen</button
            >
          </li>
        {/each}
      </ul>
    </section>

    <section>
      <h3>Öffentlicher Link</h3>
      {#if sharing.publicToken}
        <CopyLink label="Jeder mit diesem Link kann lesen" url={linkTo('public', sharing.publicToken)} />
        <button class="button" onclick={removeLink}>Link abschalten</button>
      {:else}
        <p>Jeder mit dem Link kann den Entwurf ohne Konto lesen, aber nichts ändern.</p>
        <button class="button" onclick={() => attempt(() => api.createPublicLink(id))}
          >Link erstellen</button
        >
      {/if}
    </section>
  {/if}
</dialog>

<style>
  dialog {
    width: min(34rem, calc(100% - 2rem));
    padding: 1.25rem;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--sheet);
    color: inherit;
  }

  dialog::backdrop {
    background: rgb(20 40 58 / 0.4);
  }

  header,
  form,
  li {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }

  header {
    justify-content: space-between;
  }

  h2 {
    font-size: 1.375rem;
  }

  h3 {
    font-size: 1rem;
  }

  section {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
    margin-top: 1.25rem;
  }

  section > :global(div),
  form,
  ul {
    width: 100%;
  }

  form {
    flex-wrap: wrap;
    align-items: end;
  }

  .name {
    flex: 1 1 10rem;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    min-height: 3.25rem;
    border-top: 1px solid var(--line);
  }

  li strong {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }
</style>
