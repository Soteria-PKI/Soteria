<script lang="ts">
  // "Web connection…" of Appointments toolbar (SS-275, Q51): address and key
  // of web portal. Test connection tries typed values before Save.
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { WebSettings } from "$lib/types/WebSettings";
  import Banner from "./Banner.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let {
    onsaved,
    oncancel,
  }: {
    /** Settings are stored; page runs a sync with them. */
    onsaved: () => void;
    oncancel: () => void;
  } = $props();

  let webAddress = $state("");
  let webKey = $state("");
  // Save waits for current values, so it can not clear them by mistake.
  let loaded = $state(false);
  let busy = $state(false);
  let testing = $state(false);
  let saveError = $state<string | null>(null);
  type TestResult = { ok: true } | { ok: false; error: string };
  /** Result of last Test connection; null before one or after an edit. */
  let testResult = $state<TestResult | null>(null);
  let addressInput = $state<HTMLInputElement | null>(null);

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

  onMount(async () => {
    try {
      const settings = await invoke<WebSettings>("read_web_settings");
      webAddress = settings.webAddress ?? "";
      webKey = settings.webKey ?? "";
      loaded = true;
      // Input is enabled only after next DOM update.
      await tick();
      addressInput?.focus();
    } catch (e) {
      saveError = message(e);
    }
  });

  // Each edit counts up, so a test answer for older values is dropped.
  let edits = 0;
  function edited() {
    edits += 1;
    testResult = null;
  }

  async function testConnection() {
    if (!loaded || testing || busy) return;
    testing = true;
    testResult = null;
    const tested = edits;
    let result: TestResult;
    try {
      await invoke("test_web_connection", {
        address: webAddress.trim(),
        key: webKey.trim(),
      });
      result = { ok: true };
    } catch (e) {
      result = { ok: false, error: message(e) };
    }
    testing = false;
    if (tested === edits) testResult = result;
  }

  async function save() {
    if (!loaded || busy || testing) return;
    busy = true;
    saveError = null;
    const settings: WebSettings = {
      webAddress: webAddress.trim() || null,
      webKey: webKey.trim() || null,
    };
    try {
      await invoke("update_web_settings", { settings });
      onsaved();
    } catch (e) {
      saveError = message(e);
    } finally {
      busy = false;
    }
  }

  const saveOnEnter = (e: KeyboardEvent) => {
    if (e.key === "Enter") {
      e.preventDefault();
      save();
    }
  };
</script>

<Dialog
  title="Web connection"
  confirmLabel={busy ? "Saving…" : "Save"}
  confirmDisabled={!loaded || testing}
  {busy}
  onconfirm={save}
  {oncancel}
>
  <div class="web-connection">
    {#if saveError}
      <Banner tone="error"><p>{saveError}</p></Banner>
    {/if}
    <div class="field">
      <label class="input-label" for="web-address">Web address</label>
      <input
        id="web-address"
        class="form-input"
        placeholder="http://localhost:3000"
        autocomplete="off"
        spellcheck="false"
        disabled={!loaded || busy}
        bind:this={addressInput}
        bind:value={webAddress}
        oninput={edited}
        onkeydown={saveOnEnter}
      />
    </div>
    <div class="field">
      <label class="input-label" for="web-key">Key</label>
      <input
        id="web-key"
        class="form-input"
        type="password"
        autocomplete="off"
        aria-describedby="web-key-help"
        disabled={!loaded || busy}
        bind:value={webKey}
        oninput={edited}
        onkeydown={saveOnEnter}
      />
      <span id="web-key-help" class="help-text"
        >The key is DESKTOP_API_KEY of the web portal.</span
      >
    </div>
    <div class="test-row">
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        disabled={!loaded || busy || testing}
        onclick={testConnection}
        >{testing ? "Testing…" : "Test connection"}</button
      >
      <span class="test-result" role="status">
        {#if testResult?.ok}
          <span class="test-ok"><Icon name="check" size="sm" /> Connected</span>
        {:else if testResult}
          <span class="test-error">{testResult.error}</span>
        {/if}
      </span>
    </div>
  </div>
</Dialog>

<style>
  /* Form fields stacked (C7), as ShopDetailsDialog */
  .web-connection {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-width: 0;
  }
  .field .form-input {
    width: 100%;
  }

  /* Test button with its result text to its right */
  .test-row {
    display: flex;
    align-items: center;
    gap: var(--space-8);
  }
  .test-result {
    min-width: 0;
    font-size: var(--text-sm);
  }
  .test-ok {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    color: var(--status-completed-strong);
  }
  .test-error {
    color: var(--status-critical-strong);
  }
</style>
