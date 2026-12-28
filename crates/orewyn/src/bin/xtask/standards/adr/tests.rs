use super::*;

/// The problems of a branch that adds `new` to a main that has `main`.
fn problems(main: &[&str], new: &[&str]) -> Vec<String> {
    let names = main.iter().chain(new).map(|n| (*n).to_owned()).collect();
    let main = main.iter().map(|n| (*n).to_owned()).collect();
    name_problems(names, Some(&main))
}

#[test]
fn numbered_names_pass() {
    let new = ["ADR-0002-b-0.1.0.md", "ADR-10001-c.md"];
    assert_eq!(problems(&["ADR-0001-a.md"], &new), [""; 0]);
}

#[test]
fn a_taken_number_is_told_the_rule() {
    let found = problems(&["ADR-0002-z.md"], &["ADR-0002-a.md"]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("docs/adr/ADR-0002-a.md"), "{found:?}");
    assert!(found[0].contains("number of the issue"), "{found:?}");
}

#[test]
fn a_badly_named_file_is_a_problem() {
    let new = [
        "notes.md",
        "0001-a.md",
        "i0473-a.md",
        "ADR-12-short.md",
        "ADR-00012-long.md",
        "ADR-0003-Upper.md",
    ];
    assert_eq!(problems(&[], &new).len(), new.len());
}

#[test]
fn only_a_clashing_number_is_renumbered() {
    let set = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
    let main: BTreeSet<String> = set(&["ADR-0001-a.md", "ADR-0001-b.md", "ADR-0002-c.md"]);
    let names: Vec<String> = ["ADR-0001-a.md", "ADR-0003-b.md", "ADR-0004-c.md"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(renames(&main, &names), [("ADR-0001-b.md", "ADR-0003-b.md")]);
    let same = same_but_number(
        "# ADR-0001. B\n",
        "# ADR-0003. B\n",
        "ADR-0001-b.md",
        "ADR-0003-b.md",
    );
    assert!(same);
    let edited = same_but_number(
        "# ADR-0001. B\n",
        "# ADR-0003. Other\n",
        "ADR-0001-b.md",
        "ADR-0003-b.md",
    );
    assert!(!edited);
    let diff = "D\tdocs/adr/ADR-0001-b.md\nA\tdocs/adr/ADR-0003-b.md\n";
    assert!(frozen_problems(diff, &set(&["ADR-0001-b.md"])).is_empty());
}

#[test]
fn a_changed_or_deleted_adr_is_refused() {
    let diff = "M\tdocs/adr/ADR-0001-a.md\nD\tdocs/adr/ADR-0002-b.md\n\
                A\tdocs/adr/ADR-0003-c.md\nM\tdocs/adr/README.md\n";
    let found = frozen_problems(diff, &BTreeSet::new());
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("docs/adr/ADR-0001-a.md"), "{found:?}");
}
