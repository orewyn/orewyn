//! Wrong decision kinds, unsubscribed events, undeclared contracts and
//! hand-made handles do not compile.

#[test]
fn what_the_sdk_forbids_does_not_compile() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/*.rs");
}
