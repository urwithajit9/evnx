//! The owner's manual pass over `evnx init` 0.16.1 (39 tests, 2026-12-11 →
//! 13), replayed on every run (0.16.2). Each test is a scene of
//! `tests/demos/run-init-manual-demo.sh` and must print exactly
//! `tests/golden/demos/init-manual/<scene>.txt`; its checks are the 0.16.2
//! behaviour the pass asked for (plan-0.16.2 E1-E6). The interactive steps
//! are in `tests/init_pty.rs`, named in each scene.
//!
//! Regenerate after an intended change, then read the diff:
//!
//! ```bash
//! UPDATE_GOLDEN=1 cargo test --all-features --test init_manual_runner
//! git diff tests/golden/demos/init-manual/
//! ```
#![cfg(target_os = "linux")]

mod support;

demo_scenes!(
    "init-manual",
    t01 => "T01",
    t02 => "T02",
    t03 => "T03",
    t04 => "T04",
    t05 => "T05",
    t06 => "T06",
    t07 => "T07",
    t08 => "T08",
    t09 => "T09",
    t10 => "T10",
    t11 => "T11",
    t12 => "T12",
    t13 => "T13",
    t14 => "T14",
    t15 => "T15",
    t16 => "T16",
    t17 => "T17",
    t18 => "T18",
    t19 => "T19",
    t20 => "T20",
    t21 => "T21",
    t22 => "T22",
    t23 => "T23",
    t24 => "T24",
    t25 => "T25",
    t26 => "T26",
    t27 => "T27",
    t28 => "T28",
    t29 => "T29",
    t30 => "T30",
    t31 => "T31",
    t32 => "T32",
    t33 => "T33",
    t34 => "T34",
    t35 => "T35",
    t36 => "T36",
    t37 => "T37",
    t38 => "T38",
);
