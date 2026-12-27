use super::*;

#[test]
fn no_name_carries_the_name_of_the_project() {
    for a in ALL {
        assert!(
            !a.name.starts_with("orewyn."),
            "{}: take a name of the conventions, or one of {OUR_NAMESPACES:?}",
            a.name
        );
    }
}

#[test]
fn names_are_sorted_and_have_the_form_of_the_conventions() {
    assert!(
        ALL.is_sorted_by(|a, b| a.name < b.name),
        "sorted, once each"
    );
    for a in ALL {
        let parts: Vec<&str> = a.name.split('.').collect();
        assert!(parts.len() > 1, "{} has no namespace", a.name);
        for part in parts {
            let lower = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
            assert!(!part.is_empty() && part.chars().all(lower), "{}", a.name);
        }
        assert!(a.about.ends_with('.'), "{} needs a sentence", a.name);
    }
}
