# Security Policy

## Supported Versions

Only the latest release receives security patches.

| Version | Supported |
| ------- | --------- |
| 0.4.x   | Yes       |
| < 0.4   | No        |

## Reporting a Vulnerability

If you discover a security vulnerability in InkBear, do not open a public issue.

Report vulnerabilities privately via [GitHub Security Advisories](https://github.com/Aureustaur/InkBear/security/advisories/new).

### Scope

InkBear is the desktop shell; the document engine, file parsers, and writers live in ImageBear's
`editor-core` crate, so reports that depend on parsing or writing pixels, PSD/RPSD packages, or
embedded profiles belong to the [ImageBear repository](https://github.com/Aureustaur/ImageBear/security/advisories/new).
InkBear-specific surfaces are:

- **Canvas texture upload**: tile rectangle arithmetic, buffer indexing, and partial texture
  updates when opening documents of unusual dimensions.
- **Path handling**: file dialogs, save-as extension handling, and overwriting an existing file.
- **Update verification**: SHA-256 digest verification and binary replacement in the opt-in updater.
- **Resource growth**: very large canvases, extreme zoom levels, and repeated undo/redo.

### Triage Expectations

- Submissions will be acknowledged and triaged as quickly as possible.
- Verified fixes will be published with a release tag and a security advisory before details are made public.
- Please include the affected version, platform, a minimal reproducer, and any relevant crash output or file sample.
