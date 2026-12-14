<script lang="ts">
  // Multi-select of tag names (SS-262): picked tags show as neutral Status
  // pills in field, typing filters list. With `allowNew`, a typed name that
  // no tag has can be added; it is saved by page. Same list look and keys
  // as Combobox: arrow keys move, Enter picks or drops, Escape closes,
  // Backspace in an empty field drops last tag. With `allowNew`, typed text
  // is added as a tag when field loses focus.
  import { cleanTags, tagKey, typedTag } from "$lib/inventory";
  import Icon from "./Icon.svelte";

  let {
    options,
    value = $bindable([]),
    query = $bindable(""),
    allowNew = false,
    placeholder = "",
    id,
    ariaLabel,
    disabled = false,
  }: {
    /** Names of existing tags. */
    options: string[];
    /** Picked names, in order of pick. */
    value?: string[];
    /**
     * Typed text, not yet a tag. A page can add it on save (`typedTag`),
     * as Save can be clicked before field loses focus.
     */
    query?: string;
    allowNew?: boolean;
    placeholder?: string;
    /** For a label element with a for attribute. */
    id?: string;
    ariaLabel?: string;
    /** Read-only: list does not open, tags do not change (archived record). */
    disabled?: boolean;
  } = $props();

  type Entry = { name: string; isNew: boolean };

  const listId = `tags-${Math.random().toString(36).slice(2)}`;
  let open = $state(false);
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let list: HTMLUListElement | undefined = $state();

  const pickedKeys = $derived(new Set(value.map(tagKey)));
  const shown = $derived.by<Entry[]>(() => {
    const typed = query.trim();
    const q = typed.toLowerCase();
    const known = cleanTags(options);
    const entries: Entry[] = known
      .filter((name) => name.toLowerCase().includes(q))
      .map((name) => ({ name, isNew: false }));
    const taken = pickedKeys.has(q) || known.some((name) => tagKey(name) === q);
    if (allowNew && q !== "" && !taken) {
      entries.push({ name: typed, isNew: true });
    }
    return entries;
  });

  function openList() {
    if (disabled) return;
    open = true;
    active = 0;
  }

  function toggle(entry: Entry) {
    if (disabled) return;
    const key = tagKey(entry.name);
    value = pickedKeys.has(key)
      ? value.filter((name) => tagKey(name) !== key)
      : [...value, entry.name];
    query = "";
    active = Math.min(active, Math.max(0, shown.length - 1));
    input?.focus();
  }

  const drop = (name: string) => {
    if (disabled) return;
    value = value.filter((picked) => picked !== name);
    input?.focus();
  };

  function onkeydown(e: KeyboardEvent) {
    if (disabled) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) openList();
      else if (shown.length > 0) {
        const step = e.key === "ArrowDown" ? 1 : -1;
        active = (active + step + shown.length) % shown.length;
      }
    } else if (e.key === "Enter" && open && shown[active]) {
      e.preventDefault();
      toggle(shown[active]);
    } else if (e.key === "Escape" && open) {
      // Stop here, so a dialog around this field stays open.
      e.preventDefault();
      e.stopPropagation();
      open = false;
      query = "";
    } else if (e.key === "Backspace" && query === "" && value.length > 0) {
      value = value.slice(0, -1);
    } else if (e.key === "Tab") {
      open = false;
    }
  }

  $effect(() => {
    if (!open || !list) return;
    list
      .querySelector(`[data-index="${active}"]`)
      ?.scrollIntoView({ block: "nearest" });
  });
</script>

<div class="tag-select">
  <!-- Click on free field space focuses input; keys are on input. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class={["tag-field", { focused: open, disabled }]}
    onclick={() => {
      input?.focus();
      if (!open) openList();
    }}
  >
    {#each value as name (tagKey(name))}
      <span class="status-pill status-pill-neutral tag-pill"
        >{name}{#if !disabled}<button
            type="button"
            class="tag-drop"
            aria-label="Remove tag {name}"
            onmousedown={(e) => e.preventDefault()}
            onclick={(e) => {
              e.stopPropagation();
              drop(name);
            }}><Icon name="close" size="xs" /></button
          >{/if}</span
      >
    {/each}
    <input
      bind:this={input}
      {id}
      {disabled}
      class="tag-input"
      type="text"
      role="combobox"
      aria-label={ariaLabel}
      aria-expanded={open}
      aria-controls={listId}
      aria-activedescendant={open && shown[active]
        ? `${listId}-${active}`
        : undefined}
      autocomplete="off"
      placeholder={value.length === 0 ? placeholder : ""}
      bind:value={query}
      oninput={openList}
      onfocus={() => {
        if (!open) openList();
      }}
      onblur={() => {
        open = false;
        const typed = allowNew ? typedTag(query, options, value) : null;
        if (typed !== null) value = [...value, typed];
        query = "";
      }}
      {onkeydown}
    />
  </div>

  {#if open}
    <ul
      class="tag-list"
      id={listId}
      role="listbox"
      aria-label={ariaLabel}
      aria-multiselectable="true"
      bind:this={list}
      onmousedown={(e) => e.preventDefault()}
    >
      {#each shown as entry, i (`${entry.isNew}:${entry.name}`)}
        {@const picked = pickedKeys.has(tagKey(entry.name))}
        <!-- Keys are on input (combobox pattern); options never get focus. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={`${listId}-${i}`}
          data-index={i}
          class={["tag-option", { active: i === active }]}
          role="option"
          aria-selected={picked}
          onmouseenter={() => (active = i)}
          onclick={() => toggle(entry)}
        >
          <span>{entry.isNew ? `Add "${entry.name}"` : entry.name}</span>
          {#if entry.isNew}
            <span class="tag-hint">new tag</span>
          {:else if picked}
            <Icon name="check" size="xs" />
          {/if}
        </li>
      {:else}
        <li class="tag-empty" role="presentation">
          {options.length === 0 && !allowNew ? "No tags yet" : "No match"}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .tag-select {
    position: relative;
    width: 100%;
  }

  /* Text field look (F1); pills wrap, so field grows in height. */
  .tag-field {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4);
    min-height: var(--control-height-md);
    box-sizing: border-box;
    padding: var(--space-4) var(--space-8);
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-md);
    cursor: text;
    transition:
      border-color var(--duration-fast) var(--ease-default),
      box-shadow var(--duration-fast) var(--ease-default);
  }
  .tag-field:focus-within,
  .tag-field.focused {
    border-color: var(--accent-primary);
    box-shadow: var(--shadow-focus);
  }
  /* As .form-input:disabled */
  .tag-field.disabled {
    background-color: var(--surface-muted);
    cursor: not-allowed;
  }
  .tag-field.disabled .tag-input {
    cursor: not-allowed;
  }

  .tag-drop {
    display: inline-flex;
    margin: 0;
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    cursor: pointer;
  }
  .tag-drop:hover {
    color: var(--text-title);
  }

  .tag-input {
    flex: 1 1 var(--field-qty-width);
    min-width: var(--field-qty-width);
    padding: 0 var(--space-4);
    border: none;
    outline: none;
    background: transparent;
    font-family: var(--font-sans);
    font-size: var(--text-sm);
    color: var(--text-title);
  }
  .tag-input::placeholder {
    color: var(--text-placeholder);
  }

  /* Option list as Combobox and Select */
  .tag-list {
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

  .tag-option {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-8);
    padding: var(--space-6) var(--space-10);
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-title);
    white-space: normal;
    cursor: pointer;
  }
  .tag-option.active {
    background: var(--accent-subtle);
    color: var(--accent-active);
    font-weight: var(--font-weight-semibold);
  }

  .tag-hint {
    font-size: var(--text-2xs);
    font-weight: var(--font-weight-regular);
    color: var(--text-placeholder);
    white-space: nowrap;
  }

  .tag-empty {
    padding: var(--space-6) var(--space-10);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
</style>
