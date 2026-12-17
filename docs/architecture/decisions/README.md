# Architecture decision records

Short records of significant decisions: context, decision, consequences. File names are
`NNNN-kebab-title.md`; numbers are never reused. Use [`template.md`](template.md) for new ones.

**Status values**
- **Accepted**: in effect and approved (merged).
- **Proposed**: implemented or suggested, awaiting maintainer approval. Reviewers either
  accept it or replace it with a superseding ADR.
- **Superseded by NNNN** / **Deprecated**: kept for history.

Records marked *recorded retroactively* describe decisions made during the v0.1.0
implementation and Phase 2, which were merged (PR #2 and later commits). They were written down
in Phase 3 using only the reasoning already documented at the time (SPEC.md, ARCHITECTURE.md,
BUILD.md, IMPLEMENTATION_STATUS.md). The Phase 3 records were reviewed by the maintainer
(decision D14): 0003 and 0008 are Accepted. The Phase 4 records 0010 and 0011 were reviewed
against the implementation and accepted (decision D17, 2026-12-02).

| ADR | Title | Status |
|---|---|---|
| [0001](0001-cargo-workspace-organization.md) | Cargo workspace organization | Accepted |
| [0002](0002-shared-core-engine.md) | One shared core engine for GUI and CLI | Accepted |
| [0003](0003-clean-architecture-layers.md) | Clean Architecture layers inside `jsonfmt-core` | Accepted |
| [0004](0004-conversion-architecture.md) | Conversion architecture: pure emitters behind ports | Accepted (refined in Phase 3) |
| [0005](0005-error-handling.md) | One domain error type with stable categories | Accepted |
| [0006](0006-json-value-model.md) | JSON value model and data-preservation policy | Accepted |
| [0007](0007-cli-gui-separation.md) | Separate CLI and GUI binaries; GUI effects as data | Accepted |
| [0008](0008-test-organization-and-enforcement.md) | Test organization and architecture enforcement | Accepted |
| [0009](0009-dependency-management.md) | Dependency management and supply chain | Accepted |
| [0010](0010-gui-presentation-error-type.md) | Dedicated GUI error type for worker failures | Accepted |
| [0011](0011-v0-2-0-feature-architecture.md) | Placement and design of the v0.2.0 features | Accepted |
| [0012](0012-update-checking.md) | Update checking: user-initiated check, manual installation | Accepted |
| [0013](0013-release-signing-and-install-scripts.md) | Release signing key and installation scripts | Accepted |
| [0014](0014-tag-triggered-release-with-protected-main-signing.md) | Tag-triggered release builds, signing orchestrated from protected main | Accepted (candidate rule amended by 0019) |
| [0015](0015-syntaxdesk-design-system.md) | SyntaxDesk design system, icons and logo assets | Accepted |
| [0016](0016-syntaxdesk-installed-branding-and-migration.md) | SyntaxDesk preferences, installed branding and the JSON Formatter migration | Accepted |
| [0017](0017-input-formats-and-import.md) | Input formats and the import port | Accepted |
| [0018](0018-document-transformations.md) | Document transformations: repair, patch and redaction | Accepted |
| [0019](0019-optional-release-candidates.md) | Release candidates are optional | Accepted |
