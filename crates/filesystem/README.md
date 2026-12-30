# rust-common-filesystem

Initial standalone, standard-library-only candidate discovery. It returns
relative UTF-8 paths, never file contents. Linux mount choices come from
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
No persistent index, watchers, ignore-file processing or secret scanning.
