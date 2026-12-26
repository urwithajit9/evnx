//! Making a secret value: `evnx set NAME --generate`, and `validate --fix`.
//!
//! Both ask [`plan`] whether evnx may invent a value for a name, so they never
//! disagree. The answer is yes for the app's own secrets and for passwords
//! ([`classify::may_generate`]), and for any name whose contract says so with
//! `generate = "hex"`. It is no for everything else: 64 random characters in
//! `STRIPE_KEY` is a fake credential that then passes every check (I-260).

use serde::{Deserialize, Deserializer};

use super::secret::Secret;
use super::spec::Spec;
use super::{classify, spec};

/// How to make a value: `generate = "hex"` or `"hex:48"` in `[vars.NAME]`.
///
/// Hex is the only kind. The written form leaves room for others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generate {
    /// Random bytes; the value is twice as many hex characters.
    pub bytes: u16,
}

impl Default for Generate {
    fn default() -> Self {
        Self { bytes: 32 }
    }
}

impl Generate {
    /// Fewest bytes allowed: 128 bits, the least that cannot be searched.
    pub const MIN: u16 = 16;
    /// Most bytes allowed.
    pub const MAX: u16 = 128;

    /// The TOML string form.
    pub fn parse(s: &str) -> Result<Self, String> {
        let (kind, size) = match s.split_once(':') {
            Some((k, n)) => (k, Some(n)),
            None => (s, None),
        };
        if kind != "hex" {
            return Err(format!(
                "`{s}` is not a way to generate a value. Write \"hex\" (32 bytes, 64 \
                 characters) or \"hex:<bytes>\""
            ));
        }
        let Some(size) = size else {
            return Ok(Self::default());
        };
        match size.parse::<u16>() {
            Ok(bytes) if (Self::MIN..=Self::MAX).contains(&bytes) => Ok(Self { bytes }),
            _ => Err(format!(
                "`{s}`: the size is a number of bytes from {} to {}",
                Self::MIN,
                Self::MAX
            )),
        }
    }

    /// A new value from the operating system's random source.
    ///
    /// # Panics
    ///
    /// If the OS cannot supply randomness; see
    /// [`generate_secure_secret`](crate::commands::validate::fixer::generate_secure_secret).
    pub fn value(self) -> Secret {
        let mut bytes = vec![0u8; usize::from(self.bytes)];
        getrandom::fill(&mut bytes)
            .expect("the operating system could not supply randomness for a new secret");
        Secret::new(bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    /// `64 hex characters (32 bytes)`: what a report says in place of a value.
    pub fn describe(self) -> String {
        format!("{} hex characters ({} bytes)", self.bytes * 2, self.bytes)
    }
}

impl<'de> Deserialize<'de> for Generate {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Generate::parse(&String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

/// Why evnx will not invent a value for a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Neither its name nor its contract says the project makes it.
    NotOurs,
    /// Its contract asks for something hex text is not.
    Format(String),
}

impl Refusal {
    /// The refusal as a message, with what to do about it.
    pub fn explain(&self, name: &str) -> String {
        match self {
            Refusal::NotOurs if classify::is_secret_name(name, classify::Strictness::Strict) => {
                format!(
                    "{name} looks like a value someone else issues, so a random one would be a \
                     fake credential.\n  If your project makes this value itself, say so in \
                     .evnx.toml:\n\n    [vars.{}]\n    generate = \"hex\"",
                    spec::toml_key(name)
                )
            }
            Refusal::NotOurs => format!(
                "{name} does not look like a secret, so evnx will not put a random value in it.\n  \
                 If your project makes this value itself, say so in .evnx.toml:\n\n    \
                 [vars.{}]\n    generate = \"hex\"",
                spec::toml_key(name)
            ),
            Refusal::Format(want) => format!(
                "{name} has to be {want} (its format in .evnx.toml), and a generated value is \
                 hex text, which is not"
            ),
        }
    }
}

/// How to make a value for `name` under the contract `spec`, or why not.
pub fn plan(name: &str, spec: &Spec) -> Result<Generate, Refusal> {
    let declared = spec.get(name);
    let how = match declared.and_then(|v| v.generate) {
        Some(g) => g,
        None if classify::may_generate(name) => Generate::default(),
        None => return Err(Refusal::NotOurs),
    };
    fits(name, spec, how)?;
    Ok(how)
}

/// Whether hex text of this size satisfies `name`'s declared format.
///
/// Judged on a fixed sample, so the answer does not change from run to run.
pub fn fits(name: &str, spec: &Spec, how: Generate) -> Result<(), Refusal> {
    let Some(format) = spec.get(name).and_then(|v| v.format.as_ref()) else {
        return Ok(());
    };
    let sample: String = "a1b2c3d4e5f60789"
        .chars()
        .cycle()
        .take(usize::from(how.bytes) * 2)
        .collect();
    if format.matches(&sample) {
        Ok(())
    } else {
        Err(Refusal::Format(format.describe()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_of(text: &str) -> Spec {
        #[derive(Deserialize)]
        struct W {
            vars: Spec,
        }
        toml::from_str::<W>(text).unwrap().vars
    }

    #[test]
    fn the_written_form() {
        assert_eq!(Generate::parse("hex").unwrap().bytes, 32);
        assert_eq!(Generate::parse("hex:48").unwrap().bytes, 48);
        for bad in [
            "hex:8", "hex:129", "hex:", "hex:x", "base64", "uuid", "", "HEX",
        ] {
            assert!(Generate::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_value_has_the_asked_size_and_is_not_repeated() {
        for bytes in [16, 32, 128] {
            let g = Generate { bytes };
            let all: std::collections::HashSet<String> =
                (0..16).map(|_| g.value().expose().to_string()).collect();
            assert_eq!(all.len(), 16);
            for v in &all {
                assert_eq!(v.len(), usize::from(bytes) * 2);
                assert!(v.chars().all(|c| c.is_ascii_hexdigit()));
            }
        }
    }

    #[test]
    fn the_contract_decides_and_the_name_is_the_default() {
        let none = Spec::new();
        assert_eq!(plan("SESSION_SECRET", &none), Ok(Generate::default()));
        assert_eq!(plan("STRIPE_KEY", &none), Err(Refusal::NotOurs));
        assert_eq!(plan("PORT", &none), Err(Refusal::NotOurs));
        let s = spec_of(
            "[vars.STRIPE_KEY]\ngenerate = \"hex\"\n\
             [vars.SESSION_SECRET]\ngenerate = \"hex:64\"\n\
             [vars.DB_PASSWORD]\nformat = \"regex:^[A-Z]+$\"\n\
             [vars.JWT_SECRET]\nformat = \"regex:^[0-9a-f]{64}$\"\n",
        );
        assert_eq!(plan("STRIPE_KEY", &s), Ok(Generate::default()));
        assert_eq!(plan("SESSION_SECRET", &s), Ok(Generate { bytes: 64 }));
        assert!(matches!(plan("DB_PASSWORD", &s), Err(Refusal::Format(_))));
        assert!(plan("JWT_SECRET", &s).is_ok());
    }
}
