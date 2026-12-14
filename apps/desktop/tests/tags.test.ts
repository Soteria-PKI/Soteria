// Tests for tag rules of inventory forms (SS-262).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  cleanTags,
  rowKey,
  tagKey,
  tagOwner,
  tagsByRow,
  tagsSnapshot,
  typedTag,
} from "../src/lib/inventory";
import type { TagWithLinks } from "../src/lib/types/TagWithLinks";

const tag = (
  id: number,
  name: string,
  links: Partial<TagWithLinks> = {},
): TagWithLinks => ({
  id,
  name,
  items: [],
  itemBoxes: [],
  labour: [],
  assemblies: [],
  ...links,
});

test("tag names ignore case and end spaces, as Rust", () => {
  assert.equal(tagKey("  Brakes "), "brakes");
  assert.equal(tagKey("brakes"), tagKey("BRAKES"));
  assert.notEqual(tagKey("Oil change"), tagKey("Oil  change"));
});

test("clean tags are trimmed, without blanks and repeats", () => {
  assert.deepEqual(
    cleanTags([" Brakes ", "", "   ", "brakes", "Rust proof", "BRAKES "]),
    ["Brakes", "Rust proof"],
  );
  assert.deepEqual(cleanTags([]), []);
});

test("tags snapshot does not change with order or case", () => {
  assert.equal(
    tagsSnapshot(["Engine", "Brakes"]),
    tagsSnapshot(["brakes ", "ENGINE", "engine"]),
  );
  assert.notEqual(tagsSnapshot(["Engine"]), tagsSnapshot(["Engine", "Kit"]));
  assert.equal(tagsSnapshot([" "]), tagsSnapshot([]));
});

test("typed tag on blur is trimmed text or spelling of known tag", () => {
  const options = ["Brakes", "Engine"];
  assert.equal(typedTag("  Rust proof ", options, []), "Rust proof");
  assert.equal(typedTag("brakes ", options, []), "Brakes");
  assert.equal(typedTag("brake", options, []), "brake");
  assert.equal(typedTag("ENGINE", options, ["engine"]), null);
  assert.equal(typedTag("kit", [], ["Kit"]), null);
  assert.equal(typedTag("   ", options, []), null);
  assert.equal(typedTag("", options, []), null);
});

test("tag owner has shape of Rust TagOwner", () => {
  assert.deepEqual(tagOwner("item", 3), { item: 3 });
  assert.deepEqual(tagOwner("box", 3), { itemBox: 3 });
  assert.deepEqual(tagOwner("labour", 3), { labour: 3 });
  assert.deepEqual(tagOwner("assembly", 3), { assembly: 3 });
});

test("tags of each row come from links of each type", () => {
  const byRow = tagsByRow([
    tag(2, "Brake", { items: [1], itemBoxes: [1], labour: [1] }),
    tag(1, "Engine", { items: [1, 2], assemblies: [1] }),
    // Old tag with same name in another case: shown once.
    tag(3, "engine", { items: [1] }),
  ]);
  assert.deepEqual(byRow.get(rowKey("item", 1)), ["Brake", "Engine"]);
  assert.deepEqual(byRow.get(rowKey("item", 2)), ["Engine"]);
  assert.deepEqual(byRow.get(rowKey("box", 1)), ["Brake"]);
  assert.deepEqual(byRow.get(rowKey("labour", 1)), ["Brake"]);
  assert.deepEqual(byRow.get(rowKey("assembly", 1)), ["Engine"]);
  assert.equal(byRow.get(rowKey("box", 2)), undefined);
});
