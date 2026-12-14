// List rows with class "row-clickable" open their detail page on click or
// on Enter. Links, buttons and fields inside a row keep their own action.
import { goto } from "$app/navigation";

const CONTROLS = "a, button, input, select, textarea, label";

export function rowClick(event: MouseEvent, href: string) {
  const target = event.target;
  if (target instanceof Element && target.closest(CONTROLS)) return;
  goto(href);
}

/** Enter on a focused row; Enter on a link inside it opens link only. */
export function rowKey(event: KeyboardEvent, href: string) {
  if (event.key === "Enter" && event.target === event.currentTarget)
    goto(href);
}
