<!--
  @component

  The form to add a service, or edit one, on the [services page](../../pages/ServicesPage.svelte).
  It closes only once `onSave` reports success. Give a `null` service to add one.

  @example
  ```svelte
  <ServiceDialog bind:open service={editedService} onSave={save} />
  ```
-->

<script lang="ts">
  import { Button, Dialog, TextField, TextFieldMultiline } from "m3-svelte";
  import type { NewService } from "../../lib/types/NewService";
  import type { Service } from "../../lib/types/Service";

  interface Props {
    open: boolean;
    /** The service to edit, or `null` to add one. */
    service: Service | null;
    /** Saves the fields, resolving to whether it worked. */
    onSave: (fields: NewService) => Promise<boolean>;
  }

  let { open = $bindable(), service, onSave }: Props = $props();

  let name = $state("");
  let description = $state("");
  let durationMinutes = $state("60");

  let isSaving = $state(false);

  const formId = $props.id();
  const headline = $derived(service === null ? "New service" : "Edit service");

  $effect(() => {
    if (!open) return;

    name = service?.name ?? "";
    description = service?.description ?? "";
    durationMinutes = String(service?.durationMinutes ?? 60);
  });

  async function save(event: SubmitEvent) {
    event.preventDefault();
    isSaving = true;

    const isSaved = await onSave({
      name,
      description,
      durationMinutes: Number(durationMinutes),
    });
    isSaving = false;
    if (!isSaved) return;

    open = false;
  }
</script>

<Dialog {headline} bind:open>
  <form id={formId} class="ServiceDialog" onsubmit={save}>
    <TextField label="Name" bind:value={name} required />
    <TextField
      label="Duration (minutes)"
      bind:value={durationMinutes}
      type="number"
      min="1"
      required
    />
    <TextFieldMultiline
      label="Description (optional)"
      bind:value={description}
    />
  </form>
  {#snippet buttons()}
    <Button variant="text" onclick={() => (open = false)}>Cancel</Button>
    <Button variant="filled" form={formId} disabled={isSaving}>Save</Button>
  {/snippet}
</Dialog>

<style lang="scss">
  .ServiceDialog {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
</style>
