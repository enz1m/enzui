use super::*;

const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<DbusBackend>();
};

// Use a nonexistent private bus address so the fixture cannot contact the ambient portal.
