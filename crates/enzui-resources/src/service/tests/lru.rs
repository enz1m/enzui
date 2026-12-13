/// Decoded assets are 4 bytes each (1x1 RGBA), so this budget holds exactly two.
fn lru_service(cache_bytes: u64) -> ImageService {
    pool(ImageService::new(
        ImmediateTransport {
            calls: Arc::new(AtomicUsize::new(0)),
        },
        ServiceConfig {
            worker_threads: 1,
            decoded_cache_bytes: cache_bytes,
            ..config()
        },
    ))
}

/// Load `url` to completion so it lands in the decoded cache.
fn load(service: &mut ImageService, url: &str, g: Generation) {
    service.request(url, g).expect("valid url");
    let _ = wait_terminal(service, 1);
}
