# Triage Labels

The engineering skills use five canonical triage roles. This repo keeps the default strings for those roles.

| Canonical role | Tracker label | Meaning |
| --- | --- | --- |
| `needs-triage` | `needs-triage` | Maintainer needs to evaluate the issue |
| `needs-info` | `needs-info` | Waiting on the reporter for missing information |
| `ready-for-agent` | `ready-for-agent` | Fully specified and ready for an AFK agent |
| `ready-for-human` | `ready-for-human` | Requires human implementation or judgment |
| `wontfix` | `wontfix` | Will not be actioned |

For local markdown issues, record applicable labels in the YAML frontmatter `labels` list and use the current triage state as `status`.
