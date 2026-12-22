<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api, type StoredDesign } from './lib/api';
  import DesignList from './DesignList.svelte';
  import Editor from './Editor.svelte';
  import Login from './Login.svelte';

  type Page =
    | { name: 'loading' | 'login' | 'list' }
    | { name: 'editor'; stored: StoredDesign }
    | { name: 'error'; message: string };

  let page = $state.raw<Page>({ name: 'loading' });

  // The address after the # is the ID of the open design and the place in it, so that both can be
  // bookmarked. The editor follows changes of the place itself.
  async function openAddress() {
    const [id] = location.hash.slice(1).split('/');
    page = { name: 'loading' };
    try {
      if (id) page = { name: 'editor', stored: await api.read(id) };
      else {
        await api.session();
        page = { name: 'list' };
      }
    } catch (error) {
      if (error instanceof ApiError && error.code === 'unauthorized') page = { name: 'login' };
      else page = { name: 'error', message: (error as Error).message };
    }
  }

  function closeEditor() {
    // Changing the address without an event, because the editor has already saved everything.
    history.pushState(null, '', location.pathname);
    void openAddress();
  }

  function followAddress() {
    const [id] = location.hash.slice(1).split('/');
    if (page.name !== 'editor' || page.stored.id !== id) void openAddress();
  }

  onMount(openAddress);
</script>

<svelte:window onhashchange={followAddress} onpopstate={followAddress} />

{#if page.name === 'login'}
  <main class="center"><Login onsuccess={openAddress} /></main>
{:else if page.name === 'list'}
  <DesignList onsignout={openAddress} />
{:else if page.name === 'editor'}
  {#key page.stored}
    <Editor stored={page.stored} onclose={closeEditor} />
  {/key}
{:else if page.name === 'error'}
  <main class="center">
    <p role="alert">{page.message}</p>
    <p>
      <button class="button" onclick={openAddress}>Erneut versuchen</button>
      <button class="button quiet" onclick={closeEditor}>Zu den Entwürfen</button>
    </p>
  </main>
{/if}

<style>
  .center {
    display: grid;
    place-content: center;
    gap: 1rem;
    min-height: 100dvh;
    padding: 1rem;
  }
</style>
