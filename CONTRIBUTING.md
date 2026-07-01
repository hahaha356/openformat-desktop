# Contributing

OpenFormat Desktop is designed around small, testable conversion adapters.

## Good First Contributions

- Add a new format route to the capability catalog.
- Improve missing-engine instructions for Windows.
- Add a preset for a common workflow.
- Add tests for extension recognition.
- Improve UI copy in Chinese or English.

## Adapter Rules

- Do not execute arbitrary command strings.
- Use whitelisted binaries and argument arrays.
- Validate input and output paths before running an engine.
- Return structured logs and clear error messages.
- Keep lossy conversion warnings visible.

