<script lang="ts">
  // Asks to confirm an action that hides or deletes data (SS-245, SS-248).
  // Body comes from caller as children.
  import type { Snippet } from "svelte";
  import Dialog from "./Dialog.svelte";

  let {
    title,
    confirmLabel,
    busy = false,
    onconfirm,
    oncancel,
    children,
  }: {
    title: string;
    confirmLabel: string;
    busy?: boolean;
    onconfirm: () => void;
    oncancel: () => void;
    children?: Snippet;
  } = $props();
</script>

<Dialog
  {title}
  tone="danger"
  {confirmLabel}
  {busy}
  {onconfirm}
  {oncancel}
  {children}
/>
