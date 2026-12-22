<script lang="ts">
  import { onMount } from 'svelte';
  import { api, linkTo, type Account, type Me } from './lib/api';
  import CopyLink from './CopyLink.svelte';

  let { me }: { me: Me } = $props();

  let accounts = $state.raw<Account[]>([]);
  let name = $state('');
  let link = $state.raw<{ name: string; url: string }>();
  let error = $state('');

  async function attempt(action: () => Promise<void>) {
    error = '';
    try {
      await action();
      accounts = await api.accounts();
    } catch (reason) {
      error = (reason as Error).message;
    }
  }

  function invite(event: SubmitEvent) {
    event.preventDefault();
    void attempt(async () => {
      const invited = name.trim();
      const { token } = await api.createAccount(invited);
      link = { name: invited, url: linkTo('invite', token) };
      name = '';
    });
  }

  const renewLink = (account: Account) =>
    attempt(async () => {
      const { token } = await api.createPasswordLink(account.id);
      link = { name: account.name, url: linkTo('invite', token) };
    });

  const change = (account: Account, patch: { isAdmin?: boolean; disabled?: boolean }) =>
    attempt(async () => {
      link = undefined;
      await api.changeAccount(account.id, patch);
    });

  const describe = (account: Account) =>
    [
      account.id === me.id && 'Du',
      account.isAdmin && 'Admin',
      account.disabled ? 'Gesperrt' : !account.hasPassword && 'Noch kein Passwort gewählt',
    ]
      .filter(Boolean)
      .join(', ');

  onMount(() => attempt(async () => {}));
</script>

<main class="page">
  <header>
    <h1>Benutzer</h1>
    <a href="#/">Zu den Entwürfen</a>
  </header>

  <form onsubmit={invite}>
    <label class="field">
      Name der Person
      <input bind:value={name} required maxlength="40" autocomplete="off" />
    </label>
    <button class="button primary">Konto anlegen</button>
  </form>

  {#if link}
    <section role="status">
      <CopyLink label="Passwort-Link für {link.name}" url={link.url} />
      <p>
        Schicke {link.name} diesen Link, um ein Passwort zu wählen. Er gilt einmal und sieben Tage
        lang und wird hier nicht noch einmal gezeigt.
      </p>
    </section>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <ul>
    {#each accounts as account (account.id)}
      <li>
        <div>
          <strong>{account.name}</strong>
          <span>{describe(account)}</span>
        </div>
        {#if account.id !== me.id}
          {#if !account.disabled}
            <button class="button quiet" onclick={() => renewLink(account)}>Passwort-Link</button>
            <button
              class="button quiet"
              onclick={() => change(account, { isAdmin: !account.isAdmin })}
              >{account.isAdmin ? 'Adminrechte entziehen' : 'Zum Admin machen'}</button
            >
          {/if}
          <button
            class="button quiet"
            onclick={() => change(account, { disabled: !account.disabled })}
            >{account.disabled ? 'Entsperren' : 'Sperren'}</button
          >
        {/if}
      </li>
    {/each}
  </ul>
  <p class="note">
    Wer gesperrt ist, kann sich nicht anmelden. Die Entwürfe, Freigaben und öffentlichen Links dieser
    Person bleiben erhalten.
  </p>
</main>

<style>
  form,
  li {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
  }

  form {
    align-items: end;
  }

  .field {
    flex: 1;
  }

  section {
    display: grid;
    gap: 0.5rem;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    align-items: center;
    gap: 0.25rem;
    min-height: 3.5rem;
    padding: 0.5rem 0;
    border-top: 1px solid var(--line);
  }

  li div {
    display: grid;
    flex: 1 1 10rem;
    overflow-wrap: anywhere;
  }

  li span,
  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }
</style>
