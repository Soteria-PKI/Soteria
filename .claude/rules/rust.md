# Rust guidelines

## Prefer structs over free-floating functions

When several functions serve the same feature, make them methods of a struct (for example `AppointmentScheduler`), so the feature is easy to find. Split its `impl` blocks across files that each group similar methods, and keep each file's tests next to its methods.

## Link items in rustdoc

When a doc comment mentions another item, link to it with an intra-doc link (``[`SLOT_FORMAT`]``, ``[`AppointmentScheduler::check_availability`]``) instead of plain backticks, so readers can jump to it.

## Keep tests next to what they test

Tests sit in the same file as the code they test. When several tests repeat the same setup, move it into a function inside the test module.

## Split long tests into named steps

When a test's setup takes many lines, move each step into a helper function named after what it does (for example `create_service`, `pending_appointments`, `approve_as_staff`), so the test reads as a short list of steps.

## Document why a value can be missing or fail

- On a function returning `Result`, add an `# Errors` section saying which errors it returns and when, even when the database is the only thing that can fail.
- On a function returning `Option` (or `Result<Option<T>, _>`), say when it returns `None`.
- On an `Option` field, say why the value might not exist (for example "`None` until a staff member approves or rejects the appointment"). When every field is optional for the same reason, such as in an update, say it once on the struct.

## Keep `mod.rs` to module declarations and re-exports

A `mod.rs` file MUST NOT contain any implementation, tests, functionality or constants: only module declarations (`mod x;`), glob re-exports (`pub use x::*;`) and the module's documentation. Put a struct in its own file named after it (for example `AppointmentScheduler` in `scheduler/appointment_scheduler.rs`), together with its constants.

When a folder is named after its main type, that type still gets its own file (`busy_slot/busy_slot.rs`), and the folder's `mod.rs` re-exports it so paths outside don't change.
