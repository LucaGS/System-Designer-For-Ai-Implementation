<script lang="ts">
  let { label, url }: { label: string; url: string } = $props();

  let copied = $state(false);

  async function copy(event: MouseEvent & { currentTarget: HTMLButtonElement }) {
    // Without permission for the clipboard, the selected text can still be copied by hand.
    event.currentTarget.parentElement?.querySelector('input')?.select();
    await navigator.clipboard.writeText(url);
    copied = true;
  }
</script>

<div>
  <label class="field">
    {label}
    <input value={url} readonly onfocus={(event) => event.currentTarget.select()} />
  </label>
  <button type="button" class="button" onclick={copy}>{copied ? 'Kopiert' : 'Kopieren'}</button>
</div>

<style>
  div {
    display: flex;
    align-items: end;
    gap: 0.75rem;
  }

  .field {
    flex: 1;
    min-width: 0;
  }
</style>
