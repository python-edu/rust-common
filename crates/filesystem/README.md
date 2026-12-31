# rust-common-filesystem

Standalone candidate discovery. Buffered scan returns relative UTF-8 paths;
walk streams native paths. Candidate contents are not read. Linux mount choices come from
/proc/self/mountinfo; on Windows logical drives come from GetLogicalDrives;
macOS volume discovery is provisional. No GUI or search dependency.

Traversal is cancellable, depth-first and bounded: by default 1 million
candidates, 128 MiB of candidate string bytes, 5 million visited entries,
128 directory levels. String-byte limit is not total RSS. Stops at nested
Linux mounts so separate mounted disks can be selected explicitly. Skips
directory symlinks and Windows reparse points, inaccessible entries,
non-UTF-8 candidate names and common credential directories (.ssh, .gnupg,
.password-store). Counts all these omissions and identifies limits.
Hidden files other than explicitly excluded credential stores are included.
No persistent index, watchers or secret scanning.

Optional .gitignore support (filesystem 0.1.2) uses the ignore crate.
The new scan_with_gitignore, scan_project_text_with_gitignore and
walk_with_gitignore entry points take an explicit boolean. Existing entry
points keep the old policy. Rules are compiled once per visited directory,
use closest-file precedence and prune excluded directories, without
overriding mandatory and optional filters. Rule-file I/O/parse errors
are counted in stats; global Git config/index and link rule files are
not read. See the workspace docs/API.md and examples/filesystem-gitignore.toml.
