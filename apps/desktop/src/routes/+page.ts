// "/" has no page (no Home item): logged out it opens login, logged in it
// opens service orders, so login does not loop back to itself.
import { redirect } from "@sveltejs/kit";
import { session } from "$lib/state/session.svelte";
import type { PageLoad } from "./$types";

export const load: PageLoad = () => {
  redirect(307, session.username === "" ? "/login" : "/ServiceOrder");
};
