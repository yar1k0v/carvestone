use carvestone_engine::tiers::{Part, fit};

fn doc_lines() -> Vec<String> {
    (0..10).map(|n| format!("doc text line {n:02}...")).collect()
}

fn precedent_lines() -> Vec<String> {
    (0..2).map(|n| format!("prec {n}...")).collect()
}

/// One critical task line, then two optional parts.
fn example_parts() -> Vec<Part> {
    vec![
        Part::critical("task", vec!["task CS-1".to_string()]),
        Part::optional("doc text", None, doc_lines()),
        Part::optional("precedents", None, precedent_lines()),
    ]
}

#[test]
fn every_budget_keeps_the_critical_part() {
    let parts = example_parts();
    for budget in 1..=80 {
        let fitted = fit(&parts, Some(budget));
        assert!(fitted.text.contains("task CS-1"), "budget {budget}: {}", fitted.text);
    }
}
