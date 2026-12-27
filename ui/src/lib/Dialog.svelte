<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    go: string;
    stay: string;
    ongo: () => void;
    onclose: () => void;
    children: Snippet;
  }
  let { title, go, stay, ongo, onclose, children }: Props = $props();
  let dialog: HTMLDialogElement;
  $effect(() => dialog.showModal());

  function submit(event: SubmitEvent) {
    event.preventDefault();
    dialog.close();
    ongo();
  }
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="dialog-title">
  <form onsubmit={submit}>
    <h2 id="dialog-title">{title}</h2>
    {@render children()}
    <div class="buttons">
      <button type="button" class="button" onclick={() => dialog.close()}>{stay}</button>
      <button class="button primary">{go}</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(460px, calc(100vw - 40px));
    padding: 28px;
    border: 0;
    border-radius: 32px;
    background: var(--sheet);
    color: var(--ink);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }
  form {
    display: grid;
    gap: 14px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 6px;
  }
</style>
