#[test]
fn ui() {
    // Snapshots are compiler-version specific. CI sets
    // KAKUZU_SKIP_TRYBUILD=1 on the MSRV job and runs this on stable only.
    if std::env::var_os("KAKUZU_SKIP_TRYBUILD").is_some_and(|v| !v.is_empty()) {
        return;
    }
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/*.rs");
}
