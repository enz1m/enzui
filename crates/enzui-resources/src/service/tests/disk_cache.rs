/// A private cache directory per test, so concurrent tests cannot see each
/// other's entries and a previous run cannot pre-warm this one.
struct CacheDir {
    path: PathBuf,
}

impl CacheDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "enzui-svc-cache-{label}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("test cache dir");
        Self { path }
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for CacheDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn cache_config_at(label: &str) -> (CacheDir, HttpCacheConfig) {
    (
        CacheDir::new(label),
        HttpCacheConfig {
            max_bytes: 1 << 20,
            max_entry_bytes: 1 << 19,
        },
    )
}
