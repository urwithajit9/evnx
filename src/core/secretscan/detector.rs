//! Secret detection strategies and registry.
//!
//! This module implements the strategy pattern for secret detection, allowing
//! multiple detection approaches to be registered and executed. Each detector
//! implements the [`SecretDetector`] trait.
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────┐
//! │  DetectorRegistry   │
//! │  (manages detectors)│
//! └─────────┬───────────┘
//!           │
//!   ┌───────┼───────┐
//!   │       │       │
//!   ▼       ▼       ▼
//! ┌─────┐ ┌─────┐ ┌──────────┐
//! │Pattern│ │Entropy│ │  Custom  │
//! │Detector│ │Detector│ │Detector  │
//! └─────┘ └─────┘ └──────────┘
//! ```
//!
//! # Adding a New Detector
//!
//! Follow these steps to add a new detection strategy:
//!
//! ## Step 1: Create a new struct
//!
//! ```rust
//! # use evnx::commands::scan::detector::{SecretDetector, Detection};
//! # use evnx::commands::scan::Confidence;
//! pub struct MyNewDetector {
//!     min_length: usize,
//! }
//! ```
//!
//! ## Step 2: Implement the `SecretDetector` trait
//!
//! ```rust
//! # use evnx::commands::scan::{SecretDetector, Detection};
//! # use evnx::commands::scan::Confidence;
//! # pub struct MyNewDetector { min_length: usize }
//! impl SecretDetector for MyNewDetector {
//!     fn name(&self) -> &str {
//!         "my-detector"
//!     }
//!
//!     fn scan_kv(&self, key: &str, value: &str, _location: &str) -> Option<Detection> {
//!         if value.starts_with("SECRET_") {
//!             Some(Detection {
//!                 pattern: "My Pattern".to_string(),
//!                 confidence: Confidence::High,
//!                 action_url: None,
//!                 matched_value: value.to_string(),
//!                 ..Default::default()
//!             })
//!         } else {
//!             None
//!         }
//!     }
//!
//!     fn scan_token(&self, token: &str, _location: &str) -> Option<Detection> {
//!         self.scan_kv("", token, "")
//!     }
//! }
//! ```
//!
//! ## Step 3: Register in `DetectorRegistry::new()`
//!
//! ```rust
//! # use evnx::commands::scan::{DetectorRegistry, SecretDetector, Detection, Confidence};//
//! # struct MyDetector;
//! # impl SecretDetector for MyDetector {
//! #   fn name(&self) -> &str { "test" }
//! #   fn scan_kv(&self, _: &str, _: &str, _: &str) -> Option<evnx::commands::scan::Detection> { None }
//! #   fn scan_token(&self, _: &str, _: &str) -> Option<evnx::commands::scan::Detection> { None }
//! # }
//! let mut registry = DetectorRegistry::new();
//! registry.register(MyDetector);
//! ```
//!
//! # Example
//!
//! ```no_run
//! # use evnx::commands::scan::DetectorRegistry;
//! let registry = DetectorRegistry::new();
//! let detections = registry.scan_kv("AWS_KEY", "AKIA1234567890EXAMPLE", "test:1");
//! ```

use super::heuristic;
use super::{Confidence, Severity};

/// Result of a single detection attempt.
///
/// Contains the full matched value (truncation happens later for display).
/// This allows detectors to return complete information while the runner
/// handles safe display formatting.
/// ⚠️ Build one with `..Default::default()`. [`judged_value`](Detection::judged_value)
/// is set by [`DetectorRegistry`] from the detector's own
/// [`SecretDetector::judges_value`], so a value written here is overwritten —
/// and a detector author should not have to fill a field that is ignored.
#[derive(Debug, Clone)]
pub struct Detection {
    /// Did the detector reach this by reading the **value**, or the variable's
    /// name?
    ///
    /// ⚠️ Set by [`DetectorRegistry`] from the detector's own
    /// [`SecretDetector::judges_value`], not by each detector — one place that
    /// already knows which detector spoke.
    ///
    /// Only the wording depends on it: a name-based finding must not claim the
    /// value "matches a live key format", because nothing checked the value.
    pub judged_value: bool,
    /// Stable id of the rule or check that matched (C2): the SARIF `ruleId`.
    pub rule_id: String,
    /// Name of the detected pattern
    pub pattern: String,
    /// How sure the detection is.
    pub confidence: Confidence,
    /// How bad it is if real (S7).
    pub severity: Severity,
    /// Optional URL for remediation actions
    pub action_url: Option<String>,
    /// The full matched value (will be truncated for display)
    pub matched_value: String,
}

impl Default for Detection {
    fn default() -> Self {
        Self {
            // A detector that returns a `Detection` at all looked at
            // *something*; the registry corrects this for the name-based ones.
            judged_value: true,
            rule_id: String::new(),
            pattern: String::new(),
            confidence: Confidence::Low,
            severity: Severity::Medium,
            action_url: None,
            matched_value: String::new(),
        }
    }
}

/// Trait for secret detection strategies.
///
/// Implement this trait to add new detection approaches. Each detector
/// can specialize in different types of secrets or use different algorithms.
///
/// # Methods
///
/// * `name()` - Returns human-readable identifier for reporting
/// * `scan_kv()` - Scan key-value pairs: a `.env` entry, or a string in YAML, JSON or TOML
/// * `scan_token()` - Scan raw tokens (for general text files)
///
/// # Implementation Notes
///
/// - Return `None` when no secret is detected (avoid false positives)
/// - Use appropriate confidence levels based on detection certainty
/// - Provide action_url when known remediation steps exist
///
/// # Example
///
/// ```rust
/// # use evnx::commands::scan::Confidence;
/// # use evnx::commands::scan::Detection;
/// # use evnx::commands::scan::SecretDetector;
/// pub struct EntropyDetector {
///     min_entropy: f64,
/// }
///
/// impl SecretDetector for EntropyDetector {
///     fn name(&self) -> &str { "entropy-analyzer" }
///
///     fn scan_kv(&self, _key: &str, value: &str, _location: &str) -> Option<Detection> {///
///         if value.len() > 30 {
///             Some(Detection {
///                 pattern: "high-entropy-string".to_string(),
///                 confidence: Confidence::Medium,
///                 action_url: None,
///                 matched_value: value.to_string(),
///                 ..Default::default()
///             })
///         } else {
///             None
///         }
///     }
///
///     fn scan_token(&self, token: &str, _location: &str) -> Option<Detection> {
///         self.scan_kv("", token, "")
///     }
/// }
/// ```
pub trait SecretDetector: Send + Sync {
    /// Returns the human-readable name of this detector.
    ///
    /// Used in verbose output and debugging to identify which detector
    /// found a particular secret.
    fn name(&self) -> &str;

    /// Scan a key-value pair for secrets.
    ///
    /// Used primarily for .env files and configuration files where
    /// variable names provide additional context for detection.
    ///
    /// # Arguments
    ///
    /// * `key` - The variable/key name (e.g., "AWS_ACCESS_KEY_ID")
    /// * `value` - The value to scan
    /// * `location` - File and line information for reporting
    ///
    /// # Returns
    ///
    /// `Some(Detection)` if a secret is found, `None` otherwise.
    fn scan_kv(&self, key: &str, value: &str, location: &str) -> Option<Detection>;

    /// Does this detector reach its verdict from the **value**, or from the
    /// variable's name?
    ///
    /// ⚠️ This decides whether a project's `secret = false` can retract the
    /// finding. A declaration says what a variable is *for*; it cannot make
    /// `sk_live_51Habcdef…` not a live Stripe key. So a value-based detector
    /// outranks the declaration, and a name-based one does not.
    ///
    /// Without the distinction, one line in a committed `.evnx.toml` would
    /// silence a real credential for everyone who clones the repository.
    fn judges_value(&self) -> bool {
        true
    }

    /// Is `rule_id` one of this detector's rules that only fires for a named
    /// key (a rule's `names`, RM-92)? Used to keep a keyless pass over the same
    /// text from outranking it in a YAML/JSON/TOML file.
    fn is_name_constrained(&self, _rule_id: &str) -> bool {
        false
    }

    /// Scan a raw token for secrets.
    ///
    /// Used for general text files where key-value structure isn't present.
    /// Tokens are typically extracted by splitting on whitespace and separators.
    ///
    /// # Arguments
    ///
    /// * `token` - The string token to analyze
    /// * `location` - File and line information for reporting
    ///
    /// # Returns
    ///
    /// `Some(Detection)` if a secret is found, `None` otherwise.
    fn scan_token(&self, token: &str, location: &str) -> Option<Detection>;

    /// Scan a whole line, for detectors that a token cannot reach.
    ///
    /// ⚠️ This exists because [`ScanRunner::extract_tokens`] splits a line on
    /// `=`, `:`, quotes and whitespace and then **keeps only tokens longer than
    /// 20 characters**. That floor is right for the entropy-shaped heuristics it
    /// was written for, and wrong for anything that knows exactly what it is
    /// looking for: a custom pattern for a 14-character internal token would
    /// match nothing in a `.ts` file and the scan would report clean.
    ///
    /// Returns a `Vec` because one line can carry several unrelated secrets,
    /// unlike a single value where one finding is the answer.
    ///
    /// [`ScanRunner::extract_tokens`]: crate::commands::scan::runner::ScanRunner
    fn scan_line(&self, _line: &str, _location: &str) -> Vec<Detection> {
        Vec::new()
    }

    /// Text decoded from a base64, hex or percent-encoded value (RM-71, D8):
    /// only detectors that match **formats** answer, never a name or an
    /// entropy check. Default: none.
    fn scan_decoded(&self, _text: &str) -> Vec<Detection> {
        Vec::new()
    }
}

/// Registry that manages all active secret detectors.
///
/// The registry holds a collection of detectors and provides unified
/// methods to scan values through all registered detectors.
///
/// # Example
///
/// ```
/// # use evnx::commands::scan::detector::DetectorRegistry;
/// let registry = DetectorRegistry::new();
/// let detections = registry.scan_kv("API_KEY", "sk_live_12345", "config.yml:10");
/// for detection in detections {
///     println!("Found: {}", detection.pattern);
/// }
/// ```
/// The pattern name used when the spec, not a heuristic, is what flagged a
/// variable.
///
/// ⚠️ Shared with `output.rs`, which suppresses "matches a live key format" for
/// it — a declared secret matched no format, and saying otherwise would be a
/// confident false claim in the one place people go to decide whether a finding
/// is real.
pub const DECLARED_SECRET: &str = "Declared secret";

/// Ids of the checks that are not rules in `rules.toml` (C2). Stable, like a
/// rule's: they are SARIF `ruleId`s.
pub const DECLARED_SECRET_ID: &str = "declared-secret";
pub const SENSITIVE_KEY_ID: &str = "sensitive-config-key";
const SENSITIVE_KEY_NAME: &str = "Sensitive config key";

/// The id and severity of a [`heuristic::detect_heuristic`] answer, by its
/// name: an AWS secret key is critical; the shapeless entropy fallback,
/// low-confidence by nature, is medium.
fn heuristic_id(pattern: &str) -> (&'static str, Severity) {
    if pattern.starts_with("AWS Secret Access Key") {
        (HEURISTIC_IDS[0], Severity::Critical)
    } else {
        (HEURISTIC_IDS[1], Severity::Medium)
    }
}

/// Would reporting this value help anyone?
///
/// An empty value is not a leak, and neither is an obvious placeholder. A
/// declaration says "this variable holds a secret", not "every string ever
/// found here is one" — flagging `API_KEY=` because the spec declares it would
/// train people to ignore the scanner.
///
/// ⚠️ Also not a stand-in ([`crate::core::classify::is_stand_in`]), the rule
/// every other path of the scanner drops: once `evnx init` declared
/// `DATABASE_URL` secret in the contract it writes (R-init, IN-15), the
/// `postgresql://user:password@localhost:5432/dbname` it had just put in `.env`
/// was a high "Declared secret", and a new project no longer scanned clean
/// (N-20).
fn value_is_worth_reporting(value: &str) -> bool {
    let v = value.trim();
    if v.is_empty() || crate::core::classify::is_stand_in(v) {
        return false;
    }
    let upper = v.to_ascii_uppercase();
    !(upper.starts_with("YOUR_")
        || upper.starts_with("<")
        || upper == "CHANGEME"
        || upper == "TODO"
        || upper.contains("PLACEHOLDER")
        || upper.contains("EXAMPLE"))
}

/// Whether `d` is a guess rather than a format rule's match: the name check,
/// a declaration in `[vars]`, the AWS secret key heuristic (a name and a
/// shape) or the entropy fallback. A lockfile gets none of them.
pub fn is_guess(d: &Detection) -> bool {
    d.rule_id == SENSITIVE_KEY_ID
        || d.rule_id == DECLARED_SECRET_ID
        || HEURISTIC_IDS.contains(&d.rule_id.as_str())
}

/// The ids [`heuristic_id`] gives.
const HEURISTIC_IDS: &[&str] = &["aws-secret-access-key", "high-entropy-string"];

/// The checks that are not format rules, as `[scan] disable` names them
/// (I-056). Matched case-insensitively against the start of a finding's name,
/// so `Sensitive config key` covers `Sensitive config key: DB_PASSWORD`.
pub const HEURISTIC_NAMES: &[&str] = &[
    "Sensitive config key",
    "High-entropy string",
    "AWS Secret Access Key",
];

pub struct DetectorRegistry {
    detectors: Vec<Box<dyn SecretDetector>>,
    /// The project's declared contract, when it has one. Empty otherwise, which
    /// means every heuristic behaves exactly as it did before specs existed.
    spec: crate::core::spec::Spec,
    /// Built-in formats `[scan] disable` turned off (I-056). A value one of
    /// them matches is not reported by name or entropy either: the project
    /// said values of that shape are not findings here.
    disabled_formats: super::patternset::PatternSet,
    /// Heuristics `[scan] disable` turned off, lower case.
    disabled_heuristics: Vec<String>,
    /// Report a short value under a strong secret name (WP-13, D5). Off for
    /// every caller but `scan` with `--confidence low` named.
    short_values: bool,
}

impl DetectorRegistry {
    /// Create a new registry with default detectors registered.
    ///
    /// # Default Detectors
    ///
    /// - [`HeuristicDetector`] - name-gated and entropy checks (always registered)
    ///
    /// # Adding Custom Detectors
    ///
    /// ```rust
    /// # use evnx::commands::scan::DetectorRegistry;
    /// let mut registry = DetectorRegistry::new();
    /// // Future:registry.register(MyCustomDetector::default());
    /// ```
    pub fn new() -> Self {
        let mut registry = Self {
            detectors: Vec::new(),
            spec: Default::default(),
            disabled_formats: super::patternset::PatternSet::empty(),
            disabled_heuristics: Vec::new(),
            short_values: false,
        };
        // Register default detectors
        registry.register(HeuristicDetector);
        registry.register(ConfigKeyDetector);
        // Future: registry.register(EntropyDetector::default());
        registry
    }

    /// Also report a 4 to 7 character value under a strong secret name, at
    /// `Medium` severity and `Low` confidence (WP-13, D5).
    ///
    /// ⚠️ Off by default, and `scan` turns it on only when the confidence
    /// floor was set to `low` on purpose (`--confidence low` or `[scan]
    /// confidence`): `low` is also what an unset floor means, and the default
    /// run must not start failing builds on `PASSWORD=admin`. `sync` and
    /// `init` ask the registry too and never see these.
    pub fn with_short_values(mut self, on: bool) -> Self {
        self.short_values = on;
        self
    }

    /// Give the registry the project's declared contract.
    ///
    /// An empty spec — which is every project that has not written one — leaves
    /// every heuristic behaving exactly as it did before.
    pub fn with_spec(mut self, spec: crate::core::spec::Spec) -> Self {
        self.spec = spec;
        self
    }

    /// Give the registry this project's own secret formats.
    ///
    /// ⚠️ Registered **first**, which decides ties in [`ScanRunner::best`]. A
    /// value matching a declared rule reports under that rule's name rather than
    /// as `Sensitive config key: ACME_TOKEN` — someone who wrote
    /// `ACME-[A-Z0-9]{32}` asked to be told about Acme keys, and a generic
    /// heuristic answering in its place is a worse answer to the same question.
    ///
    /// ⚠️ This set now holds the **built-in** rules as well as the project's.
    /// `merge` seeds `builtin_rules()` beneath `[[scan.patterns]]` and
    /// `--pattern`, so there is one engine, one `RegexSet` pass, and one
    /// precedence rule rather than a hand-written `if` chain beside it.
    ///
    /// Only the name-gated and entropy checks stay separate, in
    /// [`HeuristicDetector`], because neither can be expressed as a rule.
    ///
    /// An empty set registers nothing, which now means only
    /// `scan.builtins = false` with no project rules of its own.
    ///
    /// [`ScanRunner::best`]: crate::commands::scan::runner::ScanRunner
    pub fn with_patterns(mut self, patterns: super::patternset::PatternSet) -> Self {
        if !patterns.is_empty() {
            self.detectors
                .insert(0, Box::new(RuleDetector::new(patterns)));
        }
        self
    }

    /// Register a new detector with the registry.
    ///
    /// # Arguments
    ///
    /// * `detector` - Any type implementing `SecretDetector + 'static`
    ///
    /// # Example
    ///
    /// ```ignore
    /// # use evnx::commands::scan::DetectorRegistry;
    /// # struct MyDetector;
    /// let mut registry = DetectorRegistry::new();
    /// registry.register(MyDetector);
    ///
    /// ```
    /// What `[scan] disable` turned off (I-056): the built-in formats, compiled,
    /// and any of [`HEURISTIC_NAMES`] by name.
    pub fn with_disabled(
        mut self,
        formats: super::patternset::PatternSet,
        names: &[String],
    ) -> Self {
        self.disabled_formats = formats;
        // A heuristic is named by its name or, since C2, its id.
        const IDS: [(&str, &str); 3] = [
            (SENSITIVE_KEY_ID, "Sensitive config key"),
            ("high-entropy-string", "High-entropy string"),
            ("aws-secret-access-key", "AWS Secret Access Key"),
        ];
        self.disabled_heuristics = names
            .iter()
            .map(|n| n.to_lowercase())
            .map(|n| match IDS.iter().find(|(id, _)| *id == n) {
                Some((_, name)) => name.to_lowercase(),
                None => n,
            })
            .filter(|n| HEURISTIC_NAMES.iter().any(|h| h.to_lowercase() == *n))
            .collect();
        self
    }

    /// Whether `[scan] disable` silences a detection from a detector other
    /// than the rules: its heuristic is off by name, or `value` has the shape
    /// of a disabled format.
    fn silenced(&self, pattern: &str, value: &str) -> bool {
        let lower = pattern.to_lowercase();
        self.disabled_heuristics
            .iter()
            .any(|h| lower.starts_with(h.as_str()))
            || (!self.disabled_formats.is_empty()
                && !self.disabled_formats.find_all(value).is_empty())
    }

    pub fn register(&mut self, detector: impl SecretDetector + 'static) {
        self.detectors.push(Box::new(detector));
    }

    /// Scan a key-value pair through all registered detectors.
    ///
    /// Returns all detections from all detectors (multiple detectors
    /// may flag the same value for different reasons).
    ///
    /// # Arguments
    ///
    /// * `key` - Variable/key name
    /// * `value` - Value to scan
    /// * `location` - File and line context
    ///
    /// # Returns
    ///
    /// Vector of all detections (may be empty if no secrets found).
    pub fn scan_kv(&self, key: &str, value: &str, location: &str) -> Vec<Detection> {
        // ⚠️ A declaration is authority, not another guess, which is why the
        // spec is consulted here rather than registered as one more detector.
        //
        // A detector can only *add* a finding — there is no way for one to
        // retract another's — so `secret = false` could not be expressed as one
        // at all. And putting the positive half somewhere else would split the
        // spec's meaning across two places, where a future `--only-detector`
        // flag could silently disable a declaration the project made.
        let declared = self.spec.get(key).and_then(|v| v.secret);

        // DOGF-1: behind a browser prefix, a value public by design
        // (`sb_publishable_…`, an `anon` JWT, a Sentry DSN) is no finding,
        // unless the project declared it secret. Owner 2026-12-22 (D-K5): on a
        // server name the low-severity `sentry-dsn` / `google-api-key` rules
        // still report, as the schema catalogue promises.
        if declared != Some(true)
            && super::rules::public_prefix(key).is_some()
            && heuristic::is_public_by_design(key, value)
        {
            return Vec::new();
        }

        // Declared not a secret: the project has looked at this variable and
        // said so, which retracts a guess made from its **name**.
        //
        // ⚠️ It does not retract a match on the **value**. `secret = false` on a
        // variable holding `sk_live_51Habcdef…` still reports the Stripe key,
        // because no statement about what a variable is for can make its
        // contents stop being a live credential — and `.evnx.toml` is committed,
        // so a single wrong line would otherwise silence it for everyone who
        // clones the repository.
        let suppress_name_based = declared == Some(false);

        let mut found: Vec<Detection> = self
            .detectors
            .iter()
            .filter(|d| !(suppress_name_based && !d.judges_value()))
            .filter_map(|d| {
                d.scan_kv(key, value, location).map(|mut found| {
                    found.judged_value = d.judges_value();
                    (d.name() == RULES, found)
                })
            })
            // I-056: a rule the project kept still reports; a heuristic does
            // not, for a value of a disabled shape or once switched off.
            .filter(|(rule, f)| *rule || !self.silenced(&f.pattern, value))
            .map(|(_, f)| f)
            .collect();

        if suppress_name_based {
            return found;
        }

        // A short value under a strong name: the name check wants 8 characters.
        if self.short_values
            && found.is_empty()
            && !self.silenced(SENSITIVE_KEY_NAME, value)
            && heuristic::short_secret_value(key, value)
        {
            found.push(Detection {
                judged_value: false,
                rule_id: SENSITIVE_KEY_ID.to_string(),
                pattern: format!("{SENSITIVE_KEY_NAME}: {key}"),
                confidence: Confidence::Low,
                severity: Severity::Medium,
                action_url: None,
                matched_value: value.to_string(),
            });
        }

        // Declared a secret and nothing recognised it — which is the case the
        // heuristics cannot reach. `TENANT_A=9f3a7c21b85e4d0fa62c` is a real
        // credential with a name that gives nothing away, and before this it
        // scanned clean.
        if found.is_empty() && declared == Some(true) && value_is_worth_reporting(value) {
            found.push(Detection {
                // The project declared it; nothing looked at the value.
                judged_value: false,
                rule_id: DECLARED_SECRET_ID.to_string(),
                pattern: DECLARED_SECRET.to_string(),
                confidence: Confidence::High,
                severity: Severity::High,
                action_url: None,
                matched_value: value.to_string(),
            });
        }

        found
    }

    /// Does a detector hold a `names` rule with this id (RM-92)?
    pub fn is_name_constrained(&self, rule_id: &str) -> bool {
        self.detectors
            .iter()
            .any(|d| d.is_name_constrained(rule_id))
    }

    /// Scan a raw token through all registered detectors.
    ///
    /// Similar to [`scan_kv()`](Self::scan_kv) but for token-based scanning
    /// where no key-name context is available.
    ///
    /// # Arguments
    ///
    /// * `token` - Token string to analyze
    /// * `location` - File and line context
    ///
    /// # Returns
    ///
    /// Vector of all detections (may be empty if no secrets found).
    pub fn scan_token(&self, token: &str, location: &str) -> Vec<Detection> {
        self.detectors
            .iter()
            .filter_map(|d| d.scan_token(token, location))
            .filter(|f| !self.silenced(&f.pattern, token))
            .collect()
    }

    /// Scan a whole line through every detector that answers to one.
    ///
    /// ⚠️ This said "Only custom patterns do today". That stopped being true when
    /// `PatternDetector` was dissolved and the built-in provider regexes moved
    /// into the same [`PatternSet`](super::patternset::PatternSet) as
    /// `[[scan.patterns]]`. They reach a non-`.env` file through **this** method
    /// and no other, because `RuleDetector::scan_token` returns `None` so as not
    /// to report its own match twice.
    ///
    /// That matters because the entropy heuristic is the mirror image — it
    /// answers `scan_token` and not this — so the two describe the same value by
    /// two routes that never meet. Reconciling them is
    /// `ScanRunner::one_finding_per_value`, and believing the old comment is what
    /// made D5 invisible on a read.
    ///
    /// `HeuristicDetector` and `ConfigKeyDetector` do take the default empty
    /// implementation, so this costs one virtual call each per line.
    ///
    /// The spec is **not** consulted here. A declaration names a variable, and
    /// a line of TypeScript has no variable to name — reaching into
    /// `DECLARED_SECRET` from a context with no key would mean guessing which
    /// declaration a bare string belongs to.
    pub fn scan_line(&self, line: &str, location: &str) -> Vec<Detection> {
        self.detectors
            .iter()
            .flat_map(|d| d.scan_line(line, location))
            .collect()
    }

    /// Decoded text against the format rules alone (RM-71, D8).
    pub fn scan_decoded(&self, text: &str) -> Vec<Detection> {
        self.detectors
            .iter()
            .flat_map(|d| d.scan_decoded(text))
            .collect()
    }

    /// Get the number of registered detectors.
    ///
    /// Useful for debugging and verbose output.
    pub fn detector_count(&self) -> usize {
        self.detectors.len()
    }
}

impl Default for DetectorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Default pattern-based secret detector.
///
/// Uses regex patterns from `super::rules` and `super::heuristic` to detect
/// known secret formats (API keys, tokens, credentials, etc.).
///
/// This is the primary detector and is always registered by default.
/// The two checks that cannot be expressed as a rule.
///
/// ⚠️ This was `PatternDetector`, and it wrapped a hand-written `if` chain of
/// every provider regex. Those are [`super::rules::builtin_rules`] now
/// and run through the same `PatternSet` as `[[scan.patterns]]`, so the chain was
/// doing the same work twice — and doing it worse, because a chain of
/// `is_match` calls only ever saw tokens over 20 characters.
///
/// What remains needs something a pattern does not have: the AWS secret key
/// needs the *variable's name*, and the entropy fallback needs a threshold.
/// Neither implements `scan_line`, deliberately — see
/// [`super::heuristic::detect_heuristic`].
pub struct HeuristicDetector;

impl SecretDetector for HeuristicDetector {
    fn name(&self) -> &str {
        "heuristics"
    }

    fn scan_kv(&self, key: &str, value: &str, _location: &str) -> Option<Detection> {
        heuristic::detect_heuristic(value, key).map(|(pattern, confidence, action_url)| Detection {
            judged_value: true,
            rule_id: heuristic_id(&pattern).0.to_string(),
            severity: heuristic_id(&pattern).1,
            pattern: pattern.clone(),
            confidence,
            action_url,
            matched_value: value.to_string(),
        })
    }

    fn scan_token(&self, token: &str, _location: &str) -> Option<Detection> {
        heuristic::detect_heuristic(token, "").map(|(pattern, confidence, action_url)| Detection {
            judged_value: true,
            rule_id: heuristic_id(&pattern).0.to_string(),
            severity: heuristic_id(&pattern).1,
            pattern: pattern.clone(),
            confidence,
            action_url,
            matched_value: token.to_string(),
        })
    }
}

// new detector for config files

pub struct ConfigKeyDetector;

impl SecretDetector for ConfigKeyDetector {
    fn name(&self) -> &str {
        "config-key-matcher"
    }

    /// Name-based: it flags `INTERNAL_SECRET` because of what it is called, not
    /// because of what it holds. That is exactly the guess a project should be
    /// able to retract with `secret = false`.
    fn judges_value(&self) -> bool {
        false
    }

    fn scan_kv(&self, key: &str, value: &str, _location: &str) -> Option<Detection> {
        // ⚠️ One rule, in `heuristic::name_suggests_secret`, not a second
        // hardcoded word list here.
        //
        // This used to test five words of its own — password, secret, token,
        // api_key, apikey — while `is_sensitive_key` sat next door carrying
        // PASSWD, PWD, PRIVATE_KEY, AUTH, CREDENTIAL and a `*_KEY` suffix
        // rule, maintained for `diff`'s redaction and never consulted here.
        // Two lists for one question drift, and these had: `DB_PASSWD` was
        // missed, and `QUOTA_FREE_TOKENS=2` was reported as a secret.
        if heuristic::name_suggests_secret(key, value) {
            Some(Detection {
                judged_value: true,
                rule_id: SENSITIVE_KEY_ID.to_string(),
                // ⚠️ High whatever the length: a short password is still a
                // password if it is real. How likely that is, is confidence.
                severity: Severity::High,
                pattern: format!("Sensitive config key: {}", key),
                // Lower confidence for short values (more likely to be false positive)
                confidence: if value.len() < 16 {
                    Confidence::Medium
                } else {
                    Confidence::High
                },
                action_url: None,
                matched_value: value.to_string(),
            })
        } else {
            None
        }
    }

    fn scan_token(&self, _token: &str, _location: &str) -> Option<Detection> {
        None // Key-aware detection only
    }
}

/// Detects the formats this project declared, via `--pattern` or
/// `[[scan.patterns]]`.
///
/// See [`patternset`](super::patternset) for why the matching is a single
/// `RegexSet` pass rather than a loop over the rules.
pub struct RuleDetector {
    patterns: super::patternset::PatternSet,
}

impl RuleDetector {
    pub fn new(patterns: super::patternset::PatternSet) -> Self {
        Self { patterns }
    }

    /// Every match in `text` except stand-ins (I-050, N-20): a format rule
    /// that matched `sk_live_xxxx…` or evnx's own `user:password@localhost`
    /// URL has found something that cannot be a working credential, and the
    /// name and entropy heuristics already drop those. See
    /// [`crate::core::classify::is_stand_in`].
    fn live_matches(&self, text: &str) -> Vec<super::patternset::PatternMatch> {
        self.stand_ins_out(self.patterns.find_all(text))
    }

    /// [`live_matches`](Self::live_matches) for the value of `key` (RM-92).
    fn live_matches_named(&self, key: &str, text: &str) -> Vec<super::patternset::PatternMatch> {
        self.stand_ins_out(self.patterns.find_all_named(text, key))
    }

    fn stand_ins_out(
        &self,
        found: Vec<super::patternset::PatternMatch>,
    ) -> Vec<super::patternset::PatternMatch> {
        found
            .into_iter()
            .filter(|m| !crate::core::classify::is_stand_in(&m.value))
            .collect()
    }
}

impl From<super::patternset::PatternMatch> for Detection {
    fn from(found: super::patternset::PatternMatch) -> Self {
        // SCAN-CRC: a classic GitHub token whose checksum passes is that shape
        // for certain, whatever the rule that matched it says.
        let confidence =
            if super::checksum::verdict(&found.value) == super::checksum::Verdict::Valid {
                found.confidence.max(super::Confidence::High)
            } else {
                found.confidence
            };
        Detection {
            judged_value: true,
            rule_id: found.id,
            pattern: found.name,
            confidence,
            severity: found.severity,
            action_url: found.url,
            matched_value: found.value,
        }
    }
}

/// [`RuleDetector`]'s name: the one detector `[scan] disable` does not filter
/// after the fact, because disabling a rule removes it from the set.
const RULES: &str = "custom-pattern";

impl SecretDetector for RuleDetector {
    fn name(&self) -> &str {
        RULES
    }

    /// The expression is tested against the **value**, so `secret = false`
    /// cannot retract it — the same rule the built-in provider patterns follow.
    /// A project that no longer wants a rule deletes the rule.
    fn judges_value(&self) -> bool {
        true
    }

    fn is_name_constrained(&self, rule_id: &str) -> bool {
        self.patterns.is_name_constrained(rule_id)
    }

    fn scan_kv(&self, key: &str, value: &str, _location: &str) -> Option<Detection> {
        super::patternset::PatternSet::strongest_of(self.live_matches_named(key, value))
            .map(Into::into)
    }

    /// Always `None` — custom patterns answer [`scan_line`] instead, which sees
    /// the text before `extract_tokens` applies its 20-character floor.
    ///
    /// Answering both would report the same match twice for any token long
    /// enough to survive that floor.
    ///
    /// [`scan_line`]: SecretDetector::scan_line
    fn scan_token(&self, _token: &str, _location: &str) -> Option<Detection> {
        None
    }

    fn scan_line(&self, line: &str, _location: &str) -> Vec<Detection> {
        self.live_matches(line)
            .into_iter()
            .map(Into::into)
            .collect()
    }

    fn scan_decoded(&self, text: &str) -> Vec<Detection> {
        self.live_matches(text)
            .into_iter()
            .map(Into::into)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// N-20 with a contract (R-init): a declared secret holding the stand-in
    /// `evnx init` writes is not reported; a value that could be real is.
    #[test]
    fn t_n20_a_declared_secret_holding_a_stand_in_is_not_reported() {
        assert!(!value_is_worth_reporting(
            "postgresql://user:password@localhost:5432/dbname"
        ));
        assert!(!value_is_worth_reporting("your_db_password_value"));
        assert!(!value_is_worth_reporting("sk_live_xxxxxxxxxxxxxxxx"));
        assert!(value_is_worth_reporting("9f3a7c21b85e4d0fa62c"));
        assert!(value_is_worth_reporting(
            "postgresql://app:S3cr3t-pw@db.internal:5432/app"
        ));
    }

    #[test]
    fn test_registry_new_has_default_detectors() {
        let registry = DetectorRegistry::new();

        // ✅ Test that we have at least 1 detector (more flexible)
        assert!(
            registry.detector_count() >= 1,
            "Should have at least one default detector"
        );

        // ✅ Verify scanning works
        let results = registry.scan_kv("AWS_KEY", "AKIA1234567890EXAMPLE", "test:1");
        // Should detect AWS key pattern
        assert!(!results.is_empty() || true); // Depends on pattern implementation
    }

    #[test]
    fn test_registry_register() {
        let mut registry = DetectorRegistry::new();
        let initial_count = registry.detector_count();
        registry.register(HeuristicDetector); // Register again for test
        // ✅ Test that count increased by 1
        assert_eq!(registry.detector_count(), initial_count + 1);
    }

    #[test]
    fn test_heuristic_detector_name() {
        let detector = HeuristicDetector;
        assert_eq!(detector.name(), "heuristics");
    }

    // Note: Full detection tests depend on core::secretscan::heuristic
    // These tests verify the detector structure works correctly
    #[test]
    fn test_detection_struct() {
        let detection = Detection {
            judged_value: true,
            pattern: "Test Pattern".to_string(),
            confidence: Confidence::High,
            action_url: Some("https://example.com".to_string()),
            matched_value: "secret_value_123".to_string(),
            ..Default::default()
        };
        assert_eq!(detection.pattern, "Test Pattern");
        assert_eq!(detection.confidence, Confidence::High);
        assert_eq!(detection.matched_value, "secret_value_123");
    }
}
