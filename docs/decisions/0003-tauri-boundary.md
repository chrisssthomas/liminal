# ADR 0003: Tauri is an adapter, not the application core

Status: accepted.

Tauri 2 and TypeScript provide the initial Windows desktop shell. Domain and
engine crates have no Tauri or webview dependencies. Commands exchange owned,
serializable data. Replacing the shell must not require rewriting sequencing.
