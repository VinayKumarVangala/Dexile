# Instructions for Coding Agents

Read `docs/requirements/SRS.md`, `docs/implementation-plan.md`, the documents in `docs/architecture/` and the relevant
schemas before changing anything. SRS section 17 is mandatory.

## Boundaries

- Work in phase order. Do not start a later phase while an earlier exit check is unmet.
- Change the protocol in this order: `protocol.md`, schemas, examples, then code, all in one change.
- OS-specific code belongs in `host/platform/<os>/` only.
- Do not change the architecture, frameworks or decisions in `docs/decisions/` without maintainer approval.

## Never

- Disable TLS or authentication, or accept any certificate, even for development
- Report success for something that did not happen; return a precise error
- Poll the clipboard or log typed text, clipboard content, file names, tokens or keys
- Add remote command execution, telemetry or internet exposure
- Accept a file path from a client
- Commit secrets, signing keys, build output or user files
- Add AI attribution to commits, branch names or pull requests

## Checks

| Area | Command |
| --- | --- |
| Protocol | `npm ci --prefix protocol` then `npm test --prefix protocol` |
| Host, web, Android | See `docs/setup/development.md` |

Add tests for success, failure, malformed input and disconnection. Report what ran, the actual results and what could
not be run. Finish with the completion report in SRS 17.2.
