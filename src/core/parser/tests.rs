use super::expand::LITERAL_DOLLAR;
use super::lines::closing_quote_index;
use super::*;
use crate::core::secret::Vars;

// ─── D16: a value containing `$` can be written ──────────────────────────
//
// Expansion used to run in every quoting form and there was no escape, so a
// generated secret containing `${...}` made the file fail to parse and one
// containing `$NAME`, where NAME was also a key, was silently replaced — with
// another of your secrets, and with no error.

fn parse_one(content: &str) -> Vars {
    Parser::default().parse_content(content).expect("parses")
}

// ─────────────────────────────────────────────────────────────────────────
// P2: `#` inside an unquoted value
// ─────────────────────────────────────────────────────────────────────────

/// ⛔ Every `#` used to end the value, so four realistic values were
/// silently destroyed.
///
/// ⚠️ The expectations below are **Docker Compose's**, measured with
/// `docker compose config` rather than assumed. Node dotenv 17 disagrees —
/// it truncates at any `#`, turning `COLOR=#ff0000` into an empty string —
/// and the divergence is deliberate: the failure mode of that rule is a
/// destroyed password or URL, and `evnx convert --to docker` would otherwise
/// emit a file Compose reads differently from the `.env` it came from.
#[test]
fn a_hash_without_preceding_whitespace_stays_in_the_value() {
    let vars = parse_one(
        "COLOR=#ff0000\n\
         PW=Tr0ub4dor#3\n\
         URL=https://x/#/route\n\
         TAG=v1.0#rc1\n\
         TIGHT=a#b\n",
    );
    assert_eq!(vars["COLOR"], "#ff0000");
    assert_eq!(vars["PW"], "Tr0ub4dor#3");
    assert_eq!(vars["URL"], "https://x/#/route");
    assert_eq!(vars["TAG"], "v1.0#rc1");
    assert_eq!(vars["TIGHT"], "a#b");
}

/// The complement: a `#` that *is* preceded by whitespace is still a
/// comment, which is the one case every implementation agrees on.
#[test]
fn a_hash_after_whitespace_is_still_a_comment() {
    let vars = parse_one("A=v # comment\nB=v\t# comment\nC=v   #c\n");
    assert_eq!(vars["A"], "v");
    assert_eq!(vars["B"], "v");
    assert_eq!(vars["C"], "v");
}

/// ⓘ A `#` at the start of a value is literal, so there is no way to write
/// an empty value followed by a comment. That is Compose's behaviour
/// verbatim — `LEAD= #ff0000` gives `#ff0000`, not an empty string.
#[test]
fn a_leading_hash_is_part_of_the_value() {
    let vars = parse_one("LEAD= #ff0000\nEMPTY= # just a comment\n");
    assert_eq!(vars["LEAD"], "#ff0000");
    assert_eq!(vars["EMPTY"], "# just a comment");
}

/// A quoted value was never affected and must stay that way.
#[test]
fn a_quoted_value_keeps_its_hash_and_drops_a_trailing_comment() {
    let vars = parse_one("Q=\"keep # this\" # drop this\nS='also # kept'\n");
    assert_eq!(vars["Q"], "keep # this");
    assert_eq!(vars["S"], "also # kept");
}

/// ⚠️ The whitespace test indexes bytes. A multi-byte character before a
/// `#` must not be mistaken for whitespace, and must not panic.
#[test]
fn a_multibyte_character_before_a_hash_is_not_whitespace() {
    let vars = parse_one("A=日本#x\nB=café#1\nC=日本 #c\n");
    assert_eq!(vars["A"], "日本#x");
    assert_eq!(vars["B"], "café#1");
    assert_eq!(vars["C"], "日本", "a real comment after a multi-byte value");
}

// ─────────────────────────────────────────────────────────────────────────
// S4: a comment after a closing quote
// ─────────────────────────────────────────────────────────────────────────

/// ⛔ **The serious half of this defect: variables vanished, exit 0.**
///
/// `opens_multiline` asked whether the *line* ended with the quote. For
/// `A="x" # c` it does not, so the value was treated as opening a multiline
/// one — and the parser then scanned forward for a closing quote it had
/// already passed. Whether that failed loudly depended entirely on what
/// came next:
///
/// ```text
/// A="x" # c            A="x" # c
/// B=plain              B="y"
///   → exit 2             → ONE variable, exit 0
/// ```
///
/// The second shape is the common one — most `.env` files have more than
/// one quoted value — and `convert`, `cloud push`, `cloud run` and
/// `cloud export` all read through this parser. Five lines became three and
/// nothing said so.
#[test]
fn a_comment_after_a_closing_quote_loses_no_variables() {
    let vars = parse_one(
        "A=\"a\" # c\n\
         B=plain\n\
         C=\"c\"\n\
         D=plain\n\
         E=\"e\"\n",
    );
    assert_eq!(vars.len(), 5, "variables were swallowed: {vars:?}");
    assert_eq!(vars["A"], "a");
    assert_eq!(vars["C"], "c");
    assert_eq!(vars["E"], "e");
}

/// Every quoting form, and the escape handling that distinguishes them.
#[test]
fn every_quote_style_accepts_a_trailing_comment() {
    let vars = parse_one(
        "A=\"double\" # c\n\
         B='single' # c\n\
         C=`backtick` # c\n\
         D=\"has \\\"escaped\\\" quotes\" # c\n\
         E=\"ends with a backslash\\\\\" # c\n",
    );
    assert_eq!(vars["A"], "double");
    assert_eq!(vars["B"], "single");
    assert_eq!(vars["C"], "backtick");
    assert_eq!(vars["D"], "has \"escaped\" quotes");
    assert_eq!(vars["E"], "ends with a backslash\\");
}

/// ⚠️ A `#` **inside** the quotes is part of the value, not a comment. The
/// closing quote is what ends it, so this must not change.
#[test]
fn a_hash_inside_the_quotes_stays_in_the_value() {
    let vars = parse_one("A=\"keep # this\" # drop this\nB='also # kept'\n");
    assert_eq!(vars["A"], "keep # this");
    assert_eq!(vars["B"], "also # kept");
}

/// A genuinely unterminated quote must still be an error — the fix must not
/// turn the loud failure into a silent one in the other direction.
#[test]
fn a_genuinely_unterminated_quote_is_still_an_error() {
    for content in ["A=\"no close\n", "A='no close\n", "A=\"\n"] {
        let r = Parser::new(ParserConfig {
            allow_multiline: false,
            ..Default::default()
        })
        .parse_content(content);
        assert!(r.is_err(), "accepted an unterminated quote: {content:?}");
    }
}

/// Multiline values still work — the quote simply has to close *somewhere*,
/// and when it does not on the opening line the value continues.
#[test]
fn a_real_multiline_value_still_spans_lines() {
    let vars = parse_one("A=\"line1\nline2\"\nB=after\n");
    assert_eq!(vars["A"], "line1\nline2");
    assert_eq!(vars["B"], "after");
}

/// Text after the closing quote that is not a comment is named rather than
/// discarded: silently dropping it would hide a missing quote or a stray
/// paste. It is counted, not quoted (B2 P0.3): it is often the rest of a secret.
#[test]
fn unexpected_text_after_the_closing_quote_is_reported() {
    let err = Parser::default()
        .parse_content("A=\"value\" junk here\n")
        .expect_err("should be rejected");
    let msg = err.to_string();
    assert!(
        msg.contains("unexpected text after the closing \" (9 characters)"),
        "unhelpful error: {msg}"
    );
    assert!(!msg.contains("junk"), "the stray text leaked: {msg}");
}

/// The primitive, directly: where the quote closes, independent of what the
/// line ends with.
#[test]
fn closing_quote_index_finds_the_close_not_the_line_end() {
    assert_eq!(closing_quote_index("\"abc\" # c", '"'), Some(4));
    assert_eq!(closing_quote_index("\"abc\"", '"'), Some(4));
    assert_eq!(closing_quote_index("\"abc", '"'), None);
    assert_eq!(closing_quote_index("\"", '"'), None);
    // An escaped quote does not close a double-quoted value. The string is
    // `"a\"b"` — `"`(0) `a`(1) `\`(2) `"`(3) `b`(4) `"`(5) — so the close
    // is the one at 5, and the escaped one at 3 is skipped.
    assert_eq!(closing_quote_index("\"a\\\"b\"", '"'), Some(5));
    // ...but `'` and backtick are literal, so the first one does.
    assert_eq!(closing_quote_index("'a\\'b'", '\''), Some(3));
}

/// The headline: single quotes are now literal for `$`, as they already were
/// for backslashes. One rule instead of two.
#[test]
fn d21_unterminated_quote_is_rejected_so_the_fallback_is_live() {
    let content = "A=\"sk_live_51H8xQ2eZvKYlo2CabcdefghijklmnopQ\nB=other\n";
    let r = Parser::new(ParserConfig {
        allow_expansion: false,
        ..Default::default()
    })
    .parse_content_located(content);
    assert!(
        r.is_err(),
        "the parser accepted an unterminated quote — the scan fallback would be dead code"
    );
}

#[test]
fn single_quotes_do_not_expand() {
    let vars = parse_one("B=world\nA='cost $B'\nC=`cost $B`\n");
    assert_eq!(vars["A"], "cost $B");
    assert_eq!(vars["C"], "cost $B", "backticks too");
}

/// ⚠️ The failure that had no workaround. A token containing `${...}` used to
/// make the **whole file** fail to parse, with no way to write it.
#[test]
fn a_braced_reference_in_single_quotes_is_not_an_undefined_variable() {
    let vars = parse_one("TOKEN='pa${SOMETHING}ss'\n");
    assert_eq!(vars["TOKEN"], "pa${SOMETHING}ss");
}

/// ⚠️ The quieter failure, and the worse one: no error, and the value that
/// replaced it is another of your secrets.
#[test]
fn a_name_that_collides_with_a_key_is_no_longer_substituted() {
    let vars = parse_one("DB_PASS=hunter2\nAPI_KEY='prefix$DB_PASS'\n");
    assert_eq!(vars["API_KEY"], "prefix$DB_PASS");
    assert!(
        !vars["API_KEY"].expose().contains("hunter2"),
        "leaked another secret"
    );
}

#[test]
fn double_quoted_and_unquoted_still_expand() {
    let vars = parse_one("B=world\nA=\"cost $B\"\nC=cost $B\n");
    assert_eq!(vars["A"], "cost world");
    assert_eq!(vars["C"], "cost world");
}

/// `\$` is a literal dollar in a double-quoted value, so expansion can be kept
/// for the rest of the string.
#[test]
fn an_escaped_dollar_is_literal() {
    let vars = parse_one("B=world\nA=\"\\$B costs $B\"\n");
    assert_eq!(vars["A"], "$B costs world");
}

/// ⚠️ The case the marker exists for, and the reason `\$` could not simply emit
/// a `$`.
///
/// `unescape_double` turns `\\` into `\` and would have turned `\$` into `$`,
/// making "literal dollar" and "literal backslash before a real expansion"
/// indistinguishable by the time expansion ran. This asserts the second still
/// works, which a naive fix would have broken.
#[test]
fn a_backslash_before_a_real_expansion_still_expands() {
    let vars = parse_one("B=world\nA=\"path\\\\$B\"\n");
    assert_eq!(vars["A"], "path\\world");
}

/// The internal marker must never reach a caller, by any path.
#[test]
fn the_literal_dollar_marker_never_escapes() {
    for content in [
        "B=w\nA=\"\\$B\"\n",
        "A='\\$B'\n",
        "A=\"\\$\"\n",
        "B=w\nA=\"\\$B and $B and \\$B\"\n",
    ] {
        for (k, v) in parse_one(content) {
            assert!(
                !v.expose().contains(LITERAL_DOLLAR),
                "{k} leaked the marker from {content:?}: {v:?}"
            );
        }
    }
}

/// ⚠️ The path `expand_all` does not cover. With expansion disabled nothing
/// consumes the markers, so the strip has to be unconditional.
#[test]
fn the_marker_is_stripped_even_with_expansion_disabled() {
    let parser = Parser::new(ParserConfig {
        allow_expansion: false,
        ..Default::default()
    });
    let vars = parser
        .parse_content("B=world\nA=\"\\$B\"\n")
        .expect("parses");
    assert!(
        !vars["A"].expose().contains(LITERAL_DOLLAR),
        "{:?}",
        vars["A"]
    );
    assert_eq!(vars["A"], "$B");
}

// ─── D17: expansion errors name a real line ──────────────────────────────

fn expect_err(content: &str) -> String {
    Parser::default()
        .parse_content(content)
        .expect_err("should fail")
        .to_string()
}

/// ⚠️ It said **line 0** for every one of these — not a line in any file, so it
/// pointed at nothing, in exactly the case where it matters: a large `.env` that
/// suddenly will not parse.
#[test]
fn an_undefined_variable_names_the_line_it_was_written_on() {
    let err = expect_err("A=one\nB=two\nC=hello ${NOPE}\n");
    assert!(err.contains("line 3"), "{err}");
    assert!(!err.contains("line 0"), "{err}");
}

/// A multiline value is reported at the line where it **opened**, matching how
/// an unterminated string is reported — one rule for "where is this value".
#[test]
fn a_multiline_value_reports_the_line_it_opened_on() {
    let err = expect_err("A=one\nC=\"hello\n${NOPE}\"\n");
    assert!(err.contains("line 2"), "{err}");
}

/// The circular-expansion error shared the same hardcoded zero.
#[test]
fn a_circular_reference_names_a_line_too() {
    let err = expect_err("A=${B}\nB=${A}\n");
    assert!(err.contains("line 1"), "{err}");
    assert!(!err.contains("line 0"), "{err}");
}

/// A multiline single-quoted value is literal in every respect — escapes and
/// expansion alike.
#[test]
fn a_multiline_single_quoted_value_is_fully_literal() {
    let vars = parse_one("B=world\nA='line $B\nsecond \\t line'\n");
    assert_eq!(vars["A"], "line $B\nsecond \\t line");
}

// ── Basic parsing ─────────────────────────────────────────────────────────

#[test]
fn test_basic_key_value() {
    let p = Parser::default();
    let vars = p.parse_content("KEY1=value1\nKEY2=value2").unwrap();
    assert_eq!(vars["KEY1"], "value1");
    assert_eq!(vars["KEY2"], "value2");
}

#[test]
fn test_empty_lines_and_comments_skipped() {
    let p = Parser::default();
    let vars = p.parse_content("# comment\n\nKEY=val\n# another").unwrap();
    assert_eq!(vars.len(), 1);
    assert_eq!(vars["KEY"], "val");
}

#[test]
fn test_empty_value() {
    let p = Parser::default();
    let vars = p.parse_content("KEY=").unwrap();
    assert_eq!(vars["KEY"], "");
}

#[test]
fn test_whitespace_around_equals() {
    let p = Parser::default();
    let vars = p.parse_content("  KEY1  =  value1  ").unwrap();
    assert_eq!(vars["KEY1"], "value1");
}

// ── export prefix ─────────────────────────────────────────────────────────

#[test]
fn test_export_prefix() {
    let p = Parser::default();
    let vars = p
        .parse_content("export KEY1=value1\nexport KEY2=value2")
        .unwrap();
    assert_eq!(vars["KEY1"], "value1");
    assert_eq!(vars["KEY2"], "value2");
}

// ── Quote styles ──────────────────────────────────────────────────────────

#[test]
fn test_double_quoted() {
    let p = Parser::default();
    let vars = p.parse_content(r#"KEY="hello world""#).unwrap();
    assert_eq!(vars["KEY"], "hello world");
}

#[test]
fn test_single_quoted() {
    let p = Parser::default();
    let vars = p.parse_content("KEY='hello world'").unwrap();
    assert_eq!(vars["KEY"], "hello world");
}

#[test]
fn test_backtick_quoted() {
    let p = Parser::default();
    let vars = p.parse_content("KEY=`hello world`").unwrap();
    assert_eq!(vars["KEY"], "hello world");
}

#[test]
fn test_empty_double_quoted() {
    let p = Parser::default();
    let vars = p.parse_content(r#"KEY="""#).unwrap();
    assert_eq!(vars["KEY"], "");
}

// ── Escape sequences ──────────────────────────────────────────────────────

#[test]
fn test_escape_newline_tab() {
    let p = Parser::default();
    let vars = p.parse_content(r#"KEY="line1\nline2\ttab""#).unwrap();
    assert_eq!(vars["KEY"], "line1\nline2\ttab");
}

#[test]
fn test_escape_quote_and_backslash() {
    let p = Parser::default();
    let vars = p.parse_content(r#"KEY="He said \"hi\"\\path""#).unwrap();
    assert_eq!(vars["KEY"], r#"He said "hi"\path"#);
}

#[test]
fn test_escape_single_quote_in_double() {
    let p = Parser::default();
    let vars = p.parse_content(r#"KEY="it\'s a test""#).unwrap();
    assert_eq!(vars["KEY"], "it's a test");
}

#[test]
fn test_single_quoted_no_escaping() {
    // Backslashes inside single quotes are literal.
    let p = Parser::default();
    let vars = p.parse_content(r"KEY='no\nescape'").unwrap();
    assert_eq!(vars["KEY"], r"no\nescape");
}

// ── Inline comments ───────────────────────────────────────────────────────

#[test]
fn test_inline_comment_stripped() {
    let p = Parser::default();
    let vars = p.parse_content("PORT=8080 # web server").unwrap();
    assert_eq!(vars["PORT"], "8080");
}

#[test]
fn test_inline_comment_disabled() {
    let p = Parser::new(ParserConfig {
        allow_inline_comments: false,
        ..Default::default()
    });
    let vars = p.parse_content("PORT=8080 # web server").unwrap();
    assert_eq!(vars["PORT"], "8080 # web server");
}

#[test]
fn test_hash_inside_double_quotes_preserved() {
    // # inside a quoted string must NOT be treated as a comment.
    let p = Parser::default();
    let vars = p.parse_content(r#"KEY="value#notacomment""#).unwrap();
    assert_eq!(vars["KEY"], "value#notacomment");
}

// ── Multiline values ──────────────────────────────────────────────────────

#[test]
fn test_multiline_double_quoted() {
    let p = Parser::default();
    let content = "KEY=\"line one\nline two\nline three\"";
    let vars = p.parse_content(content).unwrap();
    assert_eq!(vars["KEY"], "line one\nline two\nline three");
}

/// B5. An escaped `\"` inside a value that spans lines used to end the value,
/// because the closing-quote check was a bare `ends_with('"')` and the final
/// character of `"line1 \"q\"` *is* a quote. The next line then became a
/// stray entry: `Invalid format at line 2: missing '=' separator`.
#[test]
fn escaped_quote_does_not_end_a_multiline_value() {
    let p = Parser::default();
    let vars = p
        .parse_content("B=\"line1 \\\"q\\\"\nline2\"\nAFTER=ok\n")
        .unwrap();
    assert_eq!(vars["B"], "line1 \"q\"\nline2");
    // Parsing must continue past it — the original symptom was the *next*
    // line being misread, not the value itself.
    assert_eq!(vars["AFTER"], "ok");
}

/// The same value, on one line and across two, must mean the same thing.
///
/// ⚠️ It did not. The multiline branch inserted its accumulated text directly
/// and never reached `parse_value`, so `"x\ty"` produced a tab on one line and
/// a literal backslash-`t` across two — and `\"` was inexpressible in a
/// multiline value at all, which is the other half of B5.
#[test]
fn escape_sequences_mean_the_same_across_lines() {
    let p = Parser::default();

    let one = p.parse_content("V=\"x\\ty and \\\"q\\\"\"\n").unwrap();
    let two = p.parse_content("V=\"x\\ty and \\\"q\\\"\nz\"\n").unwrap();

    assert_eq!(one["V"], "x\ty and \"q\"");
    assert_eq!(two["V"], "x\ty and \"q\"\nz");
    // The spanning value is the single-line one plus a newline and `z`.
    assert_eq!(two["V"], format!("{}\nz", one["V"].expose()));
}

/// Single quotes are literal by definition, so a backslash inside them
/// survives verbatim whether or not the value spans lines. This is the escape
/// hatch the README points at for content that must not be unescaped.
#[test]
fn single_quoted_multiline_stays_literal() {
    let p = Parser::default();
    let vars = p.parse_content("S='a\\nb\nsecond'\n").unwrap();
    // A literal backslash and `n`, then a real newline from the line break.
    assert_eq!(vars["S"], "a\\nb\nsecond");
}

/// A PEM key is the common case and contains no backslashes, so the escape
/// change above must leave it byte-identical.
#[test]
fn pem_key_is_unaffected_by_escape_handling() {
    let p = Parser::default();
    let pem = "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADAN\n-----END PRIVATE KEY-----";
    let vars = p.parse_content(&format!("P=\"{pem}\"\nNEXT=1\n")).unwrap();
    assert_eq!(vars["P"], pem);
    assert_eq!(vars["NEXT"], "1");
}

#[test]
fn test_multiline_disabled_returns_error() {
    let p = Parser::new(ParserConfig {
        allow_multiline: false,
        ..Default::default()
    });
    // Without multiline support an unclosed quote is an error.
    let result = p.parse_content("KEY=\"unclosed");
    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        ParseError::UnterminatedString { .. }
    ));
}

#[test]
fn test_unterminated_string_eof() {
    // File ends while still inside a multiline value.
    let p = Parser::default();
    let result = p.parse_content("KEY=\"starts but never ends");
    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        ParseError::UnterminatedString { .. }
    ));
}

// ── Key validation ────────────────────────────────────────────────────────

/// Refused until 0.13.0; Docker Compose reads both (D12).
#[test]
fn test_key_starting_with_digit_accepted() {
    let p = Parser::default();
    assert_eq!(p.parse_content("1KEY=value").unwrap()["1KEY"], "value");
}

/// Refused until 0.13.0; Docker Compose reads both (D12).
#[test]
fn test_key_with_hyphen_accepted() {
    let p = Parser::default();
    assert_eq!(p.parse_content("MY-KEY=value").unwrap()["MY-KEY"], "value");
}

#[test]
fn test_key_with_space_rejected() {
    let p = Parser::default();
    let result = p.parse_content("MY KEY=value");
    assert!(result.is_err());
}

#[test]
fn test_mixed_case_key_accepted_by_default() {
    let p = Parser::default();
    let vars = p.parse_content("MyKey=value").unwrap();
    assert_eq!(vars["MyKey"], "value");
}

#[test]
fn test_strict_mode_rejects_lowercase() {
    let p = Parser::new(ParserConfig {
        strict: true,
        ..Default::default()
    });
    let result = p.parse_content("lowercase=value");
    assert!(result.is_err());
    assert!(matches!(result.unwrap_err(), ParseError::InvalidKey { .. }));
}

#[test]
fn test_strict_mode_accepts_uppercase() {
    let p = Parser::new(ParserConfig {
        strict: true,
        ..Default::default()
    });
    let vars = p.parse_content("UPPER_CASE=value").unwrap();
    assert_eq!(vars["UPPER_CASE"], "value");
}

// ── Variable expansion ────────────────────────────────────────────────────

#[test]
fn test_expansion_brace_syntax() {
    let p = Parser::default();
    let vars = p
        .parse_content("BASE=http://localhost\nURL=${BASE}/api")
        .unwrap();
    assert_eq!(vars["URL"], "http://localhost/api");
}

/// T-SHARE-22 / T-024: this test sat commented out while the bug it
/// describes shipped (I-141). Re-enabled with the fix.
#[test]
fn test_expansion_bare_syntax() {
    let p = Parser::default();
    let vars = p
        .parse_content("BASE=http://localhost\nURL=$BASE/api")
        .unwrap();
    assert_eq!(vars["URL"], "http://localhost/api");
}

/// T-SHARE-21 (I-141): every character that ends a bare `$NAME` stays in
/// the value. On 0.10.1 all of these but end-of-string lost it.
#[test]
fn bare_reference_keeps_the_character_that_ends_it() {
    let p = Parser::default();
    let cases = [
        ("$B/data", "app/data"),
        ("$B:8080", "app:8080"),
        ("$B.example.com", "app.example.com"),
        ("a$B!", "aapp!"),
        ("$B-x", "app-x"),
        ("$B,x", "app,x"),
        ("$B;x", "app;x"),
        ("($B)", "(app)"),
        ("$B", "app"),
        ("$B$C", "appcee"),
        ("${B}x", "appx"),
        ("$BX", "$BX"),
        ("$NOPE/bin", "$NOPE/bin"),
        ("$5/x", "$5/x"),
        ("$/x", "$/x"),
        ("x$", "x$"),
    ];
    for (raw, want) in cases {
        let vars = p
            .parse_content(&format!("B=app\nC=cee\nV={raw}\n"))
            .unwrap_or_else(|e| panic!("{raw}: {e}"));
        assert_eq!(vars["V"], want, "V={raw}");
    }
}

/// T-SHARE-21: a space ends a reference too, inside double quotes (an
/// unquoted value would lose its trailing part to comment and space rules,
/// which is a separate matter).
#[test]
fn bare_reference_keeps_a_following_space_in_double_quotes() {
    let p = Parser::default();
    let vars = p
        .parse_content("B=app\nV=\"$B rest\"\nQ=\"$B'\"\n")
        .unwrap();
    assert_eq!(vars["V"], "app rest");
    assert_eq!(vars["Q"], "app'");
}

/// T-SHARE-21: an escaped dollar is not a reference, whatever follows.
#[test]
fn escaped_dollar_is_not_a_reference() {
    let p = Parser::default();
    let vars = p.parse_content("B=app\nV=\"\\$B/x\"\n").unwrap();
    assert_eq!(vars["V"], "$B/x");
}

/// T-SHARE-22: chained bare references, each with a terminator.
#[test]
fn bare_references_chain() {
    let p = Parser::default();
    let vars = p
        .parse_content("HOST=localhost\nBASE=http://$HOST:8080\nAPI=$BASE/api\n")
        .unwrap();
    assert_eq!(vars["API"], "http://localhost:8080/api");
}

/// T-SHARE-22 until 0.13.0, when this was a cycle. Top to bottom (D10), `$B` on
/// line 1 names nothing assigned yet, so it is kept like any undefined bare
/// reference, and `B` reads `A`'s settled value.
#[test]
fn bare_forward_reference_is_kept_not_a_cycle() {
    let vars = Parser::default().parse_content("A=$B/x\nB=$A/y\n").unwrap();
    assert_eq!((vars["A"].expose(), vars["B"].expose()), ("$B/x", "$B/x/y"));
}

#[test]
fn test_expansion_chained() {
    let p = Parser::default();
    let content = "BASE=http://localhost\nAPI=${BASE}/api\nFULL=${API}/v1";
    let vars = p.parse_content(content).unwrap();
    assert_eq!(vars["FULL"], "http://localhost/api/v1");
}

#[test]
fn test_expansion_disabled() {
    let p = Parser::new(ParserConfig {
        allow_expansion: false,
        ..Default::default()
    });
    let vars = p.parse_content("KEY=${OTHER}").unwrap();
    assert_eq!(vars["KEY"], "${OTHER}");
}

#[test]
fn test_undefined_brace_var_errors() {
    let p = Parser::default();
    let result = p.parse_content("KEY=${UNDEFINED}");
    assert!(result.is_err());
    match result.unwrap_err() {
        ParseError::UndefinedVariable { var, .. } => assert_eq!(var, "UNDEFINED"),
        e => panic!("expected UndefinedVariable, got {e:?}"),
    }
}

#[test]
fn test_undefined_bare_var_kept_literal() {
    // Bare $VAR references to undefined variables are kept as-is
    // (shell variables like $HOME are common in .env files).
    let p = Parser::default();
    let vars = p.parse_content("KEY=$UNDEFINED_BARE").unwrap();
    assert_eq!(vars["KEY"], "$UNDEFINED_BARE");
}

/// What was a cycle until 0.13.0 is a forward reference top to bottom (D10):
/// `${B}` on line 1 names nothing assigned yet.
#[test]
fn test_former_cycle_is_an_undefined_forward_reference() {
    let p = Parser::default();
    match p.parse_content("A=${B}\nB=${A}").unwrap_err() {
        ParseError::ForwardReference {
            line,
            var,
            assigned,
        } => {
            assert_eq!((line, var.as_str(), assigned), (1, "B", 2))
        }
        e => panic!("expected ForwardReference, got {e:?}"),
    }
}

/// Every reference reads a value already expanded (D10), so a long chain
/// never nests: it resolves even with `max_expansion_depth` at 2.
#[test]
fn test_long_chain_does_not_nest() {
    let p = Parser::new(ParserConfig {
        max_expansion_depth: 2,
        ..Default::default()
    });
    let mut content = String::from("K0=base\n");
    for i in 1..50 {
        content.push_str(&format!("K{i}=${{K{}}}\n", i - 1));
    }
    assert_eq!(p.parse_content(&content).unwrap()["K49"], "base");
}
// New test demonstrating order preservation:
#[test]
fn test_key_order_preserved() {
    let p = Parser::default();
    let content = "Z=last\nA=first\nM=middle";
    let vars = p.parse_content(content).unwrap();

    let keys: Vec<_> = vars.keys().collect();
    assert_eq!(keys, vec!["Z", "A", "M"]); // Insertion order preserved
}

// ── Real-world integration ────────────────────────────────────────────────

#[test]
fn test_real_world_dotenv() {
    let p = Parser::default();
    let content = r#"
# Database
DATABASE_URL=postgresql://user:pass@localhost:5432/mydb

# Django settings
SECRET_KEY="django-insecure-abc123"
DEBUG=True
ALLOWED_HOSTS=localhost,127.0.0.1 # dev only

# AWS
AWS_ACCESS_KEY_ID=AKIAIOSFODNN7EXAMPLE
AWS_SECRET_ACCESS_KEY="wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY"
AWS_REGION=us-east-1

# Computed
API_BASE=http://localhost:8000
API_V1=${API_BASE}/api/v1

# export style
export LEGACY_KEY=legacy_value
"#;
    let vars = p.parse_content(content).unwrap();

    assert_eq!(
        vars["DATABASE_URL"],
        "postgresql://user:pass@localhost:5432/mydb"
    );
    assert_eq!(vars["SECRET_KEY"], "django-insecure-abc123");
    assert_eq!(vars["DEBUG"], "True");
    assert_eq!(vars["ALLOWED_HOSTS"], "localhost,127.0.0.1");
    assert_eq!(vars["AWS_REGION"], "us-east-1");
    assert_eq!(vars["API_V1"], "http://localhost:8000/api/v1");
    assert_eq!(vars["LEGACY_KEY"], "legacy_value");
    assert_eq!(vars.len(), 10);
}

// ─── B1: `Document` ─────────────────────────────────────────────────────────

/// The strict reading of a document, pinned for every combination of up to
/// three lines drawn from fragments chosen to hit each branch, under each
/// setting that changes a branch (Q1).
///
/// Until 0.13.0 this compared against `legacy.rs`, the parser exactly as it was
/// before `Document` (v0.12.0 B1), frozen as an oracle; the two agreed on all
/// 220,675 readings. The oracle is gone and its answers are kept:
///
/// * one- and two-line files: every reading, in
///   `tests/golden/parser-fragments.txt`, so a change is a reviewable diff;
/// * three-line files: one FNV-1a digest per setting in the same file, since
///   their 214,375 readings would be megabytes.
///
/// A change to the parser that moves any reading fails here. If it is intended,
/// rerun with `UPDATE_GOLDEN=1` and review the diff; a moved digest with no
/// moved line means a three-line interaction changed.
#[test]
fn q1_parser_conformance_is_pinned() {
    const FRAGMENTS: &[&str] = &[
        "",
        "   ",
        "# comment",
        "  # A=1",
        "A=1",
        "A=2",
        "B=x # c",
        "export C=c",
        "a_lower=v",
        "1BAD=v",
        "my-key=v",
        "no separator",
        "=nokey",
        "E=\"q\"",
        "E='lit $A'",
        "F=`tick`",
        "G=\"open",
        "close\"",
        "H='open",
        "end'",
        "I=\"esc \\\" still open",
        "J=\"a\" trailing",
        "K=${A}",
        "L=${NOPE}",
        "L=fine",
        "M=$A/x",
        "N=\\$A",
        "O=\"\\$A\"",
        "P=${P}",
        "Q=${R}",
        "R=${Q}",
        "COLOR=#ff0000",
        "S=\"x\\ty\"",
    ];
    let configs: [(&str, ParserConfig); 5] = [
        ("default", ParserConfig::default()),
        (
            "no-expansion",
            ParserConfig {
                allow_expansion: false,
                ..Default::default()
            },
        ),
        (
            "strict",
            ParserConfig {
                strict: true,
                ..Default::default()
            },
        ),
        (
            "no-multiline",
            ParserConfig {
                allow_multiline: false,
                ..Default::default()
            },
        ),
        (
            "raw",
            ParserConfig {
                allow_inline_comments: false,
                trim_values: false,
                ..Default::default()
            },
        ),
    ];
    let show = |r: ParseResult<(Vars, IndexMap<String, usize>)>| match r {
        Ok((vars, lines)) => format!("{:?}", (crate::core::secret::exposed_map(&vars), lines)),
        Err(e) => format!("Err({e:?})"),
    };
    // FNV-1a, 64-bit: stable across Rust versions, unlike `DefaultHasher`.
    let fnv = |h: &mut u64, s: &str| {
        for b in s.bytes().chain([0xff]) {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };

    let mut out = String::from(
        "# Parser conformance (Q1): the strict reading of every one- and two-line file\n\
         # built from the fragments in core/parser/tests.rs, per setting, then one\n\
         # digest per setting over every three-line file. Regenerate with\n\
         # UPDATE_GOLDEN=1 and review the diff.\n",
    );
    for (name, config) in &configs {
        let p = Parser::new(config.clone());
        out.push_str(&format!("\n## {name}\n"));
        for a in FRAGMENTS {
            let f = format!("{a}\n");
            out.push_str(&format!("{f:?} => {}\n", show(p.parse_content_located(&f))));
            for b in FRAGMENTS {
                let f = format!("{a}\n{b}\n");
                out.push_str(&format!("{f:?} => {}\n", show(p.parse_content_located(&f))));
            }
        }
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for a in FRAGMENTS {
            for b in FRAGMENTS {
                for c in FRAGMENTS {
                    let f = format!("{a}\n{b}\n{c}");
                    fnv(&mut h, &show(p.parse_content_located(&f)));
                }
            }
        }
        out.push_str(&format!("three-line digest: {h:016x}\n"));
    }

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/parser-fragments.txt");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &out).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; run with UPDATE_GOLDEN=1", path.display()));
    if want != out {
        let first = want
            .lines()
            .zip(out.lines())
            .find(|(w, g)| w != g)
            .map(|(w, g)| format!("\n  pinned: {w}\n  now:    {g}"))
            .unwrap_or_default();
        panic!(
            "a parser reading moved (tests/golden/parser-fragments.txt); first difference:{first}\n\
             If it is intended, rerun with UPDATE_GOLDEN=1 and review the diff."
        );
    }
}

#[test]
fn b1_every_problem_is_reported_with_its_line() {
    let doc = Parser::default().parse_document("A=1\nnot a line\nB=2\na/b=x\nC=\"x\" junk\nD=4\n");
    let lines: Vec<usize> = doc.problems.iter().map(|p| p.span.line).collect();
    assert_eq!(lines, [2, 4, 5]);
    assert!(matches!(
        doc.problems[1].error,
        ParseError::InvalidKey { .. }
    ));
    assert_eq!(doc.problems[0].raw, "not a line");
    // Reading carried on around them.
    let keys: Vec<&str> = doc.entries.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(keys, ["A", "B", "D"]);
}

#[test]
fn b1_an_unterminated_quote_spans_to_the_end_of_the_file() {
    let doc = Parser::default().parse_document("A=1\nB=\"open\nC=3\nD=4\n");
    assert_eq!(doc.entries.len(), 1);
    assert_eq!(doc.problems.len(), 1);
    let p = &doc.problems[0];
    assert!(matches!(
        p.error,
        ParseError::UnterminatedString { line: 2 }
    ));
    assert_eq!(
        p.span,
        Span {
            line: 2,
            end_line: 4
        }
    );
    assert_eq!(p.raw, "B=\"open\nC=3\nD=4");
}

#[test]
fn b1_duplicates_are_kept_and_the_last_one_counts() {
    let doc = Parser::default().parse_document("K=sk_live_x\nOTHER=1\nK=\n");
    let ks: Vec<(&str, &str, usize)> = doc
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.value.expose(), e.span.line))
        .collect();
    assert_eq!(ks, [("K", "sk_live_x", 1), ("OTHER", "1", 2), ("K", "", 3)]);
    // First position, last value and line: what the parser always returned.
    assert_eq!(
        format!("{:?}", crate::core::secret::exposed_map(&doc.vars())),
        r#"{"K": "", "OTHER": "1"}"#
    );
    assert_eq!(format!("{:?}", doc.lines()), r#"{"K": 3, "OTHER": 2}"#);
}

#[test]
fn b1_entries_carry_their_form_and_comments_are_kept() {
    let doc = Parser::default()
        .parse_document("# top\nexport A='x'\nB=\"l1\nl2\"\n  #   indented\nC=plain\n");
    let a = &doc.entries[0];
    assert!(a.exported);
    assert_eq!((a.quote, a.raw.expose()), (Some('\''), "export A='x'"));
    let b = &doc.entries[1];
    assert_eq!(
        b.span,
        Span {
            line: 3,
            end_line: 4
        }
    );
    assert_eq!(
        (b.value.expose(), b.raw.expose()),
        ("l1\nl2", "B=\"l1\nl2\"")
    );
    assert_eq!(doc.entries[2].quote, None);
    let comments: Vec<(usize, &str)> = doc
        .comments
        .iter()
        .map(|c| (c.line, c.text.as_str()))
        .collect();
    assert_eq!(comments, [(1, " top"), (5, "   indented")]);
}

#[test]
fn b1_an_expansion_error_keeps_its_entry_and_names_its_line() {
    let doc = Parser::default().parse_document("A=1\nB=${NOPE}\nC=${A}\nD=${ALSO_NOPE}\n");
    let lines: Vec<usize> = doc.problems.iter().map(|p| p.span.line).collect();
    assert_eq!(lines, [2, 4]);
    assert_eq!(doc.vars()["B"], "${NOPE}");
    assert_eq!(doc.vars()["C"], "1");
}

/// A leading UTF-8 BOM is skipped and recorded (B2 P0.1). It used to be read
/// into the first key, and the file was refused with an invalid key whose
/// fault was invisible. Only a leading one: a BOM further down is still text.
#[test]
fn p0_1_a_leading_bom_is_skipped_and_recorded() {
    let doc = Parser::default().parse_document("\u{feff}K=v\nL=w\n");
    assert!(doc.bom);
    assert!(doc.is_clean(), "{:?}", doc.problems);
    assert_eq!(doc.entries[0].key, "K");
    assert_eq!(doc.entries[0].span, Span::line(1));
    assert_eq!(
        Parser::default().parse_content("\u{feff}K=v\n").unwrap()["K"],
        "v"
    );

    assert!(!Parser::default().parse_document("K=v\n").bom);
    let later = Parser::default().parse_document("K=v\n\u{feff}L=w\n");
    assert!(!later.bom);
    assert_eq!(
        later.problems.len(),
        1,
        "a BOM past the start is still refused"
    );
}

/// `${VAR:-d}` and its five siblings read as Docker Compose reads them (B2 P0.2).
/// Every one was an undefined-variable error before, so no working file changes.
/// The values below were measured with Compose v5.3.1; the conformance fixture
/// `edge_21_default_family` pins the rest.
#[test]
fn p0_2_default_and_alternative_forms_read_as_compose_does() {
    let vars = Parser::default()
        .parse_content("X=1\nE=\nB=bee\nA=${E:-d}\nC=${E-d}\nD=${E:+alt}\nF=${X+alt}\nG=${NOPE:-$B}/x\nH='${NOPE:-d}'\n")
        .unwrap();
    assert_eq!(vars["A"], "d", "`:-` treats empty as unset");
    assert_eq!(vars["C"], "", "`-` does not");
    assert_eq!(vars["D"], "");
    assert_eq!(vars["F"], "alt");
    assert_eq!(vars["G"], "bee/x", "the default is expanded");
    assert_eq!(vars["H"], "${NOPE:-d}", "single quotes stay literal");

    let off = Parser::new(ParserConfig {
        allow_expansion: false,
        ..ParserConfig::default()
    });
    assert_eq!(
        off.parse_content("A=${NOPE:-d}").unwrap()["A"],
        "${NOPE:-d}"
    );
}

/// `${VAR:?message}` refuses the file, naming the variable and not the message, and a
/// `${` inside a default stays an error (Compose reads it; evnx does not yet).
#[test]
fn p0_2_a_required_variable_names_itself_only() {
    let err = Parser::default()
        .parse_content("X=1\nR=${NOPE:?must be set}\n")
        .unwrap_err();
    assert!(
        matches!(&err, ParseError::RequiredVariable { line: 2, var, message }
            if var == "NOPE" && message == "is not set or is empty"),
        "{err:?}"
    );
    assert_eq!(
        err.to_string(),
        "Required variable at line 2: ${NOPE} is not set or is empty"
    );
    let empty = Parser::default().parse_content("E=\nR=${E:?}").unwrap_err();
    assert!(
        empty.to_string().ends_with("${E} is not set or is empty"),
        "{empty}"
    );
    assert_eq!(
        Parser::default().parse_content("E=\nR=${E?}").unwrap()["R"],
        ""
    );

    assert!(matches!(
        Parser::default()
            .parse_content("B=1\nA=${NOPE:-${B}}")
            .unwrap_err(),
        ParseError::UndefinedVariable { .. }
    ));
}

/// `export` is a keyword only when whitespace follows it (B2 P0.4). It was
/// stripped as a bare prefix, so `exporter=1` became `er=1`, silently. Measured
/// with Compose v5.3.1: it keeps `exporter`, `exports_dir` and `exportD`.
#[test]
fn p0_4_export_is_a_keyword_only_before_whitespace() {
    let doc = Parser::default().parse_document("exporter=1\nexports_dir=/x\nexport\tTAB=3\n");
    let keys: Vec<(&str, bool)> = doc
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.exported))
        .collect();
    assert_eq!(
        keys,
        [("exporter", false), ("exports_dir", false), ("TAB", true)]
    );
    assert!(doc.is_clean(), "{:?}", doc.problems);
    assert_eq!(line_opens_multiline("exporter=\"a"), Some('"'));
}

/// `export =v` and a bare `export` say what is wrong rather than `Invalid key: ''`.
#[test]
fn p0_4_export_with_no_key_says_so() {
    for content in ["export =v\n", "export\n", "export   \n"] {
        let err = Parser::default().parse_content(content).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Invalid format at line 1: `export` is followed by no key",
            "{content:?}"
        );
    }
}

/// A carriage return that ends no CRLF line is found, wherever it is (B2 P0.5).
/// The reading does not change; `validate` and `doctor` warn from this.
#[test]
fn p0_5_a_lone_carriage_return_is_found_and_crlf_is_not() {
    let keys = |content: &str| -> Vec<String> {
        Parser::default()
            .parse_document(content)
            .lone_carriage_returns()
            .map(|e| e.key.clone())
            .collect()
    };
    assert_eq!(keys("K=v\rL=w\r"), ["K"]);
    assert_eq!(keys("A=1\nQ=\"x\ry\"\n"), ["Q"]);
    assert!(
        keys("A=1\r\nB=\"x\r\ny\"\r\n").is_empty(),
        "CRLF is a line ending"
    );
    assert!(
        keys("E=\"a\\rb\"\n").is_empty(),
        "an escaped \\r is text, not a CR"
    );
}

/// A NUL byte in a value is found (B2 P0.6). The reading does not change;
/// `validate` and `doctor` report it as an error.
#[test]
fn p0_6_a_nul_byte_in_a_value_is_found() {
    let doc = Parser::default().parse_document("A=1\nK=a\0b\nQ=\"x\0y\"\n");
    let keys: Vec<&str> = doc.nul_bytes().map(|e| e.key.as_str()).collect();
    assert_eq!(keys, ["K", "Q"]);
    assert_eq!(
        Parser::default()
            .parse_document("A=1\n")
            .nul_bytes()
            .count(),
        0
    );
}

/// D10 (0.13.0 P1): expansion runs top to bottom, each reference resolving
/// against the values assigned above it. Every Compose reading here was
/// measured with Docker Compose v5.7.0.
#[test]
fn p1_d10_expansion_runs_top_to_bottom() {
    let vars = |content: &str| Parser::default().parse_content(content).unwrap();
    let err = |content: &str| Parser::default().parse_content(content).unwrap_err();

    // Reassigned after a reference: Compose reads A=1, and now so does evnx.
    let v = vars("B=1\nA=${B}\nB=2\n");
    assert_eq!((v["A"].expose(), v["B"].expose()), ("1", "2"));
    // Through another variable, the value seen is the one assigned so far.
    assert_eq!(vars("B=1\nC=${B}\nA=${C}\nB=2\n")["A"], "1");
    // A value built on its earlier self: an error until 0.13.0, now Compose's 13.
    assert_eq!(vars("A=1\nA=${A}3\n")["A"], "13");
    assert_eq!(vars("A=1\nA=2\nA=${A}3\n")["A"], "23");

    // A forward `${B}` is undefined: `${NOPE}` is an error by design, not "".
    // It says where `B` is assigned, so the reader knows which line to move.
    assert!(matches!(
        err("A=${B}x\nB=1\n"),
        ParseError::ForwardReference { line: 1, ref var, assigned: 2 } if var == "B"
    ));
    // So is a self-reference with nothing above it.
    assert!(matches!(
        err("A=${A}\n"),
        ParseError::UndefinedVariable { .. }
    ));
    // A forward bare `$B` is kept, as any undefined bare reference is.
    assert_eq!(vars("A=$B/x\nB=1\n")["A"], "$B/x");
    // A default covers a forward reference.
    assert_eq!(vars("A=${B:-d}\nB=1\n")["A"], "d");

    // A shadowed entry that fails is not a problem while nothing reads it...
    assert_eq!(vars("A=${NOPE}\nA=1\n")["A"], "1");
    // ...and is one when a later entry reads it before it is reassigned.
    assert!(matches!(
        err("A=${NOPE}\nB=${A}\nA=1\n"),
        ParseError::UndefinedVariable { line: 1, .. }
    ));

    // A settled value's `$` is not expanded again on lookup.
    assert_eq!(vars("B=x$y\nA=${B}\n")["A"], "x$y");
    assert_eq!(vars("B=\"\\${C}\"\nC=1\nA=${B}\n")["A"], "${C}");
    // Literal forms stay literal.
    assert_eq!(vars("A='${B}'\nB=1\n")["A"], "${B}");

    // The first problem, in line order, is the one the strict reading returns.
    assert!(matches!(
        err("A=${X}\nB=${Y}\n"),
        ParseError::UndefinedVariable { line: 1, ref var } if var == "X"
    ));
}

/// D12 (0.13.0 P1): the parser accepts the names Docker Compose accepts,
/// measured with Compose v5.7.0: letters (Unicode too), digits (first too),
/// `_`, `.`, `-`, `[` and `]`.
#[test]
fn p1_d12_keys_compose_accepts_are_read() {
    let vars = |content: &str| Parser::default().parse_content(content).unwrap();
    for key in [
        "my.key", "my-key", "1FOO", "café", "ÜBER", "a[0]", "-lead", ".lead", "x.", "日本",
    ] {
        assert_eq!(vars(&format!("{key}=1\n"))[key], "1", "{key}");
    }
    let v = vars("spring.datasource.url=jdbc:x\nexport my-key=2\n");
    assert_eq!(
        (v["spring.datasource.url"].expose(), v["my-key"].expose()),
        ("jdbc:x", "2")
    );
}

/// D12: what Compose refuses, evnx refuses, and the message says what a key
/// may hold. Strict mode names its own reason.
#[test]
fn p1_d12_an_invalid_key_says_why() {
    let msg = |p: &Parser, content: &str| p.parse_content(content).unwrap_err().to_string();
    let p = Parser::default();
    for key in ["a/b", "a@b", "a+b", "a$b", "a:b", "a{b}", "a'b"] {
        assert_eq!(
            msg(&p, &format!("{key}=1\n")),
            format!(
                "Invalid key at line 1: the {} characters before the '=' (not shown): a key holds letters, digits, _, ., -, [ and ], \
                 as Docker Compose accepts",
                key.chars().count()
            ),
        );
    }
    let strict = Parser::new(ParserConfig {
        strict: true,
        ..ParserConfig::default()
    });
    assert_eq!(
        msg(&strict, "lower=1\n"),
        "Invalid key at line 1: 'lower': strict mode requires uppercase keys"
    );
    assert_eq!(
        msg(&strict, "my.key=1\n"),
        "Invalid key at line 1: 'my.key': strict mode requires uppercase keys"
    );
    // Strict asks for uppercase, not for a shell name.
    assert_eq!(strict.parse_content("MY.KEY=1\n").unwrap()["MY.KEY"], "1");
}

/// D12: `${my.key}` resolves; a bare `$my.key` stops at the `.`, as in
/// Compose. `${my-key}` is `${my}` with the default `key`, as in Compose and
/// the shell, so a name with `-` cannot be referenced in braces.
///
/// ⚠️ Compose itself refuses `${my.key}` ("Invalid template", v5.7.0); evnx
/// resolving it is the owner's decision (PARSER-DECISIONS.md D12, option B).
#[test]
fn p1_d12_references_to_dotted_names() {
    let vars = |content: &str| Parser::default().parse_content(content).unwrap();
    assert_eq!(vars("my.key=1\nA=${my.key}\n")["A"], "1");
    assert_eq!(vars("a[0]=1\nA=${a[0]}\n")["A"], "1");
    assert_eq!(vars("café=1\nA=${café}\n")["A"], "1");
    assert_eq!(vars("my=X\nA=$my.key\n")["A"], "X.key");
    assert_eq!(vars("my.key=1\nA=$my.key\n")["A"], "$my.key");
    assert_eq!(vars("my-key=1\nA=${my-key}\n")["A"], "key");
    assert_eq!(vars("my=X\nmy-key=1\nA=${my-key}\n")["A"], "X");
}

/// PARSER-DOLLAR-DOC: `ab$cd` with `cd` unset stays `ab$cd`. Docker Compose
/// reads it as `ab`. evnx keeps the text so a password containing `$` is never
/// shortened without a word; `${cd:-}` is how a file asks for the Compose
/// reading (the variable, or nothing), and `'ab$cd'` is literal for both.
/// `${cd}` unset stays an error.
#[test]
fn a_bare_dollar_name_that_is_unset_stays_literal() {
    let p = Parser::default();
    let vars = p.parse_content("PASS=ab$cd\n").unwrap();
    assert_eq!(vars["PASS"], "ab$cd");

    let vars = p.parse_content("PASS=ab${cd:-}\n").unwrap();
    assert_eq!(vars["PASS"], "ab");
    let vars = p.parse_content("cd=X\nPASS=ab${cd:-}\n").unwrap();
    assert_eq!(vars["PASS"], "abX");
    let vars = p.parse_content("PASS='ab$cd'\n").unwrap();
    assert_eq!(vars["PASS"], "ab$cd", "single quotes: no expansion");

    assert!(p.parse_content("PASS=ab${cd}\n").is_err());
}

// ── Where a multiline value closes ────────────────────────────────────────

/// The first unescaped quote closes, whatever follows it on its line. It used
/// to be "the line ends with a quote", so a comment there made the value take
/// the variables below it, up to the next line that did.
#[test]
fn a_comment_after_a_multiline_close_takes_no_variables() {
    let p = Parser::default();
    for q in ['"', '\'', '`'] {
        for tail in ["", "   ", " # tail", "# tail", " # it's \"quoted\" `x`"] {
            for next in ["B=2", "B=\"2\"", "B='2'"] {
                for eol in ["\n", "\r\n"] {
                    let src = format!("A={q}l1{eol}l2{q}{tail}{eol}{next}{eol}");
                    let doc = p.parse_document(&src);
                    assert!(doc.is_clean(), "{src:?}: {:?}", doc.problems[0].describe());
                    let vars = doc.vars();
                    assert_eq!(vars["A"], "l1\nl2", "{src:?}");
                    assert_eq!(vars["B"], "2", "{src:?}");
                    assert_eq!(doc.entries[0].span.end_line, 2, "{src:?}");
                }
            }
        }
    }
}

/// Text after the close is refused as it is on one line: counted, never shown,
/// and the next line is read as a line.
#[test]
fn text_after_a_multiline_close_is_a_problem_on_that_value_only() {
    let p = Parser::default();
    for tail in ["CANARY", " CANARY", " CANARY\"", "CANARY='x'"] {
        let doc = p.parse_document(&format!("A=\"l1\nl2\"{tail}\nB=\"2\"\n"));
        assert_eq!(doc.problems.len(), 1, "{tail}");
        let said = doc.problems[0].describe();
        assert!(
            said.starts_with("Line 1: ") && said.contains("on line 2,"),
            "{said}"
        );
        assert!(!said.contains("CANARY"), "{said}");
        assert_eq!(doc.vars()["B"], "2");
        assert!(!doc.vars().contains_key("A"));
    }
    // JSON with bare quotes in double quotes: closes at the first of them.
    let doc = p.parse_document("A=\"{\n  \"x\": 1\n}\"\nB=2\n");
    assert!(!doc.is_clean());
    assert_eq!(doc.vars()["B"], "2");
    // Escaped, or in single quotes, it is a value.
    let vars = p.parse_content("A=\"{\n  \\\"x\\\": 1\n}\"\nC='{\n  \"x\": 1\n}'\n");
    let vars = vars.unwrap();
    assert_eq!(vars["A"], "{\n  \"x\": 1\n}");
    assert_eq!(vars["C"], "{\n  \"x\": 1\n}");
}

/// An even run of backslashes before the quote closes, an odd one does not.
#[test]
fn backslashes_before_a_multiline_close() {
    let p = Parser::default();
    let vars = p.parse_content("A=\"l1\nl2\\\\\" # c\nB=2\n").unwrap();
    assert_eq!(vars["A"], "l1\nl2\\");
    let vars = p.parse_content("A=\"l1\nl2\\\" # c\nl3\"\nB=2\n").unwrap();
    assert_eq!(vars["A"], "l1\nl2\" # c\nl3");
    // Literal quotes have no escape.
    let vars = p.parse_content("A='l1\nl2\\' # c\nB=2\n").unwrap();
    assert_eq!(vars["A"], "l1\nl2\\");
}

/// The opening line: blanks after `=` are not part of the value, blanks at its
/// end are.
#[test]
fn the_opening_line_of_a_multiline_value_is_kept_as_written() {
    let p = Parser::default();
    let read = |s: &str| p.parse_content(s).unwrap()["A"].expose().to_string();
    assert_eq!(read("A= \"l1\nl2\"\n"), "l1\nl2");
    assert_eq!(read("A=\"l1  \nl2\"\n"), "l1  \nl2");
    assert_eq!(read("export A =  'l1\t\nl2'\n"), "l1\t\nl2");
    assert_eq!(read("A=\"l1  \r\nl2\"\r\n"), "l1  \nl2");
}

/// What `set` does with such a file: only the value changes, the comment and
/// the next variable stay.
#[test]
fn set_keeps_the_comment_after_a_multiline_value() {
    let src = "M=\"l1\nl2\" # tail\nAPI_TOKEN=\"next\"\n";
    let edit = crate::core::env_set::set(src, "M", "new", ".env").unwrap();
    assert_eq!(edit.text, "M=\"new\" # tail\nAPI_TOKEN=\"next\"\n");
    assert_eq!(edit.old.as_deref(), Some("l1\nl2"));
    let edit = crate::core::env_set::set(src, "API_TOKEN", "n", ".env").unwrap();
    assert_eq!(edit.text, "M=\"l1\nl2\" # tail\nAPI_TOKEN=\"n\"\n");
    let crlf = "M=\"l1\r\nl2\"\r\nB=2\r\n";
    let edit = crate::core::env_set::set(crlf, "M", "new", ".env").unwrap();
    assert_eq!(edit.text, "M=\"new\"\r\nB=2\r\n");
}

/// What the parser drops is still in the file, so `scan` reads it: a comment
/// after a value, and every line of a problem, with or without a `=`.
#[test]
fn scan_reads_trailing_comments_and_refused_lines() {
    use crate::core::secretscan::engine::{Context, Kind, scan_text};
    use crate::core::secretscan::{DetectorRegistry, PatternSet, rules::builtin_rules};
    let registry =
        DetectorRegistry::new().with_patterns(PatternSet::compile(&builtin_rules()).unwrap());
    let lines = |text: &str| -> Vec<usize> {
        let ctx = Context {
            path: ".env",
            kind: Kind::Dotenv,
            document: None,
            leaves: None,
            registry: &registry,
            rules_only: false,
        };
        scan_text(text, &ctx).iter().map(|f| f.line).collect()
    };
    let key = concat!("AKIA", "4OZRMFJ3VREALKEY");
    assert_eq!(lines(&format!("A=1\nPORT=3000 # old {key}\n")), [2]);
    assert_eq!(lines(&format!("A='1' # {key}\n")), [1]);
    assert_eq!(lines(&format!("A=\"l1\nl2\" # {key}\nB=2\n")), [2]);
    assert_eq!(lines(&format!("A=1\n{key}\n")), [2]);
    // Refused since a quote inside the value closes it; still scanned.
    assert_eq!(lines(&format!("A=\"{{\n \"k\": \"{key}\",\n}}\"\n")), [2]);
    assert!(lines("PORT=3000 # the web port\nA=\"l1\nl2\" # tail\n").is_empty());
}
