<script lang="ts">
  import { MIN_PASSWORD, api, type Me } from './lib/api';
  import Tokens from './Tokens.svelte';

  let { me }: { me: Me } = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(me.name);
  let current = $state('');
  let next = $state('');
  let message = $state('');
  let error = $state('');

  async function attempt(event: SubmitEvent, action: () => Promise<void>) {
    event.preventDefault();
    message = error = '';
    try {
      await action();
    } catch (reason) {
      error = (reason as Error).message;
    }
  }

  const rename = (event: SubmitEvent) =>
    attempt(event, async () => {
      name = name.trim();
      await api.rename(name);
      message = `Du meldest dich ab jetzt mit „${name}“ an.`;
    });

  const changePassword = (event: SubmitEvent) =>
    attempt(event, async () => {
      await api.changePassword(current, next);
      current = next = '';
      message = 'Das Passwort ist geändert. Alle anderen Geräte sind abgemeldet.';
    });
</script>

<main class="page">
  <header>
    <h1>Mein Konto</h1>
    <a href="#/">Zu den Entwürfen</a>
  </header>

  <form onsubmit={rename}>
    <label class="field">
      Name
      <input bind:value={name} autocomplete="username" required maxlength="40" />
    </label>
    <button class="button">Name ändern</button>
  </form>

  <form onsubmit={changePassword}>
    <label class="field">
      Bisheriges Passwort
      <input type="password" bind:value={current} autocomplete="current-password" required />
    </label>
    <label class="field">
      Neues Passwort, mindestens {MIN_PASSWORD} Zeichen
      <input
        type="password"
        bind:value={next}
        autocomplete="new-password"
        minlength={MIN_PASSWORD}
        maxlength="200"
        required
      />
    </label>
    <button class="button">Passwort ändern</button>
  </form>

  {#if message}<p role="status">{message}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <Tokens />
</main>

<style>
  form {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
    max-width: 24rem;
  }

  .field {
    width: 100%;
  }
</style>
