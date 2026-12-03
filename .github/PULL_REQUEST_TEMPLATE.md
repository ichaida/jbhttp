## Summary

<!-- Briefly describe what this PR changes and why. -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] Refactor / cleanup
- [ ] Documentation / packaging

## Verification

- [ ] `cargo check --no-default-features`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test`
- [ ] Desktop checks (`pnpm --dir desktop build` & `cargo test --manifest-path desktop/src-tauri/Cargo.toml`) — if `desktop/` was touched
