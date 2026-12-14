<script lang="ts">
import { goto } from "$app/navigation";
import { page } from "$app/state";
import Icon, { type IconName } from "$lib/components/Icon.svelte";
import { session } from "$lib/state/session.svelte";
import { userInitials } from "$lib/userMenu";
import { appRoutes } from "../routes.js";

// Collapsed = rail with icons only (D39).
let collapsed = $state(false);

// Detail pages (/purchase-orders/12, /ServiceOrder/Edit) keep their list
// item active. "/" would match every page, so Home needs an exact match.
function isActive(path: string): boolean {
  const current = page.url.pathname;
  if (path === "/") return current === "/";
  return current === path || current.startsWith(`${path}/`);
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

<nav
  class={["sidebar", collapsed ? "sidebar-collapsed" : "sidebar-expanded"]}
  aria-label="Main Navigation"
>
  <div class="sidebar-header">
    <div class="brand-logo">
      <div class="brand-icon">
        <Icon name="logo" size="md" />
      </div>
      <div class="brand-info">
        <div class="brand-title">Soteria</div>
        <div class="brand-subtitle">Management system</div>
      </div>
    </div>
    <button
      type="button"
      class="icon-btn icon-btn-outline icon-btn-sm"
      aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
      aria-expanded={!collapsed}
      onclick={() => (collapsed = !collapsed)}
    >
      <Icon name={collapsed ? "chevrons-right" : "chevrons-left"} size="md" />
    </button>
  </div>

  <ul class="nav-list">
    {#each appRoutes as route (route.path)}
      <li>
        <a
          href={route.path}
          class={["nav-item", { active: isActive(route.path) }]}
          aria-current={isActive(route.path) ? "page" : undefined}
          aria-label={collapsed ? route.name : undefined}
        >
          {#if collapsed}
            <Icon name={route.icon as IconName} size="md" />
            <span class="tooltip nav-tooltip" aria-hidden="true"
              >{route.name}</span
            >
          {:else}
            <span class="nav-label">{route.name}</span>
          {/if}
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
          <Icon name="log-out" size="md" />
          Log out
        </button>
      </div>
    {/if}

    <button
      class="user-chip"
      aria-haspopup="menu"
      aria-expanded={userMenuOpen}
      aria-controls="user-menu"
      aria-label={collapsed ? session.username : undefined}
      bind:this={userButton}
      onclick={toggleUserMenu}
    >
      <span class="user-avatar">{userInitials(session.username)}</span>
      <span class="user-details">
        <span class="user-name">{session.username}</span>
      </span>
      <span class="user-chip-chevron">
        <Icon name="chevron-up" size="md" />
      </span>
    </button>
  </div>
</nav>
