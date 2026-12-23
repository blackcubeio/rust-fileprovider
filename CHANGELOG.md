# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

- Filesystem: the trait `Filesystem`, the eighteen operations a filesystem answers, asynchronous (tokio) — existence,
  reading and writing as bytes or as a stream, deleting, directories, move and copy, MIME type, size, date,
  visibility, listing; `FileConfig`, `Visibility`, `ListEntry`, `FileStream`.
- Local disk: `LocalFilesystem`, under a root folder — a file written under an exclusive lock, public `0644` or
  private `0600`, a directory public `0755` or private `0700`, a symbolic link refused by a listing; the MIME type of
  a file told by its content, then by its extension.
- Provider: `FileProvider`, the filesystems under their aliases (`@blfs`, `@bltmp`…), the path of an operation routed
  by its alias, a move or a copy from one filesystem to another through a stream; `FileProviderOptions`,
  `FilesystemConfig`.
- Paths: `normalize_path()`, the path as a filesystem takes it — a traversal out of the root and a control or
  unassigned character are refused.
- Errors: `FileProviderError`, under the names and with the messages of the PHP.
- Tested on a real folder against the Cests of `blackcube/fileprovider` and what its `FlysystemLocal` measured in
  `tests/support`.
