//! Reading SCIP symbol strings as declarations of ours.

use carvestone_graph::scip_symbol;

/// A declaration reads with its own name; a parameter, a local and plain text are refused.
#[test]
fn a_scip_symbol_reads_as_a_declaration_or_is_refused() {
    let declarations = [
        ("semanticdb maven com.example 1.0 com/example/Greeter#", "Greeter"),
        ("semanticdb maven com.example 1.0 com/example/Greeter#greet().", "greet"),
        (
            "scip-go gomod github.com/acme/app 1.0.0 `github.com/acme/app/util`/Helper().",
            "Helper",
        ),
    ];
    for (symbol, name) in declarations {
        let found = scip_symbol(symbol).unwrap_or_else(|| panic!("{symbol} was refused"));
        assert_eq!(found.name, name, "{symbol}");
    }
    for symbol in [
        "semanticdb maven com.example 1.0 com/example/Greeter#greet().(who)",
        "local 12",
        "not a symbol",
    ] {
        assert!(scip_symbol(symbol).is_none(), "{symbol}");
    }
}
