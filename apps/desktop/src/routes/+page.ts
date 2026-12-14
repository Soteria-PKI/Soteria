// "/" shows login page (plan 007 decision 4). After login, "/" opens
// purchase orders, so login does not loop back to itself.
import { redirect } from "@sveltejs/kit";
import { session } from "$lib/state/session.svelte";
import type { PageLoad } from "./$types";

export const load: PageLoad = () => {
  redirect(307, session.username === "" ? "/login" : "/purchase-orders");
};
