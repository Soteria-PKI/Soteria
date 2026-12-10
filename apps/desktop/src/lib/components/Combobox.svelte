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

  let {
    options,
    value = $bindable(null),
    placeholder = "",
    ariaLabel,
    clearOnSelect = false,
    onselect,
  }: {
    options: ComboOption[];
    value?: number | string | null;
    placeholder?: string;
    ariaLabel: string;
    /** Empty field after a pick (for an "add" picker). */
    clearOnSelect?: boolean;
    onselect?: (option: ComboOption) => void;
  } = $props();

  const listId = `combo-${Math.random().toString(36).slice(2)}`;
  let open = $state(false);
  let query = $state<string | null>(null); // null: field shows selected label
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();

  const selected = $derived(options.find((o) => o.value === value));
  const text = $derived(
    query ?? (clearOnSelect ? "" : (selected?.label ?? "")),
  );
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
    if (!clearOnSelect) value = option.value;
    onselect?.(option);
    query = null;
    open = false;
  }

  function move(step: number) {
    if (!open) open = true;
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
  <div class="combo-field" class:focused={open}>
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
        open = true;
        active = 0;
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
        open = !open;
        input?.focus();
      }}
    >
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
        <path
          d="M3 4.5 L6 7.5 L9 4.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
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
          class="combo-option"
          class:active={i === active}
          class:disabled={option.disabled}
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
    height: 36px;
    box-sizing: border-box;
    background: var(--surface-main, #ffffff);
    border: 1px solid var(--border-color, #e2e8f0);
    border-radius: var(--radius-md, 4px);
    overflow: hidden;
    transition:
      border-color 0.15s ease,
      box-shadow 0.15s ease;
  }
  .combo-field:focus-within,
  .combo-field.focused {
    border-color: var(--accent-primary, #2563eb);
    box-shadow: 0 0 0 3px rgba(37, 99, 235, 0.15);
  }

  .combo-input {
    flex: 1 1 auto;
    min-width: 0;
    padding: 0 8px 0 12px;
    border: none;
    outline: none;
    background: transparent;
    font-family: var(--font-sans, "DM Sans", sans-serif);
    font-size: var(--text-sm, 13px);
    color: var(--text-title, #0f172a);
  }
  .combo-input::placeholder {
    color: #94a3b8;
  }

  .combo-arrow {
    flex: 0 0 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-left: 1px solid var(--border-color, #e2e8f0);
    background: var(--surface-sidebar, #f8fafc);
    color: var(--text-muted, #64748b);
    cursor: pointer;
  }
  .combo-field:focus-within .combo-arrow {
    background: var(--accent-subtle, #eff6ff);
  }

  .combo-list {
    position: absolute;
    z-index: 50;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    max-height: 280px;
    overflow-y: auto;
    margin: 0;
    padding: 4px 0;
    list-style: none;
    background: var(--surface-main, #ffffff);
    border: 1px solid var(--border-color, #e2e8f0);
    border-radius: var(--radius-md, 4px);
    box-shadow: var(--shadow-md);
  }

  .combo-group {
    padding: 6px 12px 2px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-muted, #64748b);
  }

  .combo-option {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 12px;
    font-size: var(--text-sm, 13px);
    color: var(--text-title, #0f172a);
    cursor: pointer;
  }
  .combo-option.active {
    background: var(--accent-subtle, #eff6ff);
    color: var(--accent-active, #1e40af);
    font-weight: 600;
  }
  .combo-option.disabled {
    color: #94a3b8;
    cursor: default;
    font-weight: 400;
    background: none;
  }

  .combo-hint {
    font-size: 11px;
    font-weight: 400;
    color: #94a3b8;
    white-space: nowrap;
  }

  .combo-empty {
    padding: 6px 12px;
    font-size: var(--text-sm, 13px);
    color: var(--text-muted, #64748b);
  }
</style>
