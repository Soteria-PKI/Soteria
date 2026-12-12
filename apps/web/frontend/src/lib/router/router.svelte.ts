import { CUSTOMER_ROUTES, Route } from "./Route";

/**
 * Tracks the current page from the URL, using the browser's history so the back button and
 * reloading keep working.
 *
 * @example
 * ```svelte
 * <Button onclick={() => router.navigate(Route.Staff)}>Staff</Button>
 * ```
 */
class Router {
  route = $state<Route>(Router.fromPath(window.location.pathname));

  /** Whether the page is one of the public pages for customers, shown without logging in. */
  isCustomerRoute = $derived(CUSTOMER_ROUTES.includes(this.route));

  constructor() {
    window.addEventListener("popstate", () => {
      this.route = Router.fromPath(window.location.pathname);
    });
  }

  /** Goes to `route`, with an optional query string such as `?number=RDV-000001`. */
  navigate(route: Route, search = "") {
    const url = `${route}${search}`;
    if (url === `${window.location.pathname}${window.location.search}`) return;

    window.history.pushState(null, "", url);
    this.route = route;
  }

  /** The route at `path`, or the booking page for any unknown path. */
  private static fromPath(path: string): Route {
    const routes: string[] = Object.values(Route);
    if (!routes.includes(path)) {
      return Route.Booking;
    }

    return path as Route;
  }
}

export const router = new Router();
