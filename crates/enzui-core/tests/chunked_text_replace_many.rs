//! Bulk edits keep their original-coordinate, snapshot, and refusal contracts.

use enzui_core::chunked_text::{EditError, TextStore};

#[test]
fn mixed_bulk_edits_match_reverse_string_replacements_and_restore_snapshots() {
    for effective in [1_023, 1_024, 1_025] {
        let mut source = String::new();
        let mut edits = Vec::new();
        let untouched = "文".repeat(45);
        for row in 0..effective - 2 {
            let row_start = source.len();
            source.push_str("λ:");
            let start = source.len();
            source.push('é');
            let end = source.len();
            source.push_str(&untouched);
            source.push('\n');

            edits.push((row_start..row_start + "λ".len(), String::from("λ")));
            let (range, inserted) = match row % 4 {
                0 => (start..end, "ø"),
                1 => (start..end, "🙂\n"),
                2 => (start..end, ""),
                _ => (start..start, "e\u{301}"),
            };
            edits.push((range, String::from(inserted)));
        }
        let tail = source.len();
        source.push_str("unchanged tail 🌱\n");
        edits.push((tail..tail, String::from("α")));
        edits.push((tail..tail, String::from("δ")));

        let mut expected = source.clone();
        for (range, inserted) in edits.iter().rev() {
            expected.replace_range(range.clone(), inserted);
        }

        let mut store = TextStore::from_string(source.clone());
        let before = store.snapshot();
        store.replace_many(edits).expect("valid UTF-8 edit batch");
        let after = store.snapshot();
        assert_eq!(after.materialize(), expected, "{effective} effective edits");
        assert_eq!(
            after.character_count(),
            expected.chars().count(),
            "character summary after {effective} effective edits"
        );
        assert_eq!(
            after.line_count(),
            expected.split('\n').count(),
            "line summary after {effective} effective edits"
        );
        assert_eq!(
            before.materialize(),
            source,
            "original snapshot is immutable"
        );
        store.restore(before);
        assert_eq!(store.current().materialize(), source, "restored original");
        store.restore(after);
        assert_eq!(
            store.current().materialize(),
            expected,
            "restored edited snapshot"
        );
    }
}

#[test]
fn late_invalid_ranges_leave_a_large_batch_unapplied() {
    let row = "éλ\n";
    let mut source = row.repeat(1_024);
    let tail = source.len();
    source.push('é');
    let mut store = TextStore::from_string(source.clone());
    let snapshot = store.snapshot();
    let mut edits: Vec<_> = (0..1_024)
        .map(|index| {
            let start = index * row.len();
            (start..start + "é".len(), String::from("x"))
        })
        .collect();

    for (invalid, error) in [
        (tail + 1..tail + 2, EditError::NotCharBoundary),
        (1..2, EditError::OutOfBounds),
    ] {
        edits.push((invalid, String::new()));
        assert_eq!(
            store.replace_many(edits.iter().cloned()),
            Err(error),
            "validate late range using original coordinates"
        );
        let _ = edits.pop();
        assert_eq!(
            store.current().materialize(),
            source,
            "late refusal is atomic"
        );
        assert_eq!(
            snapshot.materialize(),
            source,
            "captured snapshot is unchanged"
        );
    }
}
