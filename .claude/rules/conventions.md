# General conventions

## Document where enum variants come from

For an enum whose values are produced somewhere (such as an error or a conflict), document on the enum, and on each variant, what produces it and when, so a reader knows how the value can be obtained.

## Name booleans with `is` or `are`

Boolean values should start with `is` or `are` (for example `isApproved`, `areAllPending`, `is_client`).

## Group related object keys & fields

Group keys and fields that serve a similar purpose together (for example `status` and `when`). Keys that don't belong to any group can be grouped together.

Consider how keys and fields relate to each other: a value and the error explaining why it is missing (for example `slots` and `slotsError`) belong together, since one doesn't exist without the other.

## Prefer vertical code

Prefer code that reads top to bottom over long lines. When a statement is long to read, spread it across lines: for example, give a long `if` braces and put its body on its own line instead of writing `if (...) return ...;` on one line.

## One unit per file

A type that can be thought of as a unit on its own (a struct or enum such as `TimeSlot` or `ScheduleConflict`) gets its own file. Put types that go together in a shared folder named after what they share, instead of leaving them side by side in a larger one:

- a request and its result (`appointment_request/`);
- a type and the query that lists it (`busy_slot/`);
- a type and what is sent to create or change it (`staff_account/`);
- what does the work and the errors it produces (`scheduling/`).

## Name variables for readers elsewhere in the code

A name must be clear without the lines that set it, since it is read further down too. Prefer `requestNumber` over `request` when it holds a number counting requests.

## Space out code after a guard

Leave a blank line after an early-return guard (`if (...) return;`), so the code that follows it stands out.

## Separate setup from actions

Leave a blank line between assigning values (setup) and the code that does things with them, such as calls that change state.

In longer code, such as a test's setup, also leave a blank line between steps that do different things (creating the services, requesting the appointments, approving them).

## Space out long statements

Leave a blank line before an assignment that spans several lines when a different one comes right before it, so it doesn't blend in.
