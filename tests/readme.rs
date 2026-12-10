//! The README's Rust code, checked against the tests that run it.

/// `cargo test` builds `tests/bitbucket.rs`, so the code the README tells developers to copy
/// compiles and logs a user in. At a glance sums the calls up from several places, so the check
/// starts at Contents.
#[test]
fn the_readme_code_is_tested() {
    let tests: Vec<&str> = include_str!("bitbucket.rs")
        .lines()
        .map(str::trim)
        .collect();

    let (_, guide) = include_str!("../README.md")
        .split_once("\n## Contents")
        .expect("the README has a Contents section after At a glance");

    for block in guide.split("```rust\n").skip(1) {
        let block = block.split_once("```").expect("the block ends").0;
        let lines: Vec<&str> = block.lines().map(str::trim).collect();
        assert!(
            tests.windows(lines.len()).any(|window| window == lines),
            "tests/bitbucket.rs lacks this README code:\n{block}"
        );
    }
}
