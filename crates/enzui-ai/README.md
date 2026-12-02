# enzui-ai

Client for the enzimOS local AI services (`org.enzimos.AI1`): OCR, text
embeddings, speech synthesis, transcription, translation, object detection,
image labels and background removal. Everything runs on the device.

```rust
let file = std::fs::File::open("scan.png")?;
let page = enzui_ai::ocr(enzui_ai::Image::from_file(&file)?).await?;
```

- `Client::session()` for apps (Flatpak apps need
  `--talk-name=org.enzimos.AI1`), `Client::trusted()` for the Shell,
  Settings and Dictation.
- Every request returns a `Pending` with progress, `result()` and
  `cancel()`. Dropping an unfinished `Pending` cancels it.
- Errors are the typed `Error` enum matching `org.enzimos.AI1.Error.*`.
- `control::Control` is the Settings control interface (services, models,
  runtimes, benchmarks, memory cap, idle unload, grants).

The [API guide](interfaces/API.md) and [D-Bus introspection files](interfaces/)
describe request lifetimes, limits and consent.
