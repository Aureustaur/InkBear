# Security Policy

## Supported Versions

Only the latest release receives security patches.

| Version | Supported |
| ------- | --------- |
| 0.3.x   | Yes       |

## Reporting a Vulnerability

If you discover a security vulnerability in InkBear, do not open a public issue. Report it
privately via GitHub Security Advisories on the InkBear repository.

### Scope

InkBear is the desktop shell; the document engine, file parsers and writers live in ImageBear's
`editor-core` crate, so reports that depend on parsing or writing pixels, PSD/RPSD packages or
embedded profiles belong to the ImageBear repository. InkBear-specific surfaces are:

- **Canvas texture upload**: tile rectangle arithmetic, buffer indexing and partial texture
  updates when opening documents of unusual dimensions.
- **Path handling**: file dialogs, save-as extension handling and overwriting an existing file.
- **Resource growth**: very large canvases, extreme zoom levels and repeated undo/redo.
