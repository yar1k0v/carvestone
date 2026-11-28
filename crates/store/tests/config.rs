//! `stone/config.yml` parsing, through the public `Config::parse`.

use carvestone_store::Config;

/// A valid config parses, and a wrong value is refused. A `command` key in `scip_indexes` is refused
/// on purpose: config never runs anything.
#[test]
fn a_wrong_config_value_is_refused() {
    assert!(Config::parse("project: x\n").is_ok());
    assert_eq!(Config::parse("format: 2\n").unwrap().format, 2);
    for yaml in [
        "format: two\n",
        "format: 0\n",
        "scip_indexes:\n  - file: .scip/j.scip\n    language: java\n    extensions: [java]\n    command: scip-java index\n",
        "scip_indexes:\n  - file: ../j.scip\n    language: java\n    extensions: [java]\n",
    ] {
        assert!(Config::parse(yaml).is_err(), "{yaml:?} was accepted");
    }
}
