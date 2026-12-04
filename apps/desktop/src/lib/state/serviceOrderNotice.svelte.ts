// Stock warnings from the last service order change. The edit page sets them
// before going back to the list, which shows them in its toolbar.
export const soNotice = $state({
  warnings: [] as string[],
});
