use super::*;

#[test]
fn the_ownership_verification_rejects_a_foreign_owner() {
    assert!(
        owns_name(Some(":1.7"), Some(":1.7")),
        "positive control: matching unique names must count as owned, or every \
         rejection below is vacuous"
    );

    assert!(
        !owns_name(Some(":1.9"), Some(":1.7")),
        "a name owned by another connection must NOT count as ours"
    );
    assert!(
        !owns_name(None, Some(":1.7")),
        "an unknown owner must fail closed"
    );
    assert!(
        !owns_name(Some(":1.7"), None),
        "having no unique name must fail closed"
    );
    assert!(!owns_name(None, None), "knowing nothing must fail closed");
}
