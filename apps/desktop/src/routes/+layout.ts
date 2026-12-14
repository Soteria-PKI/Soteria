// Tauri doesn't have a Node.js server to do proper SSR
// so we use adapter-static with a fallback to index.html to put the site in SPA mode
// See: https://svelte.dev/docs/kit/single-page-apps
// See: https://v2.tauri.app/start/frontend/sveltekit/ for more info
import { redirect } from "@sveltejs/kit";
import { accountPaths } from "$lib/routes.js";
import { session } from "$lib/state/session.svelte";
import type { LayoutLoad } from "./$types";

export const ssr = false;

// Sends the user to the login page when they open any other page without
// being logged in.
export const load: LayoutLoad = ({ url }) => {
  // url.pathname is always read (even when someone is logged in) so SvelteKit
  // runs this check again on every page change. Otherwise, after logging out,
  // the "Back" button could show a page without being logged in.
  // Account pages (login, register) can be opened without being logged in.
  const isPublicPage = accountPaths.includes(url.pathname);

  if (session.username === "" && !isPublicPage) {
    redirect(307, "/login");
  }
};
