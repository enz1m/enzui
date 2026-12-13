use super::*;

fn id(value: &str) -> NotificationId {
    NotificationId::new(value).unwrap()
}

fn client() -> DesktopNotificationClient<MockNotificationBackend> {
    DesktopNotificationClient::new(
        AppId::new("org.enzui.Test").unwrap(),
        MockNotificationBackend::new(),
    )
}

#[test]
fn invalid_payload_never_reaches_the_backend() {
    let mut client = client();
    let invalid = DesktopNotification::new(id("bad"), "").display_hints([
        NotificationDisplayHint::Transient,
        NotificationDisplayHint::Tray,
    ]);
    assert_eq!(
        client.send(invalid),
        Err(NotificationError::InvalidPayload(
            NotificationValidationError::InvalidTitle
        ))
    );
    assert!(client.backend().submitted().is_empty());

    let conflicting = DesktopNotification::new(id("bad"), "Title").display_hints([
        NotificationDisplayHint::Transient,
        NotificationDisplayHint::Tray,
    ]);
    assert_eq!(
        client.send(conflicting),
        Err(NotificationError::InvalidPayload(
            NotificationValidationError::ConflictingDisplayHints
        ))
    );
    assert!(client.backend().submitted().is_empty());
}
