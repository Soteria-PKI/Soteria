<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { login } from "$lib/account";
  import AccountBrand from "$lib/components/AccountBrand.svelte";
  import { session } from "$lib/state/session.svelte";
  import "$lib/styles/account.css";

  let username = $state("");
  let password = $state("");

  let usernameMissing = $state(false);
  let passwordMissing = $state(false);
  let loginFailed = $state(false);
  let error = $state<string | null>(null);
  let submitting = $state(false);

  // The register page sends the user here after creating the account.
  const justRegistered = page.url.searchParams.has("registered");

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = null;
    loginFailed = false;

    // Each missing field is highlighted with a message under it.
    usernameMissing = username.trim() === "";
    passwordMissing = password === "";
    if (usernameMissing || passwordMissing) return;

    submitting = true;
    try {
      if (await login(username, password)) {
        session.username = username.trim();
        await goto("/");
      } else {
        loginFailed = true;
        error =
          "Invalid username or password. If you don't have an account yet, please create one.";
      }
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
        <h1>Login to Soteria</h1>
        <p class="account-subtitle">Enter your username and password.</p>

        {#if justRegistered && !loginFailed}
          <p class="account-message success">
            Your account was created. You can now log in.
          </p>
        {/if}

        <div class="input-group">
          <label class="input-label" for="username">Username</label>
          <input
            id="username"
            class="form-input"
            class:field-missing={usernameMissing}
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
            class:field-missing={passwordMissing}
            type="password"
            placeholder="Input password"
            autocomplete="current-password"
            aria-invalid={passwordMissing}
            bind:value={password}
            oninput={() => (passwordMissing = false)}
          />
          {#if passwordMissing}
            <p class="field-error">The password is missing.</p>
          {/if}
        </div>

        {#if error}
          <p class="account-message failure" role="alert">{error}</p>
        {/if}

        <button type="submit" class="btn btn-primary" disabled={submitting}>
          {submitting ? "Logging in…" : "Login"}
        </button>
      </form>

      <div class="account-switch">
        <p>Don't have an account?</p>
        <a
          class="btn btn-outline"
          class:highlight={loginFailed}
          href="/register"
        >
          Create an account
        </a>
      </div>
    </div>
  </section>

  <AccountBrand />
</main>
