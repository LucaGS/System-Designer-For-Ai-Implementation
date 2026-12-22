<script lang="ts">
  import { api } from './lib/api';

  let { onsuccess, hint }: { onsuccess: () => void; hint?: string } = $props();

  let password = $state('');
  let error = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      await api.login(password);
      onsuccess();
    } catch (reason) {
      error = (reason as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<form onsubmit={submit}>
  <h1>System Designer</h1>
  {#if hint}<p>{hint}</p>{/if}
  <label class="field">
    Passwort
    <!-- svelte-ignore a11y_autofocus -->
    <input type="password" bind:value={password} autocomplete="current-password" required autofocus />
  </label>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <button class="button primary" disabled={busy}>Anmelden</button>
</form>

<style>
  form {
    display: grid;
    gap: 1rem;
    width: min(20rem, 100%);
  }

  h1 {
    font-size: 1.75rem;
    line-height: 1.2;
  }
</style>
