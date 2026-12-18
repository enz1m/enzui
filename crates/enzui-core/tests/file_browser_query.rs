//! Regression coverage for cached file-browser queries.

use enzui_core::file_browser::{EntryFilter, FileBrowserModel, FileEntry, SortDirection, SortKey};

fn paths(model: &FileBrowserModel) -> Vec<&str> {
    model
        .visible()
        .into_iter()
        .map(|entry| entry.path.to_str().expect("fixture path"))
        .collect()
}

#[test]
fn repeated_queries_preserve_ties_and_use_current_listing_policy() {
    let entries = vec![
        FileEntry::file("b/Photo 2.jpg", "Photo 2.jpg", 2),
        FileEntry::file("a/Photo 2.jpg", "Photo 2.jpg", 2),
        FileEntry::file("Photo 10.jpg", "Photo 10.jpg", 10),
        FileEntry::file(".Photo hidden.jpg", ".Photo hidden.jpg", 12),
        FileEntry::file("Notes.txt", "Notes.txt", 7),
        FileEntry::directory("Photo Roll", "Photo Roll"),
    ];
    let mut model = FileBrowserModel::new();
    model.set_classified_entries(entries);
    let mut unprimed = model.clone();
    assert_eq!(paths(&model).len(), 5);

    let expected = [
        "Photo Roll",
        "b/Photo 2.jpg",
        "a/Photo 2.jpg",
        "Photo 10.jpg",
    ];
    model.set_query("Phót");
    unprimed.set_query("Phót");
    assert_eq!(paths(&model), expected);
    assert_eq!(paths(&unprimed), expected);

    model.set_query("photo 2");
    assert_eq!(paths(&model), ["b/Photo 2.jpg", "a/Photo 2.jpg"]);
    model.set_query("photo");
    assert_eq!(paths(&model), expected);

    model.set_show_hidden(true);
    assert_eq!(
        paths(&model),
        [
            "Photo Roll",
            ".Photo hidden.jpg",
            "b/Photo 2.jpg",
            "a/Photo 2.jpg",
            "Photo 10.jpg",
        ]
    );
    model.set_query("");
    assert_eq!(paths(&model).len(), 6);
    model.set_query("photo");
    model.set_sort(SortKey::Size, SortDirection::Descending);
    assert_eq!(
        paths(&model),
        [
            "Photo Roll",
            ".Photo hidden.jpg",
            "Photo 10.jpg",
            "b/Photo 2.jpg",
            "a/Photo 2.jpg"
        ]
    );

    model.set_query("");
    assert_eq!(paths(&model).len(), 6);
    model.set_query("photo");
    model.set_filter(EntryFilter::DirectoriesOnly);
    assert_eq!(paths(&model), ["Photo Roll"]);
    model.set_query("");
    assert_eq!(paths(&model), ["Photo Roll"]);
    model.set_query("phót");
    model.set_classified_entries(vec![
        FileEntry::directory("Photo Imports", "Photo Imports"),
        FileEntry::directory("Miscellaneous", "Miscellaneous"),
    ]);
    assert_eq!(paths(&model), ["Photo Imports"]);
}
