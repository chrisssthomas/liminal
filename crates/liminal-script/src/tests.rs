use liminal_core::{IntegerParameterPattern, PatternTransformKind, TransformCondition};

use super::*;

#[test]
fn compiles_pipeline_cycle_condition_and_weighted_choice_to_graph_ir() {
    let script = r#"
        # A deterministic, visually editable phrase
        seed |> transpose(semitones=7)
             |> ratchet(count=choose([2, 3], weights=[8, 2], seed=17), gate=700) when cycle % 4 == 3;
    "#;
    let compiled = compile(script, 41).unwrap();
    assert_eq!(compiled.nodes.len(), 2);
    assert_eq!(compiled.nodes[0].id.0, 41);
    assert!(matches!(
        compiled.nodes[0].kind,
        PatternTransformKind::Transpose { semitones: 7 }
    ));
    assert!(matches!(
        compiled.nodes[1].condition,
        TransformCondition::Every {
            period: 4,
            offset: 3
        }
    ));
    assert!(matches!(
        &compiled.nodes[1].parameter,
        Some(IntegerParameterPattern::WeightedChoice {
            values,
            weights,
            seed_offset: 17,
        }) if values == &[2, 3] && weights == &[8, 2]
    ));
}

#[test]
fn named_definitions_expand_purely_with_fresh_sequential_node_ids() {
    let script = r#"
        def lift = transpose(semitones=7) |> fragment(parts=2, index=1);
        seed |> use(name=lift) |> reverse();
    "#;
    let compiled = compile(script, 100).unwrap();
    assert_eq!(compiled.definition_count, 1);
    assert_eq!(compiled.nodes.len(), 3);
    assert_eq!(
        compiled
            .nodes
            .iter()
            .map(|node| node.id.0)
            .collect::<Vec<_>>(),
        vec![100, 101, 102]
    );
}

#[test]
fn comments_newlines_and_seeded_probability_are_supported() {
    let script = "// comment\nseed |> seeded_thin(probability=600, seed=9) when chance(probability=250, seed=4)\n";
    let compiled = compile(script, 1).unwrap();
    assert!(matches!(
        compiled.nodes[0].condition,
        TransformCondition::SeededProbability {
            probability_milli: 250,
            seed_offset: 4,
        }
    ));
}

#[test]
fn compiler_rejects_recursion_unknown_arguments_and_bad_conditions_with_locations() {
    let recursive = "def loop = use(name=loop);\nseed |> use(name=loop);";
    let error = compile(recursive, 1).unwrap_err();
    assert!(error.to_string().contains("recursive definition"));

    let unknown = compile("seed |> transpose(semitones=7, surprise=1)", 1).unwrap_err();
    assert!(unknown.to_string().contains("unknown argument `surprise`"));

    let condition = compile("seed |> reverse() when cycle % 4 == 4", 1).unwrap_err();
    assert_eq!(condition.line, 1);
    assert!(condition.to_string().contains("offset < period"));
}

#[test]
fn compiler_enforces_source_token_list_and_graph_budgets() {
    let source = "x".repeat(crate::lexer::MAX_SOURCE_BYTES + 1);
    assert!(
        compile(&source, 1)
            .unwrap_err()
            .to_string()
            .contains("byte limit")
    );

    let list = (0..=256)
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let source = format!(
        "seed |> transpose(semitones=choose([{list}], weights=[{}], seed=1))",
        (0..=256).map(|_| "1").collect::<Vec<_>>().join(",")
    );
    assert!(
        compile(&source, 1)
            .unwrap_err()
            .to_string()
            .contains("list length")
    );

    let source = std::iter::repeat_n("reverse()", 65)
        .collect::<Vec<_>>()
        .join(" |> ");
    assert!(
        compile(&source, 1)
            .unwrap_err()
            .to_string()
            .contains("64 nodes")
    );
}

#[test]
fn numeric_type_errors_are_compile_time_errors() {
    let error = compile("seed |> ratchet(count=999, gate=700)", 1).unwrap_err();
    assert!(error.to_string().contains("between 1 and 32"));
    let error = compile("seed |> rotate(numerator=1, denominator=0)", 1).unwrap_err();
    assert!(error.to_string().contains("denominator"));
}
