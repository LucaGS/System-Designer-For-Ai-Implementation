<script lang="ts">
  import { MIN_PASSWORD, api } from './lib/api';

  let { token, name, onsuccess }: { token: string; name: string; onsuccess: () => void } = $props();

  let password = $state('');
  let error = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      await api.choosePassword(token, password);
      onsuccess();
    } catch (reason) {
      error = (reason as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<form onsubmit={submit}>
  <h1>Hallo {name}</h1>
  <p>Wähle ein Passwort. Danach meldest du dich mit „{name}“ und diesem Passwort an.</p>
  <input type="hidden" autocomplete="username" value={name} />
  <label class="field">
    Neues Passwort, mindestens {MIN_PASSWORD} Zeichen
    <!-- svelte-ignore a11y_autofocus -->
    <input
      type="password"
      bind:value={password}
      autocomplete="new-password"
      minlength={MIN_PASSWORD}
      maxlength="200"
      required
      autofocus
    />
  </label>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <button class="button primary" disabled={busy}>Passwort speichern</button>
</form>

<style>
  form {
    display: grid;
    gap: 1rem;
    width: min(22rem, 100%);
  }

  h1 {
    font-size: 1.75rem;
    line-height: 1.2;
    overflow-wrap: anywhere;
  }
</style>
