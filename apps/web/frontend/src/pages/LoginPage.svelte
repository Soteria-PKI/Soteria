<!--
  @component

  The staff login form. Shown by `StaffPortal` instead of the portal while nobody is logged in.
-->

<script lang="ts">
  import { Button, Card, TextField } from "m3-svelte";
  import { logIn } from "../lib/api/auth_api";
  import { errorMessage } from "../lib/format/error_message";

  let username = $state("");
  let password = $state("");

  let loginError = $state<string | null>(null);

  let isLoggingIn = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    isLoggingIn = true;

    try {
      await logIn({ username, password });
    } catch (error) {
      loginError = errorMessage(error);
      password = "";
    } finally {
      isLoggingIn = false;
    }
  }
</script>

<main class="LoginPage">
  <Card variant="elevated">
    <form onsubmit={submit}>
      <h1>Soteria</h1>
      <p>Log in to review appointment requests.</p>
      <TextField
        label="Username"
        bind:value={username}
        required
        autocomplete="username"
      />
      <TextField
        label="Password"
        bind:value={password}
        type="password"
        required
        autocomplete="current-password"
      />
      {#if loginError}
        <p class="error" role="alert">{loginError}</p>
      {/if}
      <Button variant="filled" disabled={isLoggingIn}>Log in</Button>
    </form>
  </Card>
</main>

<style lang="scss">
  .LoginPage {
    display: grid;
    place-items: center;
    height: 100%;
    padding: 1rem;
    box-sizing: border-box;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    width: min(22rem, 80vw);
  }

  h1 {
    @apply --m3-headline-medium;
    margin: 0;
  }

  p {
    margin: 0;
    color: var(--m3c-on-surface-variant);
  }

  .error {
    color: var(--m3c-error);
  }
</style>
