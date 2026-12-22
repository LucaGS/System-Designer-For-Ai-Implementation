<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api, type Me, type StoredDesign } from './lib/api';
  import Account from './Account.svelte';
  import ChoosePassword from './ChoosePassword.svelte';
  import DesignList from './DesignList.svelte';
  import Editor from './Editor.svelte';
  import Login from './Login.svelte';
  import Users from './Users.svelte';

  type Page =
    | { name: 'loading' | 'login' }
    | { name: 'list' | 'account' | 'users'; me: Me }
    | { name: 'invite'; token: string; invited: string }
    | { name: 'editor'; stored: StoredDesign; isPublic: boolean }
    | { name: 'error'; message: string; isPublic: boolean };

  let page = $state.raw<Page>({ name: 'loading' });
  let opened: string | undefined;

  /**
   * The address after the # starts with the ID of the open design, with the token of a link
   * (`public-…`, `invite-…`) or with the name of a page. For designs, the place in it follows after a
   * slash. The editor follows changes of the place itself.
   */
  const target = () => location.hash.slice(1).split('/')[0]!;

  async function openAddress() {
    const address = (opened = target());
    page = { name: 'loading' };
    let next: Page;
    try {
      next = await load(address);
    } catch (error) {
      if (error instanceof ApiError && error.code === 'unauthorized') next = { name: 'login' };
      else {
        const isPublic = address.startsWith('public-');
        next = { name: 'error', message: (error as Error).message, isPublic };
      }
    }
    // Another address may have been opened in the meantime.
    if (address === opened) page = next;
  }

  async function load(address: string): Promise<Page> {
    const [kind, token] = address.split('-', 2);
    if (kind === 'public' && token) {
      const { document } = await api.readPublic(token);
      const stored: StoredDesign = { id: address, version: 0, document, access: 'viewer' };
      return { name: 'editor', stored, isPublic: true };
    }
    if (kind === 'invite' && token) {
      return { name: 'invite', token, invited: (await api.invited(token)).name };
    }
    if (address === '' || address === 'account' || address === 'users') {
      return { name: address || 'list', me: await api.session() };
    }
    return { name: 'editor', stored: await api.read(address), isPublic: false };
  }

  function openList() {
    // Changing the address without an event, because the editor has already saved everything.
    history.pushState(null, '', location.pathname);
    void openAddress();
  }

  function followAddress() {
    if (target() !== opened) void openAddress();
  }

  onMount(openAddress);
</script>

<svelte:window onhashchange={followAddress} onpopstate={followAddress} />

{#if page.name === 'login'}
  <main class="center"><Login onsuccess={openAddress} /></main>
{:else if page.name === 'invite'}
  <main class="center">
    <ChoosePassword token={page.token} name={page.invited} onsuccess={openList} />
  </main>
{:else if page.name === 'list'}
  <DesignList me={page.me} onsignout={openAddress} />
{:else if page.name === 'account'}
  <Account me={page.me} />
{:else if page.name === 'users'}
  <Users me={page.me} />
{:else if page.name === 'editor'}
  {#key page.stored}
    <Editor stored={page.stored} onclose={page.isPublic ? undefined : openList} />
  {/key}
{:else if page.name === 'error'}
  <main class="center">
    <p role="alert">{page.message}</p>
    <p>
      <button class="button" onclick={openAddress}>Erneut versuchen</button>
      {#if !page.isPublic}
        <button class="button quiet" onclick={openList}>Zu den Entwürfen</button>
      {/if}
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
