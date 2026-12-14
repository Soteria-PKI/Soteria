<script module lang="ts">
  export type ComboOption = {
    value: number | string | null;
    label: string;
    /** Right-hand text, for example a SKU. */
    hint?: string;
    /** Heading that groups options, in order of first use. */
    group?: string;
    disabled?: boolean;
    /** Right-hand text when disabled, for example "on service". */
    disabledHint?: string;
  };
</script>

<script lang="ts">
  // Text field with an arrow button (SS-245). Typing filters options; arrow
  // opens full list. Arrow keys move, Enter picks, Escape closes.
  import Icon from "./Icon.svelte";

  let {
    options,
    value = $bindable(null),
    placeholder = "",
    ariaLabel,
  }: {
    options: ComboOption[];
    value?: number | string | null;
    placeholder?: string;
    ariaLabel: string;
  } = $props();

  const listId = `combo-${Math.random().toString(36).slice(2)}`;
  let open = $state(false);
  let query = $state<string | null>(null); // null: field shows selected label
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();

  const selected = $derived(options.find((o) => o.value === value));
  const text = $derived(query ?? selected?.label ?? "");
  const shown = $derived.by(() => {
    const q = (query ?? "").trim().toLowerCase();
    return q
      ? options.filter(
          (o) =>
            o.label.toLowerCase().includes(q) ||
            (o.hint?.toLowerCase().includes(q) ?? false),
        )
      : options;
  });

  function pick(option: ComboOption) {
    if (option.disabled) return;
    value = option.value;
    query = null;
    open = false;
  }

  /** Opens list with first option that can be picked as active. */
  function openList() {
    open = true;
    active = Math.max(
      0,
      shown.findIndex((o) => !o.disabled),
    );
  }

  function move(step: number) {
    // First arrow key only opens list; it does not move past first option.
    if (!open) {
      openList();
      return;
    }
    const count = shown.length;
    for (let i = 1; i <= count; i++) {
      const next = (active + step * i + count) % count;
      if (!shown[next].disabled) {
        active = next;
        return;
      }
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      move(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      move(-1);
    } else if (e.key === "Enter" && open && shown[active]) {
      e.preventDefault();
      pick(shown[active]);
    } else if (e.key === "Escape" && open) {
      e.preventDefault();
      open = false;
      query = null;
    }
  }
</script>

<div class="combo">
  <div class={["combo-field", { focused: open }]}>
    <input
      bind:this={input}
      class="combo-input"
      type="text"
      role="combobox"
      aria-label={ariaLabel}
      aria-expanded={open}
      aria-controls={listId}
      autocomplete="off"
      {placeholder}
      value={text}
      oninput={(e) => {
        query = e.currentTarget.value;
        openList();
      }}
      onblur={() => {
        open = false;
        query = null;
      }}
      {onkeydown}
    />
    <button
      type="button"
      class="combo-arrow"
      tabindex="-1"
      aria-label="Show all options"
      onmousedown={(e) => e.preventDefault()}
      onclick={() => {
        query = null;
        if (open) open = false;
        else openList();
        input?.focus();
      }}
    >
      <Icon name={open ? "chevron-up" : "chevron-down"} size="xs" />
    </button>
  </div>

  {#if open}
    <ul class="combo-list" id={listId} role="listbox">
      {#each shown as option, i (`${option.group ?? ""}:${option.value}`)}
        {#if option.group && option.group !== shown[i - 1]?.group}
          <li class="combo-group" role="presentation">{option.group}</li>
        {/if}
        <!-- Keys are on input (combobox pattern); options never get focus. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          class={[
            "combo-option",
            { active: i === active, disabled: option.disabled },
          ]}
          role="option"
          aria-selected={option.value === value}
          aria-disabled={option.disabled}
          onmousedown={(e) => e.preventDefault()}
          onmouseenter={() => (active = i)}
          onclick={() => pick(option)}
        >
          <span>{option.label}</span>
          {#if option.disabled && option.disabledHint}
            <span class="combo-hint">{option.disabledHint}</span>
          {:else if option.hint}
            <span class="combo-hint">{option.hint}</span>
          {/if}
        </li>
      {:else}
        <li class="combo-empty" role="presentation">No match</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .combo {
    position: relative;
    width: 100%;
  }

  .combo-field {
    display: flex;
    height: var(--control-height-md);
    box-sizing: border-box;
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-md);
    overflow: hidden;
    transition:
      border-color var(--duration-fast) var(--ease-default),
      box-shadow var(--duration-fast) var(--ease-default);
  }
  .combo-field:focus-within,
  .combo-field.focused {
    border-color: var(--accent-primary);
    box-shadow: var(--shadow-focus);
  }

  .combo-input {
    flex: 1 1 auto;
    min-width: 0;
    padding: 0 var(--space-8) 0 var(--space-12);
    border: none;
    outline: none;
    background: transparent;
    font-family: var(--font-sans);
    font-size: var(--text-sm);
    color: var(--text-title);
  }
  .combo-input::placeholder {
    color: var(--text-placeholder);
  }

  /* Fill stays surface-muted on focus (F7): field ring shows focus. */
  .combo-arrow {
    flex: 0 0 var(--control-addon-width);
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-left: var(--border-width) solid var(--border-color);
    background: var(--surface-muted);
    color: var(--text-muted);
    cursor: pointer;
  }

  .combo-list {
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

  /* label/caps */
  .combo-group {
    padding: var(--space-6) var(--space-10) var(--space-2);
    font-size: var(--text-2xs);
    font-weight: var(--font-weight-semibold);
    line-height: var(--line-height-normal);
    letter-spacing: var(--letter-spacing-caps);
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .combo-option {
    display: flex;
    justify-content: space-between;
    gap: var(--space-8);
    padding: var(--space-6) var(--space-10);
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-title);
    cursor: pointer;
  }
  .combo-option.active {
    background: var(--accent-subtle);
    color: var(--accent-active);
    font-weight: var(--font-weight-semibold);
  }
  .combo-option.disabled {
    background: none;
    color: var(--text-placeholder);
    font-weight: var(--font-weight-regular);
    cursor: default;
  }

  .combo-hint {
    font-size: var(--text-2xs);
    font-weight: var(--font-weight-regular);
    color: var(--text-placeholder);
    white-space: nowrap;
  }

  .combo-empty {
    padding: var(--space-6) var(--space-10);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
</style>
