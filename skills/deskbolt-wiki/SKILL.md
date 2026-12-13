---
name: deskbolt-wiki
description: Keep all 17 public DeskBolt wiki pages, navigation, release assets and repository metadata accurate when features, controls, defaults, packaging, documentation or releases change.
---

# Maintain the DeskBolt wiki

Use the project root for paths and commands. The default branch owns all managed pages. Direct edits in the published wiki can be replaced at the next sync.

## Update content with the feature

1. Confirm labels, behavior, permissions, platform limits and defaults in the implementation. Exercise examples with disposable data. Describe shipped behavior separately from changes awaiting release.
2. Update the affected instructions in `docs/wiki/` in the same change as the feature. Include the entry point, steps, expected result and recovery guidance where relevant. Update `README.md` under Core Capabilities or Quick Start when the overview or setup changes.
3. Check the topic paths in `scripts/render_wiki.py` when adding, moving or renaming source files. Every topic automatically tracks its own guide. The newest relevant commits supply change links. They cannot supply accuracy-checked instructions for a new control.
4. Keep the 14 guide templates, the three generated pages (Home, Setup and Controls, Release History) and both navigation files in sync. Include every public page in `_Sidebar.md`. Preserve unrelated wiki files. For an intentional inventory change, update the mapping, tests, sidebar and this count together.
5. Use `{{repo}}` for the repository URL and `{{tag}}` for the latest published release. Use the existing asset fields in Installation and Updates and Android Guide. Never reuse historical file hashes or signing identities as current ones. Check the release without an APK as well as one with a signed APK.

## Validate and publish

- Run `python -B -m unittest discover -s scripts -p test_render_wiki.py`. Test changed examples separately. Preview a real published ancestor with `python -B scripts/render_wiki.py --url https://github.com/jakepanlilio2000/DeskBolt --tag <published-tag> --output target/wiki-preview`. Use the release query in `.github/workflows/wiki.yml` and `--releases <file.jsonl>` instead of `--tag` for asset verification.
- Confirm 17 public pages, two navigation files, complete internal links, current source revision, release links and appropriate pending labels. Validate YAML when editing the workflow. Keep generated output out of the application repository.
- Default-branch pushes, publication changes and successful release runs refresh the wiki. The daily run reconciles missed events. Use the manual DeskBolt Wiki run for an immediate retry. It does not request an application release.
- Check the live workflow and compare the managed files with a fresh render at the same revision. A second sync with identical inputs should create no commit. Avoid force pushes. If repository metadata changes, verify the description and topics separately.
