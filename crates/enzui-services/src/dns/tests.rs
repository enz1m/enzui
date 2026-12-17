use super::*;

#[test]
fn an_invalid_name_is_refused_before_anything_is_sent() {
    for name in ["", "a..b", "white space.com", &"x".repeat(64)] {
        assert_eq!(
            build_query(1, name, TYPE_MX),
            Err(DnsError::InvalidName),
            "{name:?}"
        );
    }
}
