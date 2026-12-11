// Logic of the user menu at the bottom of the side menu (SS-209).

// Letters shown in the avatar of the logged in user:
// "branis" -> "BR", "branis nezlioui" or "branis.nezlioui" -> "BN".
// Returns "?" when nobody is logged in.
export function userInitials(username: string): string {
  const words = username
    .trim()
    .split(/[\s._-]+/)
    .filter((word) => word !== "");

  if (words.length === 0) return "?";

  // [...word] splits by character, so accented letters are kept whole.
  const letters = words.length === 1
    ? [...words[0]].slice(0, 2)
    : [[...words[0]][0], [...words[1]][0]];

  return letters.join("").toUpperCase();
}
