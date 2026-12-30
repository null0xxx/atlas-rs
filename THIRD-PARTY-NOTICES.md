# Third-party notices

Atlas RS as a whole is licensed under [AGPL-3.0-only](LICENSE). The material below came in under other terms, which allow this use on condition that their notice stays with it.

## Atlas v5

Some fixtures, recorded tasks and trial inputs quote functions from [atlas-orchestrator](https://github.com/null0xxx/atlas-orchestrator), and `src/skills/legacy.rs` re-implements its skill selection for comparison. That material is under the MIT License below.

## Matt Pocock's skills

`docs/agents/issue-tracker.md` and `docs/agents/triage-labels.md` are adapted from templates in [mattpocock/skills](https://github.com/mattpocock/skills). They are under the MIT License below.

## MIT License text

```text
MIT License

Copyright (c) 2026 atlas-orchestrator (null0xxx)
Copyright (c) 2026 Matt Pocock

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Rust dependencies

This repository contains no source code of its dependencies. Cargo downloads the versions pinned in `Cargo.lock`. On 2026-12-30 each of the 50 packages there offered a license that can be combined with AGPL-3.0: MIT, Apache-2.0, or the Unlicense, plus Unicode-3.0 for data in `unicode-ident`. `tree-sitter` also bundles ICU headers and parts of a C library, each with its own license file, and `regex-syntax` bundles Unicode data tables under `src/unicode_tables/LICENSE-UNICODE`.

A compiled binary does contain dependency code. Whoever distributes one must include the notices of those packages with it. The published packages `tree-sitter-cpp`, `tree-sitter-java` and `tree-sitter-typescript` contain no license file, so take theirs from their own repositories. `r-efi` carries its notice in `AUTHORS`. Check a new or updated dependency against this section before accepting it.
