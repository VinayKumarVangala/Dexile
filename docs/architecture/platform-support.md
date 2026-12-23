# Platform Support

Nothing here is released yet. "Planned" is intent, not a claim of tested support. "In development" means that it can be built and run from source.

| Platform | Role | Phase | Status |
| --- | --- | --- | --- |
| Windows 10 and 11 | Host | 1 to 6 | In development |
| Android 8.0 (API 26) and later | Client | 1 to 6 | In development. Android 8 and 9 cannot connect yet because they lack TLS 1.3 |
| Modern desktop browsers | Client | 6 | Planned |
| Linux | Host | 7 | Planned; X11 and Wayland need separate work |
| macOS | Host | 7 | Planned; needs Accessibility permission |

## Known restrictions

- **Windows:** input cannot reach elevated apps from a normal host, the sign-in screen, UAC prompts or Ctrl+Alt+Delete.
  Some games ignore synthetic input.
- **Android:** the clipboard can be read only while the app is in the foreground. Recent versions may require
  permission for local-network access; the app targets API 36 until this has been tested.
- **Browsers:** no local discovery, no certificate pinning and limited clipboard access.
- **Networks:** guest Wi-Fi often blocks devices from reaching each other. Manual address entry does not help there;
  use another network or a hotspot.
