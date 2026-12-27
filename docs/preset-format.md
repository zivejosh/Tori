# The structure format

A structure is a TOML file in `crates/tori-core/presets`. This describes version 1.

```toml
schema_version = 1
id = "school"
name = "School"
description = "Homework by subject."

[[folder]]
name = "Biology"
to = "{documents}/School/Biology"
otherwise = "School/Biology"
when = { name_contains = ["bio", "lab report"] }

[unsorted]
to = "{downloads}/Unsorted"
otherwise = "Unsorted"

[units]
document = "Biology"
```

| Key | Meaning |
| --- | --- |
| `schema_version` | Always first. Tori refuses a version it does not know |
| `id` | Unique, and never changed later: the history refers to it |
| `applies_to` | Places it is meant for, such as `["downloads"]`. Leave out for all |
| `only_kinds` | Kinds of file it looks at. Leave out for all |
| `[[folder]]` | In order: a file goes to the first folder that fits it |
| `[unsorted]` | Where files go that fit nothing |
| `[units]` | Where a folder that is moved whole goes, by the kind of file in it. The folder named may not use tokens |

## Destinations

`to` starts with a place: `{desktop}`, `{downloads}`, `{documents}`, `{pictures}`, `{videos}` or `{music}`. `otherwise` is used when that place is not being tidied or is on another drive; it starts in the folder the file is in.

A folder name may use `{year}`, `{month}` and `{ext}`. The first two need `has_date = true` in `when`.

## Conditions

Every condition given must hold. Within a list, any one entry is enough.

| Key | Example |
| --- | --- |
| `kind` | `["document", "image"]`; also `video`, `audio`, `archive`, `installer`, `code`, `other`, `unknown` |
| `extension` | `["pdf"]` |
| `name_contains` | `["invoice"]`; upper and lower case are the same |
| `came_from` | `["downloads"]` |
| `has_date`, `taken_in` | `true`; `[2025, 2026]` |
| `bigger_than_mb`, `older_than_days` | `100`; `30` |

## Changing the format

Only add. A file someone already has must keep working, so a change that breaks one needs a new version: add its struct in `preset.rs`, a way to turn the previous version into it, and an example in `crates/tori-core/tests/fixtures` that is never edited again.
