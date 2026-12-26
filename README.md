# plato-kernel-constraints

Constraint engine extracted from plato-kernel — first-person permission filtering with assertive markdown constraints.

It checks commands against a rule list that you hold, and checks text for words. It does not authenticate anyone, read rule files or understand meaning.

Extracted from the plato-kernel constraint_engine module as a standalone publishable crate.

## Install

```sh
cargo add plato-kernel-constraints
```

## What It Does

**Two core components:**

### 1. ConstraintEngine — Permission Filtering
Entities in PLATO rooms have permission matrices that govern what they can see and do. The `ConstraintEngine` checks commands against these matrices. A command that no rule allows is denied. Deny wins over approval, and approval wins over allow.

`load_constraints` returns the same default rules for every identity and room.

- `Allow` — action is permitted
- `Deny` — action is blocked with a `ConstraintViolation`
- `RequestApproval` — action requires approval from designated approvers

```rust
use plato_kernel_constraints::{Command, ConstraintEngine, ConstraintResult};

let engine = ConstraintEngine::new();
let matrix = engine.load_constraints("garden", "@visitor").unwrap();

let look = engine.check(&matrix, &Command::from_string("look fern"));
assert_eq!(look, ConstraintResult::Allow);

let shutdown = engine.check(&matrix, &Command::from_string("@shutdown now"));
assert!(matches!(shutdown, ConstraintResult::Deny(_)));
```

### 2. ConstraintAuditor — Assertive Markdown

Parse Markdown bullet points as runtime assertions. Inspired by the PLATO lesson loop (1970s) where students couldn't advance without passing the current block.

```rust
use plato_kernel_constraints::{ConstraintAuditor, AuditOutcome};

let markdown = r#"
## Rules
- The user's name must be capitalized.
- Output cannot contain profanity.
- Links should be https.
"#;

let auditor = ConstraintAuditor::from_markdown(markdown);

// Lowercase output fails "must be capitalized" → RetryRequired
assert!(matches!(auditor.audit("hello world"), AuditOutcome::RetryRequired(_)));

// Both hard rules hold, and the https recommendation is met
let ok = auditor.audit("Hello World, capitalized, see https://example.org");
assert_eq!(ok, AuditOutcome::Pass);
```

## Assertion Kinds

| Kind | Trigger | Behavior |
|------|---------|----------|
| `Must` | "must", "shall", "always" | Hard requirement — retry on failure |
| `MustNot` | "cannot", "must not", "never" | Hard prohibition — retry on violation |
| `Should` | "should", "ought" | Soft recommendation — warn but allow |

The audit matches words. It reads the words after "must", "never" and the like. A requirement needs all of them in the output. A prohibition is broken by any one of them, so it can flag harmless text. It can also miss a rule broken in other words: "cannot contain profanity" only looks for the word "profanity". A rule with no usable word is reported as "cannot judge". Only `-` and `*` bullets with such a modal are read; text with none passes.

## Design Philosophy

This is constraint theory applied to agent governance. No omniscience — entities see only what permissions allow. The PLATO tradition of "Cave of Evals" lives here: assertions are not suggestions, they are constraints that shape behavior.

## Version history

- 0.2.0 (see crates.io): commands that no rule allows are denied; the admin deny rule is on; the audit compares whole words; a one-word command no longer panics.
- 0.1.0: first release.

## License

MIT
