# Working in WITS Tools

## Communication

1. Work with Vince as a technical collaborator. Explain the reasoning in plain language, test assumptions, and point out concrete edge cases.
2. In chat, list open questions and pending progress as numbered items. State the next concrete step.
3. Avoid em dashes, en dashes, and double hyphens as punctuation. Use standard hyphens in compound words, code, and CLI flags.

## Repository conventions

1. Follow [README.md](README.md) for project structure, formatting, and required comments. Start generated source files with a short ownership comment. Explain the purpose of new logical blocks where ordering, state changes, or failure handling matter.
2. Follow [DESIGN.md](DESIGN.md) for interface work. Reuse existing Vue components, installed UI primitives, and semantic tokens. Use `AppScrollArea.vue` for app-owned scroll regions and verify that the wrapper preserves the page layout and scroll behavior.
3. Keep Tauri command handlers thin. Put platform and feature logic in the appropriate Rust module. Keep frontend IPC wrappers typed in `src/api/`.
4. If a `.codegraph/` directory exists at the repository root, use `codegraph_explore` or `codegraph explore` before searching source to locate or understand code. Otherwise, use `rg`.

## Verification

1. Run `bun run build` for frontend changes and `bun test` where relevant.
2. For Rust changes, run `cargo fmt --manifest-path src-tauri/Cargo.toml --check` and the relevant tests with `cargo test --locked --manifest-path src-tauri/Cargo.toml`.
3. Verify UI changes through the affected screen at wide and narrow widths. For native Windows behavior, distinguish browser tests with mocked IPC from tests that exercise the real Windows shell or storage stack.

## Approved Vault and Taskbar Groups work

The [plan brief](https://chatgpt.com/space/page_6386570d9024819180becd5e70ab6dda) and [architecture and release checks](https://chatgpt.com/space/page_cba6601f1630819180a8650679f31ca1) contain the agreed scope and proposed delivery sequence.

1. **Taskbar Groups.** Keep JSON unless evidence shows a storage problem. Use the exact live-window identity for safe restoration and a separate durable rule to reconnect only the intended window. Leave ambiguous matches pending. Restore pauses grouping and preserves assignments across restarts. Resume re-enables grouping, and Forget removes saved assignments. The pause, resume, and forget slice is implemented. Durable matching and real Windows restart verification remain pending.
2. **Vault.** Build a WITS-owned engine using VeraCrypt as an architecture and feature reference. Prove the file-backed Windows mount path in a disposable environment before choosing the storage component. Cut over after portable volumes, read integrity checks, interrupted-write recovery, and guided direct Vault v1 migration pass verification. Keep the original Vault as a fallback and retain the v1 reader and fixtures. Advanced volume and system encryption features follow after cutover.
