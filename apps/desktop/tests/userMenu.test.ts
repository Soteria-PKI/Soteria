// Tests for the logic of the user menu in the side menu (SS-209).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import { userInitials } from "../src/lib/userMenu";

test("one word gives its first two letters", () => {
  assert.equal(userInitials("branis"), "BR");
});

test("two words give the first letter of each word", () => {
  assert.equal(userInitials("Branis Nezlioui"), "BN");
  assert.equal(userInitials("branis.nezlioui"), "BN");
  assert.equal(userInitials("branis_nezlioui"), "BN");
  assert.equal(userInitials("branis-nezlioui"), "BN");
});

test("only the first two words are used", () => {
  assert.equal(userInitials("anne marie dubois"), "AM");
});

test("spaces around the username are ignored", () => {
  assert.equal(userInitials("  nikola  "), "NI");
});

test("accented letters are kept", () => {
  assert.equal(userInitials("émile"), "ÉM");
});

test("a one letter username gives one letter", () => {
  assert.equal(userInitials("x"), "X");
});

test("nobody logged in gives a question mark", () => {
  assert.equal(userInitials(""), "?");
  assert.equal(userInitials("   "), "?");
});
