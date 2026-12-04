// Account that is logged in. The username is empty when nobody is logged in.
// It is reset every time the application is closed.
export const session = $state({
  username: "",
});
