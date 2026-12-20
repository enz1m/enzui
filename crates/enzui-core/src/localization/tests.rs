use super::*;

fn localizer(resources: &[(&str, &str)], preferred: &[&str]) -> Localizer {
    let mut builder = CatalogBuilder::new();
    for (locale, source) in resources {
        builder.add_resource(locale, *source).unwrap();
    }
    Localizer::new(
        builder.build(),
        preferred
            .iter()
            .map(|locale| locale.parse().unwrap())
            .collect(),
        Locale::default(),
    )
}

#[test]
fn localization_terms_attributes_and_variables_preserve_bidi_isolation() {
    let localizer = localizer(
        &[(
            "ar",
            "-brand = إنزيو\nwelcome = أهلاً { $name } في { -brand }\n    .title = مرحباً",
        )],
        &["ar"],
    );
    let mut args = Arguments::new();
    args.set("name", "Alice");
    assert_eq!(
        localizer.text_with("welcome", &args),
        "أهلاً \u{2068}Alice\u{2069} في إنزيو"
    );
    assert_eq!(localizer.text("welcome.title"), "مرحباً");
}

#[test]
fn localization_safe_errors_never_disclose_diagnostics() {
    // localization_safe_error_summaries_translate_without_disclosing_diagnostics
    {
        use crate::paged_text::{PagedTextSourceError, PagedTextSourceErrorKind};
        let localizer = localizer(
            &[(
                "fr",
                "enzui-source-permission-denied = Accès refusé\nenzui-persist-failed = Échec de l’enregistrement",
            )],
            &["fr"],
        );
        let source = PagedTextSourceError::new(
            PagedTextSourceErrorKind::Permission,
            "secret/path\nbackend error",
        );
        let persistence = crate::persist::PersistError::new("private errno payload");
        localizer.scope(|| {
            assert_eq!(source.user_summary(), "Accès refusé");
            assert_eq!(persistence.user_summary(), "Échec de l’enregistrement");
        });
        assert_eq!(source.diagnostic(), "secret/path\nbackend error");
        assert_eq!(persistence.diagnostic(), "private errno payload");
    }

    // localization_safe_error_summaries_bound_translated_characters_and_remove_controls
    {
        let resource = format!(
            "enzui-persist-failed = {{ \"\\u000A\\u0009\" }}{}",
            "é".repeat(300)
        );
        let localizer = localizer(&[("fr", &resource)], &["fr"]);
        assert!(
            localizer
                .try_text("enzui-persist-failed", None)
                .unwrap()
                .contains('\n')
        );
        localizer.scope(|| {
            let error = crate::persist::PersistError::new("private backend error");
            assert_eq!(error.user_summary(), "é".repeat(256));
            assert_eq!(error.diagnostic(), "private backend error");
        });
    }
}

#[test]
fn partial_locale_falls_back_to_english_for_missing_keys() {
    let localizer = localizer(
        &[
            (
                "en-US",
                "app-title = Sample App\napp-save = Save\napp-cancel = Cancel\n",
            ),
            ("qaa", "app-save = Saved-QAA\n"),
        ],
        &["qaa"],
    );
    // Present in the partial locale.
    assert_eq!(localizer.text("app-save"), "Saved-QAA");
    // Missing in the partial locale: falls back to en-US app catalog.
    assert_eq!(localizer.text("app-title"), "Sample App");
    assert_eq!(localizer.text("app-cancel"), "Cancel");
    // Missing in both app catalogs: falls back to built-in English framework catalog.
    let resolved = localizer.resolve("enzui-persist-failed", None);
    assert_eq!(resolved.locale.as_deref(), Some("en-US"));
    assert!(!resolved.value.is_empty());
    assert_ne!(resolved.value, "enzui-persist-failed");
}

#[test]
fn malformed_resource_is_rejected_without_breaking_english_fallback() {
    let mut builder = CatalogBuilder::new();
    builder
        .add_resource("en-US", "app-title = Sample App\n")
        .unwrap();
    assert!(builder.add_resource("qaa", "app-title = { }\n").is_err());
    assert!(
        builder
            .add_resource("bad.tag", "app-title = Bad\n")
            .is_err()
    );
    let localizer = Localizer::new(
        builder.build(),
        vec!["qaa".parse().unwrap()],
        Locale::default(),
    );
    assert_eq!(localizer.text("app-title"), "Sample App");
}
