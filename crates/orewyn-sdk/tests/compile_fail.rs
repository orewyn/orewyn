//! Wrong decision kinds, unsubscribed events, undeclared contracts and
//! hand-made handles do not compile.

#[test]
fn what_the_sdk_forbids_does_not_compile() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/*.rs");
    // The hooks exist in the scoped world, and `--all-features` turns that world on, so this
    // part runs only with `cargo test -p orewyn-sdk`.
    if !cfg!(feature = "stateful-world-plugin") {
        t.compile_fail("tests/ui/unscoped/*.rs");
    }
}
