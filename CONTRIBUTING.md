# Contributing

1. Open an issue before large changes, or anything affecting the protocol or security.
2. Branch from `main` with a short descriptive name, such as `feature/pairing-session` or `fix/scroll-direction`.
3. Keep each pull request to one feature or fix, and name the SRS requirement IDs it addresses.
4. Add tests and update the documentation in the same change.
5. Run the checks in the [development guide](docs/setup/development.md). CI must pass.

Write commit subjects in the imperative, for example "Add pairing token expiry". Explain in the pull request why any
new dependency is needed, and commit its lockfile. Never commit secrets or signing keys.

A feature is done when it meets SRS section 15.3, not when the demo works.
