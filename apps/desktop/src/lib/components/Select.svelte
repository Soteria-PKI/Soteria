<script module lang="ts">
  export type SelectOption = {
    value: number | string | null;
    label: string;
    /** Right-hand text, for example a SKU. */
    hint?: string;
    /** Heading that groups options. Caller keeps each group together. */
    group?: string;
    disabled?: boolean;
  };
</script>

<script lang="ts">
  // Field with a custom option list, no typing (F5, Select open). Same list
  // look and keys as Combobox: arrow keys move, Enter or Space picks, Escape
  // closes. A letter key jumps to next option that starts with it.
  import Icon from "./Icon.svelte";

  let {
    options,
    value = $bindable(null),
    placeholder = "",
    id,
    ariaLabel,
    disabled = false,
    invalid = false,
    onchange,
  }: {
    options: SelectOption[];
    value?: number | string | null;
    placeholder?: string;
    /** For a label element with a for attribute. */
    id?: string;
    ariaLabel?: string;
    disabled?: boolean;
    invalid?: boolean;
    /** Called only when user picks another value. */
    onchange?: (value: number | string | null) => void;
  } = $props();

  const listId = `select-${Math.random().toString(36).slice(2)}`;
  let open = $state(false);
  let active = $state(0);
  let list: HTMLUListElement | undefined = $state();

  const selectedIndex = $derived(options.findIndex((o) => o.value === value));
  const selected = $derived(options[selectedIndex]);

  /** First option from index `from` in direction `step` that can be picked. */
  function enabledFrom(from: number, step: number): number {
    for (let i = from; i >= 0 && i < options.length; i += step) {
      if (!options[i].disabled) return i;
    }
    return -1;
  }

  function openList() {
    if (disabled) return;
    open = true;
    active =
      selectedIndex >= 0 && !options[selectedIndex].disabled
        ? selectedIndex
        : Math.max(0, enabledFrom(0, 1));
  }

  function pick(option: SelectOption) {
    if (option.disabled) return;
    open = false;
    if (option.value === value) return;
    value = option.value;
    onchange?.(option.value);
  }

  function move(step: number) {
    const count = options.length;
    for (let i = 1; i <= count; i++) {
      const next = (active + step * i + count) % count;
      if (!options[next].disabled) {
        active = next;
        return;
      }
    }
  }

  function jumpTo(letter: string) {
    const count = options.length;
    for (let i = 1; i <= count; i++) {
      const next = (active + i) % count;
      const option = options[next];
      if (!option.disabled && option.label.toLowerCase().startsWith(letter)) {
        active = next;
        return;
      }
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) openList();
      else move(e.key === "ArrowDown" ? 1 : -1);
    } else if ((e.key === "Home" || e.key === "End") && open) {
      e.preventDefault();
      const edge =
        e.key === "Home"
          ? enabledFrom(0, 1)
          : enabledFrom(options.length - 1, -1);
      if (edge >= 0) active = edge;
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (!open) openList();
      else if (options[active]) pick(options[active]);
    } else if (e.key === "Escape" && open) {
      // Stop here, so a dialog around this field stays open.
      e.preventDefault();
      e.stopPropagation();
      open = false;
    } else if (e.key === "Tab") {
      open = false;
    } else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      if (!open) openList();
      jumpTo(e.key.toLowerCase());
    }
  }

  $effect(() => {
    if (!open || !list) return;
    list
      .querySelector(`[data-index="${active}"]`)
      ?.scrollIntoView({ block: "nearest" });
  });
</script>

<div class="select">
  <button
    type="button"
    {id}
    class={["select-field", { open }]}
    role="combobox"
    aria-label={ariaLabel}
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={listId}
    aria-activedescendant={open && options[active]
      ? `${listId}-${active}`
      : undefined}
    aria-invalid={invalid ? "true" : undefined}
    {disabled}
    onclick={() => {
      if (open) open = false;
      else openList();
    }}
    onblur={() => (open = false)}
    {onkeydown}
  >
    <span class={["select-value", { "select-placeholder": !selected }]}
      >{selected?.label ?? placeholder}</span
    >
    <span class="select-chevron">
      <Icon name={open ? "chevron-up" : "chevron-down"} size="xs" />
    </span>
  </button>

  {#if open}
    <!-- No mousedown default in whole list (headings, padding, scrollbar):
         field keeps focus, so list stays open. -->
    <ul
      class="select-list"
      id={listId}
      role="listbox"
      aria-label={ariaLabel}
      bind:this={list}
      onmousedown={(e) => e.preventDefault()}
    >
      {#each options as option, i (i)}
        {#if option.group && option.group !== options[i - 1]?.group}
          <li class="select-group" role="presentation">{option.group}</li>
        {/if}
        <!-- Keys are on field button (combobox pattern); options never get focus. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={`${listId}-${i}`}
          data-index={i}
          class={[
            "select-option",
            { active: i === active, disabled: option.disabled },
          ]}
          role="option"
          aria-selected={option.value === value}
          aria-disabled={option.disabled}
          onmouseenter={() => {
            if (!option.disabled) active = i;
          }}
          onclick={() => pick(option)}
        >
          <span>{option.label}</span>
          {#if option.hint}
            <span class="select-hint">{option.hint}</span>
          {/if}
        </li>
      {:else}
        <li class="select-empty" role="presentation">No options</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .select {
    position: relative;
    width: 100%;
  }

  .select-field {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    width: 100%;
    height: var(--control-height-md);
    box-sizing: border-box;
    padding: 0 var(--space-12);
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-md);
    font: inherit;
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-title);
    text-align: left;
    cursor: pointer;
    transition:
      border-color var(--duration-fast) var(--ease-default),
      box-shadow var(--duration-fast) var(--ease-default);
  }
  .select-field:hover:not(:disabled) {
    border-color: var(--border-subtle);
  }
  /* A field shows focus with its ring, not with button outline. */
  .select-field:focus-visible {
    outline: none;
  }
  .select-field:focus,
  .select-field.open {
    border-color: var(--accent-primary);
    box-shadow: var(--shadow-focus);
  }
  .select-field[aria-invalid="true"] {
    border-color: var(--status-critical);
    background: var(--status-critical-subtle);
  }
  .select-field[aria-invalid="true"]:focus,
  .select-field[aria-invalid="true"].open {
    box-shadow: var(--shadow-focus-error);
  }
  .select-field:disabled {
    background: var(--surface-muted);
    color: var(--text-muted);
    cursor: default;
  }

  .select-value {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .select-placeholder {
    color: var(--text-placeholder);
  }

  .select-chevron {
    display: flex;
    color: var(--text-muted);
  }

  .select-list {
    position: absolute;
    z-index: var(--z-dropdown);
    top: calc(100% + var(--space-4));
    left: 0;
    right: 0;
    max-height: var(--layout-dropdown-max-height);
    overflow-y: auto;
    margin: 0;
    padding: var(--space-4) 0;
    list-style: none;
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-lg);
  }

  .select-group {
    padding: var(--space-6) var(--space-10) var(--space-2);
    font-size: var(--text-2xs);
    font-weight: var(--font-weight-semibold);
    line-height: var(--line-height-normal);
    letter-spacing: var(--letter-spacing-caps);
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .select-option {
    display: flex;
    justify-content: space-between;
    gap: var(--space-8);
    padding: var(--space-6) var(--space-10);
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-title);
    cursor: pointer;
  }
  .select-option.active {
    background: var(--accent-subtle);
    color: var(--accent-active);
    font-weight: var(--font-weight-semibold);
  }
  .select-option.disabled {
    background: none;
    color: var(--text-placeholder);
    font-weight: var(--font-weight-regular);
    cursor: default;
  }

  .select-hint {
    font-size: var(--text-2xs);
    font-weight: var(--font-weight-regular);
    color: var(--text-placeholder);
    white-space: nowrap;
  }

  .select-empty {
    padding: var(--space-6) var(--space-10);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
</style>
