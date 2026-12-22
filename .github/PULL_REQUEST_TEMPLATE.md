## What does this change?

<!-- One or two sentences describing the change. -->

## Checklist

- [ ] I read `CONTRIBUTING.md` and the change is scoped to one topic.
- [ ] `npm run build` passes (TypeScript + Vite).
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml --lib` passes.
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml --test engines -- --test-threads=1` passes.
- [ ] For UI changes: screenshots from the mock preview (`VITE_MOCK=1 npm run dev`) are attached.
- [ ] For installer / release changes: `npm run tauri build` succeeds locally.
- [ ] No tokens, personal paths, or downloaded files are included.
