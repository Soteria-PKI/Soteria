<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import {
    createAccount,
    readPasswordRequirements,
    unmetPasswordRequirements,
  } from "$lib/account";
  import AccountBrand from "$lib/components/AccountBrand.svelte";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { PasswordRequirements } from "$lib/types/PasswordRequirements";
  import "$lib/styles/account.css";

  let username = $state("");
  let password = $state("");
  let confirmation = $state("");

  let usernameMissing = $state(false);
  let passwordMissing = $state(false);
  let confirmationMissing = $state(false);
  let error = $state<string | null>(null);
  let submitting = $state(false);

  // The requirements come from the Rust code, so they are only written in one
  // place (PASSWORD_REQUIREMENTS in src-tauri/src/backend/account.rs).
  let requirements = $state<PasswordRequirements | null>(null);

  // Every requirement (an empty password meets none of them), and the ones
  // that the typed password doesn't meet yet.
  const allRequirements = $derived(
    requirements ? unmetPasswordRequirements("", requirements) : [],
  );
  const unmetRequirements = $derived(
    requirements ? unmetPasswordRequirements(password, requirements) : [],
  );

  onMount(async () => {
    try {
      requirements = await readPasswordRequirements();
    } catch (e) {
      error = String(e);
    }
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = null;

    usernameMissing = username.trim() === "";
    passwordMissing = password === "";
    confirmationMissing = confirmation === "";
    if (usernameMissing || passwordMissing || confirmationMissing) return;

    if (unmetRequirements.length > 0) {
      error = `The password must contain ${unmetRequirements.join(", ")}.`;
      return;
    }
    if (password !== confirmation) {
      error = "The two passwords are not the same.";
      return;
    }

    submitting = true;
    try {
      await createAccount(username, password);
      await goto("/login?registered");
    } catch (e) {
      error = String(e);
    } finally {
      submitting = false;
    }
  }
</script>

<main class="account-page">
  <section class="account-side">
    <div class="account-content">
      <form class="account-form" onsubmit={submit} novalidate>
        <div class="account-heading">
          <h1>Create an account</h1>
          <p class="account-subtitle">Choose a username and a password.</p>
        </div>

        <div class="input-group">
          <label class="input-label" for="username">Username</label>
          <input
            id="username"
            class="form-input"
            placeholder="Input username"
            autocomplete="username"
            aria-invalid={usernameMissing}
            bind:value={username}
            oninput={() => (usernameMissing = false)}
          />
          {#if usernameMissing}
            <p class="field-error">The username is missing.</p>
          {/if}
        </div>

        <div class="input-group">
          <label class="input-label" for="password">Password</label>
          <input
            id="password"
            class="form-input"
            type="password"
            placeholder="Input password"
            autocomplete="new-password"
            aria-invalid={passwordMissing}
            bind:value={password}
            oninput={() => (passwordMissing = false)}
          />
          {#if passwordMissing}
            <p class="field-error">The password is missing.</p>
          {/if}
          {#if allRequirements.length > 0}
            <ul class="password-requirements">
              {#each allRequirements as requirement (requirement)}
                {@const met = !unmetRequirements.includes(requirement)}
                <li class:met>
                  <Icon name={met ? "check" : "dot"} size="xs" />
                  Must contain {requirement}
                </li>
              {/each}
            </ul>
          {/if}
        </div>

        <div class="input-group">
          <label class="input-label" for="confirmation">Confirm password</label>
          <input
            id="confirmation"
            class="form-input"
            type="password"
            placeholder="Input password again"
            autocomplete="new-password"
            aria-invalid={confirmationMissing}
            bind:value={confirmation}
            oninput={() => (confirmationMissing = false)}
          />
          {#if confirmationMissing}
            <p class="field-error">Please type the password a second time.</p>
          {/if}
        </div>

        {#if error}
          <Banner tone="error">{error}</Banner>
        {/if}

        <button type="submit" class="btn btn-primary" disabled={submitting}>
          {submitting ? "Creating the account…" : "Create the account"}
        </button>
      </form>

      <div class="account-switch">
        <p>Already have an account?</p>
        <a class="btn btn-outline" href="/login">Login</a>
      </div>
    </div>
  </section>

  <AccountBrand />
</main>

<style>
  /* Help text met and unmet (F10): icon before rule text */
  .password-requirements li {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
</style>
