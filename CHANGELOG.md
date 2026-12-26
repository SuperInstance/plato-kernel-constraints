# Changelog

## 0.2.0

Release date: see crates.io.

### Changed (breaking)
- A command that no rule allows is denied.
- The admin deny rule is on by default. Deny wins over allow. An unknown restricting rule asks for approval.
- The audit compares whole words and says when it cannot judge a rule.

### Fixed
- A one-word command no longer panics.
