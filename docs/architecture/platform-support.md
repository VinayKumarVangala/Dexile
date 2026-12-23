# Platform Support

Nothing here is released yet. "Planned" is intent, not a claim of tested support.

| Platform | Role | Phase | Status |
| --- | --- | --- | --- |
| Windows 10 and 11 | Host | 1 to 6 | Planned |
| Android 8.0 (API 26) and later | Client | 1 to 6 | Planned |
| Modern desktop browsers | Client | 6 | Planned |
| Linux | Host | 7 | Planned; X11 and Wayland need separate work |
| macOS | Host | 7 | Planned; needs Accessibility permission |

## Known restrictions

- **Windows:** input cannot reach elevated apps from a normal host, the sign-in screen, UAC prompts or Ctrl+Alt+Delete.
  Some games ignore synthetic input.
- **Android:** the clipboard can be read only while the app is in the foreground. Recent versions may require
  permission for local-network access; this must be confirmed before choosing `targetSdk`.
- **Browsers:** no local discovery, no certificate pinning and limited clipboard access.
- **Networks:** guest Wi-Fi often blocks devices from reaching each other. Manual address entry does not help there;
  use another network or a hotspot.
