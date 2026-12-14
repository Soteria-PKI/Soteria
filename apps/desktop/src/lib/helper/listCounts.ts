// Filter tab counts of a list toolbar (design-components 3.1, search counts).
// Give it rows that match search, so each tab shows its matches.

/**
 * Number of rows per tab. Tab `all` counts every row; a tab without rows is 0.
 * Example: tabCounts(matches, ["All", 1, 2], "All", (row) => row.status).
 */
export function tabCounts<T, K>(
  rows: T[],
  tabs: K[],
  all: K,
  tabOf: (row: T) => K,
): Map<K, number> {
  const counts = new Map<K, number>();
  for (const tab of tabs) counts.set(tab, 0);
  for (const row of rows) {
    const tab = tabOf(row);
    counts.set(tab, (counts.get(tab) ?? 0) + 1);
  }
  counts.set(all, rows.length);
  return counts;
}
