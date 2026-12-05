<script lang="ts">
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { session } from "$lib/state/session.svelte";
import { userInitials } from "$lib/userMenu";
import { appRoutes } from "../routes.js";
let collapsed = $state(false);
function currentPage(route: string): Boolean {
  console.log(page.url.pathname);
  return route === page.url.pathname;
}

// Dropdown opened by clicking on the user at the bottom of the menu (SS-209)
let userMenuOpen = $state(false);
let userFooter = $state<HTMLElement>();
let userButton = $state<HTMLButtonElement>();

function toggleUserMenu() {
  userMenuOpen = !userMenuOpen;
}

// Closes the dropdown when the user clicks anywhere outside of it
function closeOnClickOutside(event: MouseEvent) {
  if (userMenuOpen && !userFooter?.contains(event.target as Node)) {
    userMenuOpen = false;
  }
}

// Closes the dropdown with the Escape key and gives the focus back to the user
function closeOnEscape(event: KeyboardEvent) {
  if (userMenuOpen && event.key === "Escape") {
    userMenuOpen = false;
    userButton?.focus();
  }
}

// Forgets the logged in user and goes back to the login page
async function logOut() {
  userMenuOpen = false;
  session.username = "";
  await goto("/login");
}
</script>

<svelte:window onclick={closeOnClickOutside} onkeydown={closeOnEscape} />

<main>
  <nav class="sidebar sidebar-expanded" aria-label="Main Navigation">
    <div class="sidebar-header">
      <div class="brand-logo">
        <!-- this is the brand logo -->
        <div class="brand-icon">
          <svg
            viewBox="0 0 24 24"
            width="18"
            height="18"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
          >
            <rect x="3" y="3" width="7" height="7" rx="1" />
            <rect x="14" y="3" width="7" height="7" rx="1" />
            <rect x="14" y="14" width="7" height="7" rx="1" />
            <rect x="3" y="14" width="7" height="7" rx="1" />
          </svg>
        </div>
        <div class="brand-info">
          <div class="brand-title">Soteria</div>
          <div class="brand-subtitle">Management system</div>
        </div>
      </div>
      <button class="btn-collapse" aria-label="Toggle rail">&laquo;</button>
    </div>

    <ul class="nav-list">
      {#each appRoutes as route}
        <li>
          <a
            href={route.path}
            class={[
              "nav-item",
              {
                "nav-item active": currentPage(route.path),
              },
            ]}
          >
            <span class="nav-label">{route.name}</span>
            <span class="nav-badge">142</span>
          </a>
        </li>
      {/each}
    </ul>

    <div class="sidebar-footer" bind:this={userFooter}>
      {#if userMenuOpen}
        <div class="user-menu" id="user-menu" role="menu" aria-label="Account">
          <div class="user-menu-header">
            <span class="user-menu-label">Signed in as</span>
            <span class="user-menu-name">{session.username}</span>
          </div>
          <button
            class="user-menu-item user-menu-logout"
            role="menuitem"
            onclick={logOut}
          >
            <svg
              viewBox="0 0 24 24"
              width="16"
              height="16"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
              <polyline points="16 17 21 12 16 7" />
              <line x1="21" y1="12" x2="9" y2="12" />
            </svg>
            Log out
          </button>
        </div>
      {/if}

      <button
        class="user-chip"
        aria-haspopup="menu"
        aria-expanded={userMenuOpen}
        aria-controls="user-menu"
        bind:this={userButton}
        onclick={toggleUserMenu}
      >
        <span class="user-avatar">{userInitials(session.username)}</span>
        <span class="user-details">
          <span class="user-name">{session.username}</span>
        </span>
        <svg
          class="user-chip-chevron"
          viewBox="0 0 24 24"
          width="16"
          height="16"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <polyline points="18 15 12 9 6 15" />
        </svg>
      </button>
    </div>
  </nav>
</main>
