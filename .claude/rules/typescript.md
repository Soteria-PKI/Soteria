# TypeScript guidelines

## Avoid ternaries inside objects

Avoid ternary operations, especially inside an object where other values are being set. Anything that can't be understood at a glance MUST stay outside of the object: compute it beforehand.

## Use IIFEs sparingly

Use immediately invoked function expressions (IIFEs) as little as possible. Prefer plain conditions written as guards, then compute the remaining values once you know the iteration isn't skipped.

## Prefer explicit conditions over chained nullish coalescing

When chained `??` (or a placeholder fallback such as `?? -1`) makes a line hard to read, write it as multiple explicit conditions instead.

## Order imports: values first, then types

Start with regular imports, then put the `import type` lines after them. Split mixed imports (`import { SlotAvailability, type SlotOption }`) into a regular import and a type import.

## Use enums for sets of string values

Instead of writing a union of string literals directly (`"approved" | "pending"`), declare a string enum and derive the union from its values with a template literal type (`` `${AppointmentStatus}` ``). Compare and assign with the enum members (`AppointmentStatus.Pending`), not raw strings.

## Assign in a switch, then return once

When a switch picks a value, assign it to a variable in each `case` and return it once after the switch, instead of returning from every `case`. Give the variable a sensible starting value: TypeScript doesn't treat `case`s on enum members as covering a string union, so returning from each `case` fails type-checking ("Function lacks ending return statement").

## Extract large callbacks into named functions

When an inline callback (for example the one given to `.map()`) grows beyond a few lines, move it into a standalone named function, for readability and potential reuse.

## Explicit return types

When a function returns something other than `void`, you MUST specify its return type. For async functions, that means `Promise<T>`. Leaving out `void` and `Promise<void>` is fine.

## Use camelCase for component callbacks

Name user-defined callback props on components in camelCase (for example `onApprove`, not `onapprove`).
