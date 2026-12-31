//! How a `.env` is read, and what messages repeat from it (0.17.1).

mod support;

use support::{Project, run, run_with};

/// Stands where a secret would be.
fn mark() -> String {
    ["CANARY", "9zQ"].concat()
}

fn pem(body: &str) -> String {
    let kind = ["PRIVATE", "KEY"].join(" ");
    format!("-----BEGIN {kind}-----\n{body}-----END {kind}-----\n")
}

/// A comment after a multi-line value ends the value: the next variable stays
/// a variable of its own.
#[test]
fn a_comment_after_a_multi_line_value_hides_nothing() {
    let text = "M=\"l1\nl2\" # tail\nAPI_TOKEN=\"real\"\n";
    let p = Project::new().env(text).example("M=\nAPI_TOKEN=\n");
    let out = run(p.path(), &["get", "M", "--reveal"]);
    out.assert_code(0);
    assert_eq!(out.stdout.trim_end(), "l1\nl2");
    run(p.path(), &["validate", "--fix", "--yes"]);
    assert_eq!(p.read(".env"), text);
    run(p.path(), &["set", "M=new", "--yes"]).assert_code(0);
    assert!(
        p.read(".env").contains(" # tail\nAPI_TOKEN=\"real\"\n"),
        "{}",
        p.read(".env")
    );
}

/// A bare quote inside a double-quoted multi-line value is an error on the line
/// that opened it, with what to write instead; single quotes hold the same text.
#[test]
fn a_bare_quote_inside_a_multi_line_value_is_refused() {
    let p = Project::new().env("A=\"{\n \"x\": 1\n}\"\n");
    run(p.path(), &["parse"])
        .assert_code(1)
        .assert_contains("put single quotes around the whole value");
    let p = Project::new().env("A='{\n \"x\": 1\n}'\n");
    let out = run(p.path(), &["get", "A", "--reveal"]);
    out.assert_code(0);
    assert_eq!(out.stdout.trim_end(), "{\n \"x\": 1\n}");
}

/// No error repeats text that may be part of a value.
#[test]
fn messages_do_not_repeat_the_line() {
    let m = mark();
    let lines = [
        format!("https://bob:{m}@db.example.com/x?sslmode=require"),
        format!("Authorization: Bearer {m}+/x="),
        format!("MIIEvQ/{m}+x=="),
        m.clone(),
        format!("K=\"a\"{m}"),
        format!("K=\"a\nb\"{m}"),
        format!("K=\"{m}"),
        format!("K=ab${{{m}"),
        format!("K=ab${{{m}}}"),
        format!("K=${{x:?{m}}}"),
        format!("K=${{x:-${{{m}}}"),
        format!("{{\"token\": \"{m}\"}}"),
        format!("K={}", pem(&format!("{m}/x=\n{m}=\n"))),
        pem(&format!("{m}=\n")),
    ];
    for line in lines {
        let p = Project::new().env(&format!("{line}\n")).example("K=\n");
        for args in [
            &["parse"][..],
            &["validate"],
            &["validate", "--format", "github"],
            &["diff"],
            &["convert", "--to", "json"],
            &["doctor"],
        ] {
            let out = run(p.path(), args);
            assert!(!out.all().contains(&m), "{line}\n{args:?}\n{}", out.all());
        }
    }
}

/// The names that can be shown still are.
#[test]
fn messages_still_name_a_variable() {
    let p = Project::new().env("A=${DB_HOST}\n");
    run(p.path(), &["parse"]).assert_contains("${DB_HOST} is not defined");
    let p = Project::new().env("A=1\nTEST_VAR\n").example("A=\n");
    run(p.path(), &["diff"]).assert_contains("write it as `TEST_VAR=`");
}

/// The change list of `undo` holds names only, also when the file has an
/// unquoted key in it.
#[test]
fn undo_lists_no_line_of_a_key() {
    let m = mark();
    for body in [
        format!("KEY={}", pem(&format!("MIIEvQ+x/y\nwJal{m}==\n"))),
        // The same lines without the BEGIN and END around them.
        format!("KEY=MIIEvQ\nMIIEvQ+x/y\nwJal{m}=\n"),
    ] {
        let p = Project::new().git().env("A=1\n");
        run(p.path(), &["set", "B=2", "--yes"]).assert_code(0);
        std::fs::write(p.join(".env"), format!("A=1\n{body}")).unwrap();
        let out = run(p.path(), &["undo", "--dry-run"]);
        out.assert_code(0).assert_contains("cannot read");
        assert!(!out.all().contains(&m), "{}", out.all());
    }
}

/// `restore --inspect` lists names only, for the same file.
#[test]
fn restore_inspect_lists_no_line_of_a_key() {
    let m = mark();
    let p = Project::new()
        .git()
        .env(&format!("A=1\nKEY={}", pem(&format!("MIIEvQ{m}=\n"))));
    let pw = [("EVNX_PASSWORD", "correct horse battery")];
    run_with(p.path(), &["backup"], &pw, None).assert_code(0);
    let out = run_with(
        p.path(),
        &["restore", ".env.backup", "--inspect"],
        &pw,
        None,
    );
    out.assert_code(0).assert_contains("KEY");
    assert!(!out.all().contains(&m), "{}", out.all());
}

/// Single quotes keep one assignment literal, not every later one of that name.
#[test]
fn a_literal_assignment_does_not_bind_the_next_one() {
    let p = Project::new().env("A='x'\nB=2\nA=$B\nC='$B'\n");
    for (name, value) in [("A", "2"), ("C", "$B")] {
        let out = run(p.path(), &["get", name, "--reveal"]);
        out.assert_code(0);
        assert_eq!(out.stdout.trim_end(), value);
    }
}

/// A move that would change what a value reads is refused, naming both keys.
#[test]
fn align_refuses_a_move_that_changes_a_value() {
    for reference in ["${HOST:-localhost}", "$HOST"] {
        let env = format!("HOST=db.prod\nURL=http://{reference}/x\n");
        let p = Project::new().example("URL=\nHOST=\n").env(&env);
        run(p.path(), &["align"])
            .assert_code(2)
            .assert_contains("the order of HOST and URL");
        assert_eq!(p.read(".env"), env);
        let p = Project::new().example("HOST=\nURL=\nZ=\n").env(&env);
        run(p.path(), &["align"]).assert_code(0);
    }
}

/// A key pasted without quotes is one finding, at the line that opens it.
#[test]
fn scan_reports_an_unquoted_key_once() {
    let body = "MIIBOgIBAAJBAKj34GkxFhD90vcNLYLInFEX6Ppy1tPf9Cnzj4p4WGeKLs1Pt8Qu\n";
    let p = Project::new().env(&format!("A=1\nTLS={}", pem(body)));
    let out = run(p.path(), &["scan", ".env", "--format", "json"]);
    out.assert_code(1);
    assert_eq!(out.stdout.matches("\"line\"").count(), 1, "{}", out.stdout);
}
