# DEXILE

Use an Android phone as a touchpad and keyboard for your computer, share the clipboard on request, and move files both
ways over your local network. No account or cloud service.

> **Status: early development.** There is nothing to install yet. The protocol and security design are in review.
> The earlier Node.js prototype was removed because it was not safe to use; it remains in Git history.

## Planned features

- Touchpad with click, drag and scroll
- Text from the phone's own keyboard, special keys and shortcuts
- Presentation and media controls
- Get PC Clipboard and Send Phone Clipboard, only when you tap them
- File transfer in both directions with progress and cancellation
- Encrypted connections and pairing that you approve

Windows and Android come first, then a browser client, Linux and macOS. DEXILE does not stream the screen, work over
the internet or run remote commands.

## Documentation

- [Requirements](docs/requirements/SRS.md) and [implementation plan](docs/implementation-plan.md)
- [Architecture](docs/architecture/overview.md), [protocol](docs/architecture/protocol.md) and
  [security](docs/architecture/security.md)
- [Platform support](docs/architecture/platform-support.md) and [decisions](docs/decisions/README.md)
- [Development guide](docs/setup/development.md) and [contributing](CONTRIBUTING.md)

## License

[MIT](LICENSE)
