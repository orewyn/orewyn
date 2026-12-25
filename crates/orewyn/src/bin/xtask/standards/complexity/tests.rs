use super::*;

fn score(body: &str) -> usize {
    let found = scores(&format!("fn f() {{ {body} }}")).unwrap();
    found.iter().find(|f| f.name == "f").unwrap().score
}

#[test]
fn a_branch_costs_more_the_deeper_it_is() {
    assert_eq!(score("a(); b()?;"), 0);
    assert_eq!(score("if a { b() }"), 1);
    assert_eq!(score("for x in y { if a { b() } }"), 3);
    assert_eq!(score("for x in y { while z { if a { b() } } }"), 6);
    assert_eq!(score("v.iter().map(|x| if a { b } else { c });"), 3);
}

#[test]
fn a_chain_and_a_flat_match_stay_cheap() {
    assert_eq!(score("if a { b() } else if c { d() } else { e() }"), 3);
    assert_eq!(
        score("match a { 1 => b(), 2 => c(), 3 => d(), _ => e() }"),
        1
    );
    assert_eq!(score("let Some(x) = y else { return };"), 0);
}

#[test]
fn a_run_of_one_operator_costs_one() {
    assert_eq!(score("a && b && c"), 1);
    assert_eq!(score("a && b || c && d"), 3);
    assert_eq!(score("a + b * c"), 0);
}

#[test]
fn a_labelled_jump_costs_one() {
    assert_eq!(score("'a: loop { break 'a; }"), 2);
    assert_eq!(score("loop { break; }"), 1);
}

#[test]
fn an_inner_function_counts_for_itself() {
    assert_eq!(score("fn g() { if a { b() } } g()"), 0);
    assert_eq!(scores("fn f() { fn g() { if a {} } }").unwrap().len(), 2);
}

/// The problems of a function with `branches` branches below `mark`.
fn problems(mark: &str, branches: usize) -> Vec<String> {
    let source = Source {
        path: "a.rs".to_owned(),
        text: format!("{mark}\nfn f() {{ {} }}", "if a { b() }\n".repeat(branches)),
    };
    let mut problems = Vec::new();
    check(&[source], &mut problems).unwrap();
    problems
}

#[test]
fn a_function_above_the_limit_is_a_problem() {
    assert!(problems("", MAX_SCORE).is_empty());
    let found = problems("", MAX_SCORE + 1);
    assert_eq!(found.len(), 1);
    assert!(found[0].starts_with("a.rs:2: `f` has a complexity of 21"));
}

#[test]
fn a_mark_gives_a_reason_and_only_shrinks() {
    assert!(problems("// complexity: 24, copies Java", 24).is_empty());
    for (mark, branches) in [
        ("// complexity: 24, copies Java", 25),
        ("// complexity: 24, copies Java", 23),
        ("// complexity: 24, copies Java", 3),
        ("// complexity: 24", 24),
    ] {
        assert_eq!(problems(mark, branches).len(), 1, "{mark} on {branches}");
    }
}
