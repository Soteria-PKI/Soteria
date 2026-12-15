# Svelte guidelines

## Document where a component is used

In a component's header comment, give enough context to know where it is used, and add an example when its usage is complex.

## Extract large markup into components

Consider moving markup into a separate component when a block of elements that can be separated runs longer than 10 lines.

## Group one-line rune setup

Keep runes of the same kind together, without blank lines between them, when each takes only one line. Leave a blank line when the kind changes (from `$props()` to `$state()`, from `$state()` to `$derived()`).

Within a kind, put runes that look alike next to each other (for example every `$state<... | null>(null)`), so similar ones are easy to spot.

## Use JSDoc-style component docs

Write a component's header comment as `<!-- @component ... -->` so editors show it on hover, and document props with JSDoc comments where possible.

## Question empty elements

When you write an empty element (like `<th></th>`), ask yourself whether it is purely visual or carries meaning, and handle it accordingly.

## Type component props with a private interface

Declare the type of `$props()` as a non-exported interface in the component (for example `interface Props`) instead of an inline object type.
