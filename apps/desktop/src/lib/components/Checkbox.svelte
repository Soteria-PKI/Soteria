<script lang="ts">
  // Checkbox (design system 239:21029): unchecked, checked, focus, disabled.
  // Without a label, caller gives ariaLabel.
  import Icon from "./Icon.svelte";

  let {
    checked = $bindable(false),
    disabled = false,
    label,
    ariaLabel,
    onchange,
  }: {
    checked?: boolean;
    disabled?: boolean;
    label?: string;
    ariaLabel?: string;
    /** Called only when user changes it. */
    onchange?: (checked: boolean) => void;
  } = $props();
</script>

<label class={["checkbox", { disabled }]}>
  <span class="checkbox-box">
    <input
      type="checkbox"
      class="checkbox-input"
      aria-label={label ? undefined : ariaLabel}
      {disabled}
      bind:checked
      onchange={() => onchange?.(checked)}
    />
    {#if checked}
      <span class="checkbox-mark"><Icon name="check" size="xs" /></span>
    {/if}
  </span>
  {#if label}<span class="checkbox-label">{label}</span>{/if}
</label>

<style>
  .checkbox {
    display: inline-flex;
    align-items: center;
    gap: var(--space-8);
    font-size: var(--text-sm);
    color: var(--text-body);
    cursor: pointer;
  }
  .checkbox.disabled {
    opacity: var(--opacity-disabled);
    cursor: default;
  }

  .checkbox-box {
    position: relative;
    display: inline-flex;
    width: var(--icon-size-md);
    height: var(--icon-size-md);
    flex-shrink: 0;
  }

  .checkbox-input {
    appearance: none;
    width: 100%;
    height: 100%;
    margin: 0;
    box-sizing: border-box;
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-subtle);
    border-radius: var(--radius-md);
    cursor: inherit;
    transition:
      background-color var(--duration-fast) var(--ease-default),
      border-color var(--duration-fast) var(--ease-default);
  }
  .checkbox-input:checked {
    background: var(--accent-primary);
    border-color: var(--accent-primary);
  }
  .checkbox-input:focus-visible {
    outline: var(--focus-outline-width) solid var(--focus-outline);
    outline-offset: var(--focus-outline-offset);
  }

  /* Mark lets clicks through to input under it */
  .checkbox-mark {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-on-accent);
    pointer-events: none;
  }
</style>
