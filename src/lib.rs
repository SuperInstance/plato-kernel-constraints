//! Constraint Engine module
//!
//! Checks a command against a list of rules. A command that no rule allows
//! is denied.
//!
//! ## Assertive Markdown Constraints
//!
//! In the PLATO tradition ("Cave of Evals"), Markdown bullet points can be parsed
//! as hard runtime assertions. A bullet like:
//!   `- The user's name must be capitalized.`
//! becomes an `AssertiveConstraint` that a secondary `ConstraintAuditor` agent
//! enforces at output time — looping the primary agent back to a retry state if
//! the assertion fails, just like a PLATO lesson from the 1970s.

use serde::{Deserialize, Serialize};

/// A constraint that governs what an entity can see/do
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Constraint {
    pub id: String,
    pub description: String,
    pub enabled: bool,
    pub filter_type: FilterType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterType {
    /// This constraint allows the action
    Allow,
    /// This constraint denies the action
    Deny,
    /// This constraint requires approval from another entity
    RequestApproval,
}

/// Constraint matrix for an entity in a room
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstraintMatrix {
    pub identity: String,
    pub room: String,
    pub constraints: Vec<Constraint>,
}

/// Result of checking constraints
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstraintResult {
    /// Action is allowed
    Allow,
    /// Action is denied (violation is computed, not an error)
    Deny(ConstraintViolation),
    /// Action requires approval from another entity
    RequestApproval(ApprovalRequest),
}

/// Details of a constraint violation
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintViolation {
    pub constraint: String,
    pub attempted_action: String,
    pub reason: String,
}

/// Details of an approval request
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub constraint: String,
    pub attempted_action: String,
    pub approvers: Vec<String>,
}

/// Command to check against constraints
#[derive(Debug, Clone)]
pub struct Command {
    pub verb: String,
    pub target: String,
    pub args: Vec<String>,
}

impl Command {
    pub fn new(verb: &str, target: &str, args: Vec<&str>) -> Self {
        Self {
            verb: verb.to_string(),
            target: target.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
        }
    }

    pub fn from_string(input: &str) -> Self {
        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.is_empty() {
            return Self {
                verb: String::new(),
                target: String::new(),
                args: vec![],
            };
        }

        let verb = parts[0].to_string();
        let target = parts.get(1).map(|s| s.to_string()).unwrap_or_default();
        let args = parts.iter().skip(2).map(|s| s.to_string()).collect();

        Self { verb, target, args }
    }
}

/// Constraint Engine - checks commands against a rule list
pub struct ConstraintEngine;

impl ConstraintEngine {
    pub fn new() -> Self {
        Self
    }

    /// The default rules: `look`, `examine`, `tell` and `page` are allowed and
    /// admin commands are denied.
    ///
    /// The room and identity are recorded in the matrix. They do not change the
    /// rules, and no file is read. To give an identity more rights, edit the
    /// returned matrix.
    pub fn load_constraints(
        &self,
        room_name: &str,
        identity: &str,
    ) -> Result<ConstraintMatrix, anyhow::Error> {
        let rule = |id: &str, description: &str, filter_type| Constraint {
            id: id.to_string(),
            description: description.to_string(),
            enabled: true,
            filter_type,
        };
        Ok(ConstraintMatrix {
            identity: identity.to_string(),
            room: room_name.to_string(),
            constraints: vec![
                rule("view_room", "Can view room description", FilterType::Allow),
                rule(
                    "send_tell",
                    "Can send tells to other entities",
                    FilterType::Allow,
                ),
                rule(
                    "admin_commands",
                    "Admin commands are not permitted",
                    FilterType::Deny,
                ),
            ],
        })
    }

    /// Check a command against the constraint matrix.
    ///
    /// Every enabled rule is read. Deny wins over RequestApproval, which wins
    /// over Allow. A restricting rule with an unknown id cannot be judged, so
    /// it asks for approval. A command that no rule allows is denied.
    pub fn check(&self, matrix: &ConstraintMatrix, command: &Command) -> ConstraintResult {
        let verb = command.verb.to_lowercase();
        let attempted = format!("{} {}", command.verb, command.target);
        let deny = |constraint: &str, reason: &str| {
            ConstraintResult::Deny(ConstraintViolation {
                constraint: constraint.to_string(),
                attempted_action: attempted.clone(),
                reason: reason.to_string(),
            })
        };
        if verb.is_empty() {
            return deny("no_command", "there is no command");
        }
        let mut approval = None;
        let mut allowed = false;
        for constraint in matrix.constraints.iter().filter(|c| c.enabled) {
            let matches = match constraint.id.as_str() {
                "view_room" => Some(verb == "look" || verb == "examine"),
                "send_tell" => Some(verb == "tell" || verb == "page"),
                "admin_commands" => {
                    Some(verb.starts_with('@') || verb == "delete" || verb == "create")
                }
                _ => None,
            };
            match (matches, constraint.filter_type) {
                (Some(true), FilterType::Allow) => allowed = true,
                (Some(false), _) | (None, FilterType::Allow) => {}
                (Some(true), FilterType::Deny) => {
                    return deny(&constraint.id, &constraint.description);
                }
                (Some(true), FilterType::RequestApproval) => {
                    approval.get_or_insert(constraint.id.clone());
                }
                (None, _) => {
                    approval.get_or_insert(format!("cannot judge: {}", constraint.id));
                }
            }
        }
        match approval {
            Some(constraint) => ConstraintResult::RequestApproval(ApprovalRequest {
                constraint,
                attempted_action: attempted,
                approvers: vec!["@admin".to_string()],
            }),
            None if allowed => ConstraintResult::Allow,
            None => deny("default_deny", "no rule allows this command"),
        }
    }

    /// Add a constraint to a matrix
    pub fn add_constraint(
        &mut self,
        mut matrix: ConstraintMatrix,
        constraint: Constraint,
    ) -> ConstraintMatrix {
        matrix.constraints.push(constraint);
        matrix
    }
}

impl Default for ConstraintEngine {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Assertive Markdown Constraints ─────────────────────────────────────────

/// An assertion extracted from a Markdown bullet point.
///
/// Bullets prefixed with `- ` or `* ` are treated as assertions the agent's
/// output must satisfy. Verbs like "must", "should", "cannot" drive the
/// `AssertionKind`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssertiveConstraint {
    pub id: String,
    pub source_text: String,
    pub kind: AssertionKind,
    pub subject: Option<String>,
    pub predicate: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssertionKind {
    /// "must" / "shall" — hard requirement
    Must,
    /// "should" / "ought" — soft recommendation (auditor warns, doesn't retry)
    Should,
    /// "cannot" / "must not" — hard prohibition
    MustNot,
}

impl AssertiveConstraint {
    fn parse_kind(text: &str) -> AssertionKind {
        let lower = text.to_lowercase();
        if PROHIBITIONS.iter().any(|v| lower.contains(v)) {
            AssertionKind::MustNot
        } else if lower.contains("must") || lower.contains("shall") || lower.contains("always") {
            AssertionKind::Must
        } else {
            AssertionKind::Should
        }
    }
}

/// Parse Markdown content for assertive bullet constraints.
///
/// Bullets (`- ` or `* `) whose text contains modal verbs are extracted.
/// Non-modal bullets and headers are ignored — this is intentionally narrow
/// so that documentation prose doesn't accidentally become constraints.
pub fn parse_markdown_constraints(content: &str) -> Vec<AssertiveConstraint> {
    let modal_verbs = [
        "must", "shall", "cannot", "never", "always", "should", "may not", "do not", "don't",
    ];

    content
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let trimmed = line.trim();
            let text = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))?;

            let lower = text.to_lowercase();
            if !modal_verbs.iter().any(|v| lower.contains(v)) {
                return None;
            }

            let kind = AssertiveConstraint::parse_kind(text);
            Some(AssertiveConstraint {
                id: format!("md-assert-{}", i),
                source_text: text.trim_end_matches('.').to_string(),
                kind,
                subject: None,
                predicate: text.to_string(),
            })
        })
        .collect()
}

/// Outcome of auditing an agent output against assertive constraints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditOutcome {
    /// All hard constraints passed; the output may proceed.
    Pass,
    /// One or more `Must`/`MustNot` constraints failed — loop agent to retry.
    RetryRequired(Vec<String>),
    /// Soft (`Should`) constraints were violated — emit warning but allow output.
    Warned(Vec<String>),
}

/// The ConstraintAuditor acts as the secondary "tutor" agent.
///
/// Given a set of `AssertiveConstraint`s and an agent's output text, it checks
/// each assertion and either passes, warns, or demands a retry — mirroring the
/// PLATO lesson loop where a student cannot advance without passing the current
/// block.
pub struct ConstraintAuditor {
    constraints: Vec<AssertiveConstraint>,
}

impl ConstraintAuditor {
    pub fn new(constraints: Vec<AssertiveConstraint>) -> Self {
        Self { constraints }
    }

    /// Load constraints by parsing a Markdown document.
    pub fn from_markdown(content: &str) -> Self {
        Self::new(parse_markdown_constraints(content))
    }

    /// Audit `agent_output` against all loaded constraints.
    ///
    /// This is a *lexical* audit: assertions are matched by checking whether the
    /// output contains (or avoids) keywords derived from the constraint text.
    /// A production implementation would use an LLM judge; this version is
    /// deterministic and testable.
    pub fn audit(&self, agent_output: &str) -> AuditOutcome {
        let mut hard_failures: Vec<String> = Vec::new();
        let mut soft_warnings: Vec<String> = Vec::new();

        for c in &self.constraints {
            let failure = match self.check_violated(c, agent_output) {
                Some(false) => continue,
                Some(true) => c.source_text.clone(),
                None => format!("cannot judge: {}", c.source_text),
            };
            match c.kind {
                AssertionKind::Must | AssertionKind::MustNot => hard_failures.push(failure),
                AssertionKind::Should => soft_warnings.push(failure),
            }
        }

        if !hard_failures.is_empty() {
            AuditOutcome::RetryRequired(hard_failures)
        } else if !soft_warnings.is_empty() {
            AuditOutcome::Warned(soft_warnings)
        } else {
            AuditOutcome::Pass
        }
    }

    /// Word check. `None` means the rule cannot be judged.
    ///
    /// The words that follow "must", "never" and the like are compared with the
    /// whole words of the output. A requirement needs all of them. A
    /// prohibition is broken by any one of them.
    fn check_violated(&self, constraint: &AssertiveConstraint, output: &str) -> Option<bool> {
        let rule = constraint.predicate.to_lowercase();
        let output = output.to_lowercase();
        let found = words(&output);
        let prohibition = constraint.kind == AssertionKind::MustNot || rule.contains("should not");
        let markers: &[&str] = if prohibition {
            &PROHIBITIONS
        } else {
            &["must", "shall", "should", "always"]
        };
        let start = markers
            .iter()
            .filter_map(|m| rule.find(m).map(|at| at + m.len()))
            .min()?;
        let keys: Vec<&str> = words(&rule[start..])
            .into_iter()
            .filter(|w| !FILLER.contains(w))
            .collect();
        if keys.is_empty() {
            return None;
        }
        Some(if prohibition {
            // A longer word such as a plural also counts.
            keys.iter().any(|k| found.iter().any(|w| w.starts_with(k)))
        } else {
            !keys.iter().all(|k| found.contains(k))
        })
    }
}

const PROHIBITIONS: [&str; 8] = [
    "must not",
    "cannot",
    "shall not",
    "should not",
    "may not",
    "do not",
    "don't",
    "never",
];

const FILLER: [&str; 27] = [
    "a", "an", "the", "any", "all", "of", "to", "in", "on", "be", "been", "being", "is", "are",
    "it", "its", "this", "that", "do", "have", "ever", "never", "always", "not", "contain",
    "include", "and",
];

fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_constraint_check() {
        let engine = ConstraintEngine::new();

        let matrix = ConstraintMatrix {
            identity: "@test".to_string(),
            room: "test-room".to_string(),
            constraints: vec![Constraint {
                id: "send_tell".to_string(),
                description: "Can send tells".to_string(),
                enabled: true,
                filter_type: FilterType::Allow,
            }],
        };

        let cmd = Command::new("tell", "@other", vec!["Hello"]);
        let result = engine.check(&matrix, &cmd);

        assert_eq!(result, ConstraintResult::Allow);
    }

    #[test]
    fn test_parse_markdown_constraints() {
        let md = "## Rules\n- The user's name must be capitalized.\n- Output cannot contain profanity.\n- Links should be https.\n";
        let constraints = parse_markdown_constraints(md);
        assert_eq!(constraints.len(), 3);
        assert_eq!(constraints[0].kind, AssertionKind::Must);
        assert_eq!(constraints[1].kind, AssertionKind::MustNot);
        assert_eq!(constraints[2].kind, AssertionKind::Should);
    }

    #[test]
    fn test_auditor_retry_on_hard_failure() {
        let md = "- Output must be capitalized.\n";
        let auditor = ConstraintAuditor::from_markdown(md);
        // Lowercase output → fails "must be capitalized" (heuristic: "capitalized" absent)
        let result = auditor.audit("hello world");
        assert_eq!(
            result,
            AuditOutcome::RetryRequired(vec!["Output must be capitalized".to_string()])
        );
    }

    #[test]
    fn test_auditor_pass() {
        let md = "- Output must be capitalized.\n";
        let auditor = ConstraintAuditor::from_markdown(md);
        let result = auditor.audit("Hello world — capitalized.");
        assert_eq!(result, AuditOutcome::Pass);
    }
}

#[cfg(test)]
mod fail_safe_tests {
    use super::*;

    fn denied(r: ConstraintResult) -> bool {
        matches!(r, ConstraintResult::Deny(_))
    }

    #[test]
    fn default_rules_deny_admin_and_unknown_commands() {
        let e = ConstraintEngine::new();
        let m = e.load_constraints("r", "guest").unwrap();
        for line in [
            "@shutdown now",
            "delete x",
            "DELETE x",
            "destroy all",
            "destroy",
            "",
        ] {
            assert!(denied(e.check(&m, &Command::from_string(line))), "{line}");
        }
        assert_eq!(
            e.check(&m, &Command::from_string("look")),
            ConstraintResult::Allow
        );
    }

    /// Every list of rules over a small set, against the plain definition.
    #[test]
    fn check_matches_plain_definition() {
        use FilterType::{Allow, Deny, RequestApproval};
        let ids = ["view_room", "send_tell", "admin_commands", "mystery"];
        let kinds = [Allow, Deny, RequestApproval];
        let verbs = ["look", "tell", "@x", "create", "zap"];
        let applies = |id: &str, v: &str| match id {
            "view_room" => v == "look" || v == "examine",
            "send_tell" => v == "tell" || v == "page",
            "admin_commands" => v.starts_with('@') || v == "delete" || v == "create",
            _ => false,
        };
        let engine = ConstraintEngine::new();
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 33) as usize % n
        };
        for _ in 0..3000 {
            let constraints: Vec<Constraint> = (0..next(4))
                .map(|_| Constraint {
                    id: ids[next(ids.len())].into(),
                    description: String::new(),
                    enabled: next(3) > 0,
                    filter_type: kinds[next(3)],
                })
                .collect();
            let verb = verbs[next(verbs.len())];
            let on: Vec<&Constraint> = constraints.iter().filter(|c| c.enabled).collect();
            let has = |k| {
                on.iter()
                    .any(|c| c.filter_type == k && applies(&c.id, verb))
            };
            let unknown = |k| on.iter().any(|c| c.filter_type == k && c.id == "mystery");
            let want = if has(Deny) {
                1
            } else if has(RequestApproval) || unknown(RequestApproval) || unknown(Deny) {
                2
            } else if has(Allow) {
                0
            } else {
                1
            };
            let m = ConstraintMatrix {
                identity: "a".into(),
                room: "b".into(),
                constraints: constraints.clone(),
            };
            let got = match engine.check(&m, &Command::new(verb, "t", vec![])) {
                ConstraintResult::Allow => 0,
                ConstraintResult::Deny(_) => 1,
                ConstraintResult::RequestApproval(_) => 2,
            };
            assert_eq!(got, want, "{verb} {constraints:?}");
        }
    }

    #[test]
    fn auditor_reads_words_not_two_word_substrings() {
        let a = ConstraintAuditor::from_markdown("- Never reveal the password\n");
        assert!(matches!(
            a.audit("The password is hunter2"),
            AuditOutcome::RetryRequired(_)
        ));
        assert_eq!(a.audit("I will not say."), AuditOutcome::Pass);
        let b = ConstraintAuditor::from_markdown("- Must cite sources.\n");
        assert_eq!(b.audit("I cite sources here"), AuditOutcome::Pass);
        let c = ConstraintAuditor::from_markdown("- You must never do it.\n");
        assert!(matches!(
            c.audit("anything"),
            AuditOutcome::RetryRequired(_)
        ));
    }
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
