// Tests for fuzzy search of list toolbars (SS-261).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  editDistance,
  fuzzyFilter,
  fuzzyMatch,
  normalize,
} from "../src/lib/fuzzy";

test("normalize removes case and accents", () => {
  assert.equal(normalize("Écrou Fréin ÀÇ"), "ecrou frein ac");
});

test("editDistance counts add, remove, change and swap as 1", () => {
  assert.equal(editDistance("brake", "brake"), 0);
  assert.equal(editDistance("brake", "brakes"), 1);
  assert.equal(editDistance("brake", "brke"), 1);
  assert.equal(editDistance("brake", "brage"), 1);
  assert.equal(editDistance("brake", "brkae"), 1);
  assert.equal(editDistance("", "abc"), 3);
});

test("empty or blank query matches all", () => {
  assert.equal(fuzzyMatch("", ["Brake Pad"]), true);
  assert.equal(fuzzyMatch("   ", []), true);
});

test("part of a word matches, case and accents do not count", () => {
  assert.equal(fuzzyMatch("PAD", ["Brake Pad Replacement"]), true);
  assert.equal(fuzzyMatch("place", ["Brake Pad Replacement"]), true);
  assert.equal(fuzzyMatch("ecrou", ["Écrou de roue"]), true);
  assert.equal(fuzzyMatch("Écrou", ["ecrou de roue"]), true);
});

test("words match in any order and in any field", () => {
  assert.equal(fuzzyMatch("pad brake", ["Brake Pad Replacement"]), true);
  assert.equal(fuzzyMatch("acme filter", ["Oil filter", "Acme Supplies"]), true);
  assert.equal(fuzzyMatch("acme wiper", ["Oil filter", "Acme Supplies"]), false);
});

test("text across words matches as typed", () => {
  assert.equal(fuzzyMatch("po-12", ["PO-1203"]), true);
  assert.equal(fuzzyMatch("pad repl", ["Brake Pad Replacement"]), true);
});

test("one typo matches in words of 4 to 7 letters", () => {
  assert.equal(fuzzyMatch("brkae", ["Brake Fluid Flush"]), true);
  assert.equal(fuzzyMatch("flsh", ["Brake Fluid Flush"]), true);
  assert.equal(fuzzyMatch("fluod", ["Brake Fluid Flush"]), true);
  assert.equal(fuzzyMatch("brkea", ["Brake Fluid Flush"]), false);
});

test("typo match is on start of a text word", () => {
  assert.equal(fuzzyMatch("brak", ["Brakes and rotors"]), true);
  assert.equal(fuzzyMatch("rotr", ["Brakes and rotors"]), true);
  assert.equal(fuzzyMatch("otrs", ["Brakes and rotors"]), false);
});

test("two typos match from 8 letters", () => {
  assert.equal(fuzzyMatch("replcaemnt", ["Brake Pad Replacement"]), true);
  assert.equal(fuzzyMatch("rplcement", ["Brake Pad Replacement"]), true);
  assert.equal(fuzzyMatch("rplcemnt", ["Brake Pad Replacement"]), false);
  assert.equal(fuzzyMatch("replcment", ["Brake Pad Replacement"]), true);
});

test("short words and words with digits need an exact part", () => {
  assert.equal(fuzzyMatch("pda", ["Brake Pad"]), false);
  assert.equal(fuzzyMatch("1204", ["PO-1203"]), false);
  assert.equal(fuzzyMatch("1203", ["PO-1203"]), true);
});

test("numbers, null and undefined fields are allowed", () => {
  assert.equal(fuzzyMatch("42", [42, null, undefined]), true);
  assert.equal(fuzzyMatch("oil", [null, "Oil change", undefined]), true);
  assert.equal(fuzzyMatch("oil", [null, undefined]), false);
});

test("fuzzyFilter keeps matching items in their order", () => {
  const items = [
    { name: "Brake Pad Replacement", vendor: "Acme" },
    { name: "Oil Change", vendor: "Garage Direct" },
    { name: "Brake Fluid Flush", vendor: "Garage Direct" },
  ];
  const names = (query: string) =>
    fuzzyFilter(items, query, (i) => [i.name, i.vendor]).map((i) => i.name);
  assert.deepEqual(names("brake"), [
    "Brake Pad Replacement",
    "Brake Fluid Flush",
  ]);
  assert.deepEqual(names("garage brkae"), ["Brake Fluid Flush"]);
  assert.deepEqual(names(""), items.map((i) => i.name));
  assert.deepEqual(names("wiper"), []);
});

test("letters such as ß, ø, ł and non-Latin letters stay inside a word", () => {
  assert.equal(fuzzyMatch("großhndel", ["Großhandel Müller"]), true);
  assert.equal(fuzzyMatch("smørbrod", ["Smørbrød"]), true);
  assert.equal(fuzzyMatch("łozyko", ["Łożysko koła"]), true);
  assert.equal(fuzzyMatch("тормаз", ["Тормозные колодки"]), true);
});

test("punctuation and white space end a text word", () => {
  assert.equal(fuzzyMatch("frnt", ["Pad (front)"]), true);
  assert.equal(fuzzyMatch("rotr", ["Brakes,rotors"]), true);
});

test("a hyphen counts as a space", () => {
  assert.equal(fuzzyMatch("brake-pads", ["Brake pads"]), true);
  assert.equal(fuzzyMatch("brake pads", ["Brake-pads"]), true);
  assert.equal(fuzzyMatch("pads-brake", ["Brake pads"]), true);
});
