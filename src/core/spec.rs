//! `[vars]` in `.evnx.toml` — the variable contract.
//!
//! # What this is for
//!
//! `.env.example` is doing three jobs badly. It is the documentation, the
//! contract, and the validation source all at once, and it cannot express any of
//! the things a contract needs to say: that a variable is optional, that it must
//! be a URL, that it is a secret, that it only applies in production.
//!
//! The concrete shape of that limit is in `commands/validate`, which computes
//! `required_total` as `example_file.vars.len()` — every line in the template is
//! required, because the template has nowhere to say otherwise.
//!
//! A spec can say it:
//!
//! ```toml
//! [vars.DATABASE_URL]
//! required     = true
//! format       = "url"
//! secret       = true
//! description  = "Primary Postgres connection string"
//! environments = ["development", "staging", "production"]
//!
//! [vars.FEATURE_NEW_CHECKOUT]
//! required = false
//! format   = "bool"
//! ```
//!
//! # ⚠️ It is optional, and stays optional
//!
//! Every project today has no `[vars]` section. A missing spec is not a missing
//! contract — it means the old behaviour, exactly. Nothing in this module may
//! become required for a command to run.
//!
//! # Why it lives in `.evnx.toml` rather than its own file
//!
//! The init redesign deferred this proposal on one condition: *"do not ship a
//! second TOML the user is told to write before deciding the fate of the
//! first."* `.evnx.toml` is now implemented and loading, so the way to honour
//! that is to put the spec **in** it. `Cargo.toml` carries `[dependencies]` the
//! same way.

use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

use super::generate::Generate;

/// What a value has to look like.
///
/// Either a named type or a regular expression. The named types are the ones
/// `validate --validate-formats` already checks, so declaring `format = "url"`
/// exposes existing behaviour declaratively rather than adding a new validator.
#[derive(Debug, Clone)]
pub enum Format {
    Url,
    Int,
    Port,
    Bool,
    Email,
    /// `regex:<pattern>`, anchored by the author if they want it anchored.
    Pattern(Box<regex::Regex>),
}

// `regex::Regex` is not `PartialEq`, and `Config` derives it. Two patterns are
// the same when their source text is, which is the comparison anyone testing
// this actually means.
impl PartialEq for Format {
    fn eq(&self, other: &Self) -> bool {
        use Format::*;
        match (self, other) {
            (Url, Url) | (Int, Int) | (Port, Port) | (Bool, Bool) | (Email, Email) => true,
            (Pattern(a), Pattern(b)) => a.as_str() == b.as_str(),
            _ => false,
        }
    }
}

/// Is `value` a URL, by the only definition evnx has?
///
/// A scheme as RFC 3986 defines one — a letter followed by letters, digits,
/// `+`, `-` or `.` — then `://`, then a non-empty authority, and no whitespace
/// anywhere.
///
/// ⚠️ **Any scheme, not just http and https.** `validate --validate-formats`
/// used `^https?://…` and so rejected every `DATABASE_URL=postgresql://…`,
/// `REDIS_URL=redis://…` and `AMQP_URL=amqp://…` in existence — including the
/// ones `evnx init --with postgresql` had just written itself. A tool cannot
/// generate a file its own validator rejects.
///
/// ⚠️ **One definition, called from both places.** `Format::Url` and
/// `checks::validate_url` used to disagree: the spec accepted any scheme and
/// `--validate-formats` did not, so the same value passed or failed depending
/// on which flag you used. Two checks that mean the same thing are two checks
/// that will diverge.
///
/// Schemes without an authority — `mailto:`, `urn:` — are deliberately not
/// accepted. In a `.env`, a value called a URL is one something connects to.
pub fn is_url(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    let scheme_ok = {
        let mut chars = scheme.chars();
        matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    };
    let authority_ok = rest
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|a| !a.is_empty());

    scheme_ok && authority_ok && !value.chars().any(char::is_whitespace)
}

impl Format {
    /// Parse the TOML string form.
    ///
    /// ⚠️ A bad regex fails **here**, at load, rather than the first time a value
    /// happens to be checked against it. A contract that cannot be applied is
    /// broken whether or not anyone has tripped over it yet.
    ///
    /// ⚠️ **A pattern is written `regex:<pattern>`** (RM-15, DEC-SP6). Anything
    /// else not named was compiled as a regex, so a typo — `urll` — became the
    /// regex `urll`, and every value then "failed to match urll": a mistake in
    /// the contract looked like bad data. An unknown name is now a load error.
    pub fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "url" => Format::Url,
            "int" | "integer" => Format::Int,
            "port" => Format::Port,
            "bool" | "boolean" => Format::Bool,
            "email" => Format::Email,
            other => {
                let Some(pattern) = other.strip_prefix("regex:") else {
                    return Err(Self::unknown(other));
                };
                let re = regex::Regex::new(pattern)
                    .map_err(|e| format!("`{other}` is not a valid regex: {e}"))?;
                Format::Pattern(Box::new(re))
            }
        })
    }

    /// The load error for a name that is neither a format nor `regex:…`.
    fn unknown(name: &str) -> String {
        let guess = crate::utils::string::closest(
            name,
            Self::NAMED
                .iter()
                .chain(&["integer", "boolean"])
                .map(|n| (*n, *n)),
        );
        let mean = guess
            .first()
            .map(|g| format!(" — did you mean `{g}`?"))
            .unwrap_or_default();
        format!(
            "`{name}` is not a format{mean}\n\
             Formats: {}. A regular expression is written `regex:{name}` \
             (bare patterns were read as regexes before 0.11.0).",
            Self::NAMED.join(", ")
        )
    }

    /// The names that are not regexes, for error messages.
    pub const NAMED: [&'static str; 5] = ["url", "int", "port", "bool", "email"];

    /// Does `value` satisfy this format?
    pub fn matches(&self, value: &str) -> bool {
        match self {
            Format::Url => is_url(value),
            Format::Int => value.parse::<i64>().is_ok(),
            Format::Port => matches!(value.parse::<u32>(), Ok(p) if (1..=65535).contains(&p)),
            // The one list of boolean words (DEC-T7), as template's `|bool`:
            // `on`, `off`, `y` and `n` count too since 0.10.6.
            Format::Bool => super::value::parse_bool(value).is_some(),
            Format::Email => {
                let mut parts = value.splitn(2, '@');
                match (parts.next(), parts.next()) {
                    (Some(l), Some(r)) => !l.is_empty() && r.contains('.') && !r.starts_with('.'),
                    _ => false,
                }
            }
            Format::Pattern(re) => re.is_match(value),
        }
    }

    /// How to describe the requirement when it is not met.
    pub fn describe(&self) -> String {
        match self {
            Format::Url => "a URL".into(),
            Format::Int => "an integer".into(),
            Format::Port => "a port between 1 and 65535".into(),
            Format::Bool => "a boolean".into(),
            Format::Email => "an email address".into(),
            Format::Pattern(re) => format!("a match for /{}/", re.as_str()),
        }
    }
}

impl<'de> Deserialize<'de> for Format {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Format::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// One variable's declared contract.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(try_from = "RawVarSpec")]
pub struct VarSpec {
    /// Unstated means required — see [`VarSpec::is_required`].
    pub required: Option<bool>,
    /// Unstated means "nothing declared", which is **not** the same as
    /// `secret = false`. `scan` falls back to its heuristics for the first and
    /// must not flag the second.
    pub secret: Option<bool>,
    pub format: Option<Format>,
    /// The project makes this value itself, so `set --generate` and
    /// `validate --fix` may, and how.
    pub generate: Option<Generate>,
    pub description: Option<String>,
    /// When present, the variable applies only in these environments.
    pub environments: Option<Vec<String>>,
    /// ⚠️ `pub(crate)` rather than private so `commands::spec` can build a
    /// `VarSpec` with `..Default::default()`. Still not part of the public API:
    /// unknown keys are reported through [`VarSpec::unknown_keys`].
    pub(crate) extra: BTreeMap<String, toml::Value>,
}

/// [`VarSpec`] as written, before the fields are checked against each other.
#[derive(Deserialize)]
struct RawVarSpec {
    required: Option<bool>,
    secret: Option<bool>,
    format: Option<Format>,
    generate: Option<Generate>,
    description: Option<String>,
    environments: Option<Vec<String>>,
    #[serde(flatten)]
    extra: BTreeMap<String, toml::Value>,
}

impl TryFrom<RawVarSpec> for VarSpec {
    type Error = String;

    fn try_from(raw: RawVarSpec) -> Result<Self, String> {
        if raw.generate.is_some() && raw.secret == Some(false) {
            return Err(
                "`generate` with `secret = false`: a generated value is always a secret. \
                 Remove one of the two"
                    .to_string(),
            );
        }
        Ok(VarSpec {
            required: raw.required,
            secret: raw.secret,
            format: raw.format,
            generate: raw.generate,
            description: raw.description,
            environments: raw.environments,
            extra: raw.extra,
        })
    }
}

impl VarSpec {
    /// ⚠️ Defaults to `true`, which is deliberate: it is what `.env.example`
    /// already means. `validate` treats every line in the template as required
    /// today, so a project writing its first spec keeps the behaviour it had
    /// and opts out per variable with `required = false`.
    pub fn is_required(&self) -> bool {
        self.required.unwrap_or(true)
    }

    /// Does this variable apply when operating on `env`?
    ///
    /// A spec with no `environments` applies everywhere. One that names them
    /// applies **only** there, including against the plain `.env`, which is
    /// `None`.
    ///
    /// ⚠️ That last case was the other way round at first, on the reasoning that
    /// "the base file is not an environment, so nothing is excluded from it". An
    /// end-to-end walkthrough killed it: a variable declared
    /// `environments = ["production"]` was then reported missing from a
    /// developer's local `.env`, which is the one thing the field exists to
    /// prevent. Declaring a variable production-only has to mean it is not
    /// wanted anywhere else, or it says nothing at all.
    pub fn applies_to(&self, env: Option<&str>) -> bool {
        match (&self.environments, env) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(list), Some(name)) => list.iter().any(|e| e == name),
        }
    }

    /// The keys a `[vars.X]` table understands.
    pub const KEYS: [&'static str; 6] = [
        "required",
        "secret",
        "format",
        "generate",
        "description",
        "environments",
    ];

    /// Keys under `[vars.X]` that evnx does not understand.
    ///
    /// Reported on every command through `config::load`'s warnings, and an
    /// error in `validate` (I-187, DEC-SP5): `requird = false` left the variable
    /// required and `secrett = true` left it undeclared, without a word.
    pub fn unknown_keys(&self) -> Vec<&str> {
        self.extra.keys().map(String::as_str).collect()
    }
}

/// The `[vars.X]` key an unknown one was probably meant to be: `requird` →
/// `required`.
pub fn known_key_like(unknown: &str) -> Option<&'static str> {
    crate::utils::string::closest(unknown, VarSpec::KEYS.iter().map(|k| (*k, *k)))
        .first()
        .copied()
}

/// Every declared variable, keyed by name. `BTreeMap` so output is ordered.
pub type Spec = BTreeMap<String, VarSpec>;

/// Names declared in the spec that are missing from `present`, respecting
/// `required` and `environments`.
///
/// Returned sorted, because `Spec` is a `BTreeMap`.
pub fn missing_required<'a>(
    spec: &'a Spec,
    present: impl Fn(&str) -> bool,
    env: Option<&str>,
) -> Vec<&'a str> {
    spec.iter()
        .filter(|(_, v)| v.is_required() && v.applies_to(env))
        .map(|(k, _)| k.as_str())
        .filter(|k| !present(k))
        .collect()
}

/// Something wrong with the names in `environments` lists, seen from a run on
/// one file (I-042).
///
/// ⚠️ Either way the requirement silently stops applying: `"prodution"`
/// matches no file, so the variable is required nowhere, and `.env.prod` is not
/// `"production"`, so nothing limited to production is checked in it. Both
/// passed validate without a word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvNameProblem {
    /// `name` is listed by `vars` but is no environment here: no `.env.<name>`
    /// file and not a common name. `meant` is the one it probably stands for.
    Unknown {
        name: String,
        vars: Vec<String>,
        meant: Option<String>,
    },
    /// The file being checked is `.env.<file_env>`, which no list names, but
    /// it is close to `listed`: the variables limited to `listed` (`vars`) are
    /// not checked in this file.
    NearMiss {
        file_env: String,
        listed: String,
        vars: Vec<String>,
    },
}

/// The [`EnvNameProblem`]s in `spec` for a run on `.env.<file_env>` (or the
/// plain `.env`, `None`), where `known` are the environments that exist: the
/// `.env.<name>` files beside it and the suggested names.
///
/// One problem per name, in name order: a typo listed by twenty variables is
/// one warning, not twenty. A listed name already reported as unknown is not
/// reported again as a near miss.
pub fn environment_problems(
    spec: &Spec,
    file_env: Option<&str>,
    known: &[&str],
) -> Vec<EnvNameProblem> {
    // listed name → the variables that list it
    let mut listed: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (var, declared) in spec {
        for name in declared.environments.iter().flatten() {
            listed.entry(name.as_str()).or_default().push(var.clone());
        }
    }

    let mut out = Vec::new();
    let mut unknown = Vec::new();
    for (name, vars) in &listed {
        if known.contains(name) || Some(*name) == file_env {
            continue;
        }
        unknown.push(*name);
        out.push(EnvNameProblem::Unknown {
            name: name.to_string(),
            vars: vars.clone(),
            meant: crate::core::env_name::meant(name, known).map(str::to_string),
        });
    }

    if let Some(file_env) = file_env.filter(|f| !listed.contains_key(f)) {
        for (name, vars) in &listed {
            if unknown.contains(name) {
                continue;
            }
            if crate::core::env_name::meant(file_env, &[*name]).is_some() {
                out.push(EnvNameProblem::NearMiss {
                    file_env: file_env.to_string(),
                    listed: name.to_string(),
                    vars: vars.clone(),
                });
            }
        }
    }
    out
}

/// `name` as a TOML key: bare when it is only `A-Za-z0-9_-`, else a quoted,
/// escaped string. Every `[vars.NAME]` header evnx writes or prints goes
/// through this: `spring.datasource.url` unquoted is three nested tables, and
/// `validate` then reported `Missing required variable: spring` (F14-4).
pub fn toml_key(name: &str) -> String {
    toml_edit::Key::new(name).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F14-4: bare keys stay bare; anything else is quoted and escaped, and
    /// the result parses back to the same single key.
    #[test]
    fn f14_4_toml_key_quotes_what_is_not_bare() {
        for (name, shown) in [
            ("DATABASE_URL", "DATABASE_URL"),
            ("my-var", "my-var"),
            ("spring.datasource.url", "\"spring.datasource.url\""),
            ("9LIVES", "9LIVES"),
            ("has space", "\"has space\""),
            ("é", "\"é\""),
            ("a\"b", "'a\"b'"), // a literal string needs no escape
        ] {
            assert_eq!(toml_key(name), shown, "{name}");
            let doc: toml::Table = format!("[vars.{}]\nrequired = true\n", toml_key(name))
                .parse()
                .unwrap();
            let vars = doc["vars"].as_table().unwrap();
            assert_eq!(vars.keys().collect::<Vec<_>>(), [name], "{name}");
        }
    }

    #[test]
    fn t_i042_environment_names_are_checked() {
        let s = spec_of(
            r#"
            [vars.A]
            environments = ["prodution"]
            [vars.B]
            environments = ["prodution", "staging"]
            [vars.C]
            environments = ["production"]
            "#,
        );
        let known = [
            "development",
            "test",
            "staging",
            "production",
            "local",
            "prod",
        ];
        assert_eq!(
            environment_problems(&s, Some("prod"), &known),
            [
                EnvNameProblem::Unknown {
                    name: "prodution".into(),
                    vars: vec!["A".into(), "B".into()],
                    meant: Some("production".into()),
                },
                EnvNameProblem::NearMiss {
                    file_env: "prod".into(),
                    listed: "production".into(),
                    vars: vec!["C".into()],
                },
            ]
        );
        // A file of that name makes it an environment, and a listed file is no
        // near miss.
        assert!(environment_problems(&s, Some("prodution"), &known).is_empty());
        // No lists, nothing to say.
        assert!(environment_problems(&spec_of("[vars.A]\n"), Some("x"), &known).is_empty());
    }

    fn spec_of(toml_src: &str) -> Spec {
        #[derive(Deserialize)]
        struct Wrapper {
            #[serde(default)]
            vars: Spec,
        }
        toml::from_str::<Wrapper>(toml_src)
            .expect("valid toml")
            .vars
    }

    #[test]
    fn a_declared_variable_is_required_unless_it_says_otherwise() {
        let s = spec_of(
            r#"
            [vars.DATABASE_URL]
            format = "url"

            [vars.FEATURE_FLAG]
            required = false
            "#,
        );
        assert!(
            s["DATABASE_URL"].is_required(),
            "unstated must mean required"
        );
        assert!(!s["FEATURE_FLAG"].is_required());
    }

    #[test]
    fn secret_distinguishes_unstated_from_declared_false() {
        let s = spec_of(
            r#"
            [vars.A]
            secret = false
            [vars.B]
            "#,
        );
        assert_eq!(s["A"].secret, Some(false), "explicitly not a secret");
        assert_eq!(s["B"].secret, None, "unstated — scan should fall back");
    }

    #[test]
    fn named_formats_parse_and_check() {
        for (name, good, bad) in [
            ("url", "postgres://h/d", "not a url"),
            ("int", "42", "4.2"),
            ("port", "8080", "70000"),
            ("bool", "TRUE", "maybe"),
            ("email", "a@b.com", "a@b"),
        ] {
            let f = Format::parse(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(f.matches(good), "{name} rejected {good}");
            assert!(!f.matches(bad), "{name} accepted {bad}");
        }
    }

    /// `format = "bool"` accepts exactly `core::value`'s words (DEC-T7), the
    /// list template's `|bool` uses. Widened in 0.10.6: `on`, `off`, `y`, `n`.
    #[test]
    fn bool_is_the_shared_word_list() {
        let f = Format::Bool;
        for w in crate::core::value::TRUE_WORDS
            .iter()
            .chain(crate::core::value::FALSE_WORDS.iter())
        {
            assert!(f.matches(w), "{w}");
            assert!(f.matches(&w.to_uppercase()), "{w}");
        }
        for v in ["2", "enabled", "t", ""] {
            assert!(!f.matches(v), "{v:?}");
        }
    }

    #[test]
    fn a_regex_is_written_with_its_prefix() {
        let f = Format::parse("regex:^sk_(test|live)_").unwrap();
        assert!(f.matches("sk_live_abc"));
        assert!(!f.matches("pk_live_abc"));
    }

    /// RM-15 (I-188): a typo is a load error with a suggestion, not a regex;
    /// a bare pattern is told how to keep working.
    #[test]
    fn rm15_an_unknown_format_is_an_error_not_a_regex() {
        let err = Format::parse("urll").unwrap_err();
        assert!(err.contains("did you mean `url`?"), "{err}");
        let err = Format::parse("^sk_(test|live)_").unwrap_err();
        assert!(err.contains("regex:^sk_(test|live)_"), "{err}");
        assert!(!err.contains("did you mean"), "{err}");
    }

    /// ⚠️ At load, not at first use. A contract that cannot be applied is broken
    /// whether or not a value has been checked against it yet.
    #[test]
    fn a_broken_regex_fails_when_the_spec_is_read() {
        let err = Format::parse("regex:([unclosed").unwrap_err();
        assert!(err.contains("is not a valid regex"), "{err}");

        #[derive(Debug, Deserialize)]
        struct W {
            #[serde(default)]
            #[expect(dead_code, reason = "only deserialized, to reach the regex error")]
            vars: Spec,
        }
        let e = toml::from_str::<W>("[vars.A]\nformat = \"regex:([unclosed\"\n").unwrap_err();
        assert!(e.to_string().contains("valid regex"), "{e}");
    }

    #[test]
    fn environments_restrict_where_a_variable_applies() {
        let s = spec_of(
            r#"
            [vars.PROD_ONLY]
            environments = ["production"]
            [vars.EVERYWHERE]
            "#,
        );
        assert!(s["PROD_ONLY"].applies_to(Some("production")));
        assert!(!s["PROD_ONLY"].applies_to(Some("staging")));
        // ⚠️ And not against the plain `.env` either. A production-only variable
        // reported missing from a developer's local file is the failure this
        // field exists to prevent.
        assert!(!s["PROD_ONLY"].applies_to(None));
        assert!(s["EVERYWHERE"].applies_to(Some("anything")));
        assert!(s["EVERYWHERE"].applies_to(None));
    }

    #[test]
    fn missing_required_respects_optional_and_environment() {
        let s = spec_of(
            r#"
            [vars.NEEDED]
            [vars.OPTIONAL]
            required = false
            [vars.PROD_ONLY]
            environments = ["production"]
            "#,
        );
        let none_present = |_: &str| false;
        assert_eq!(
            missing_required(&s, none_present, Some("staging")),
            ["NEEDED"]
        );
        let mut prod = missing_required(&s, none_present, Some("production"));
        prod.sort();
        assert_eq!(prod, ["NEEDED", "PROD_ONLY"]);
        let all_present = |_: &str| true;
        assert!(missing_required(&s, all_present, None).is_empty());
    }

    #[test]
    fn generate_is_read_and_checked_against_secret() {
        let s = spec_of("[vars.A]\ngenerate = \"hex:48\"\n[vars.B]\n");
        assert_eq!(s["A"].generate, Some(Generate { bytes: 48 }));
        assert_eq!(s["B"].generate, None);
        assert!(s["A"].unknown_keys().is_empty());

        #[derive(Debug, Deserialize)]
        struct W {
            #[expect(dead_code, reason = "only deserialized, to reach the error")]
            vars: Spec,
        }
        for (bad, says) in [
            ("[vars.A]\ngenerate = \"hex:200\"\n", "from 16 to 128"),
            ("[vars.A]\ngenerate = \"uuid\"\n", "not a way to generate"),
            (
                "[vars.A]\nsecret = false\ngenerate = \"hex\"\n",
                "always a secret",
            ),
        ] {
            let e = toml::from_str::<W>(bad).unwrap_err().to_string();
            assert!(e.contains(says), "{e}");
        }
    }

    #[test]
    fn unknown_keys_are_kept_rather_than_rejected() {
        let s = spec_of("[vars.A]\nrequired = true\nnonsense = 1\n");
        assert_eq!(s["A"].unknown_keys(), ["nonsense"]);
        assert!(s["A"].is_required(), "the known keys still work");
    }
}
