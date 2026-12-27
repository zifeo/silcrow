# Cache

A large tree takes seconds to check, and almost none of it changed since the last run. Parsing a file and reading its declarations, its calls and the shape of each body is most of that time, and every one of those results is a function of the file's text and a few inputs from the rest of the tree. So a run keeps what it derived and a later run reuses it, the way a build tool keeps object files. Reuse may only cost or save time: a reader of `check`, `diff` or a pin cannot tell whether a run reused anything.

**§ <a id="faq86xmas">faq86xmas</a> A run may reuse what an earlier run derived from the same inputs, and it prints exactly what a run that reuses nothing prints.**

- (a) An entry is keyed by everything its result reads: the path and the text of its file, the build of the running binary, and each input from elsewhere in the tree, such as the names a body follows and the hashes they enter by.

- (b) The store lives in the directory git shares across the worktrees of a repository, under `silcrow/cache`, which git never tracks, and outside git a run keeps no store.

- (c) A store that is missing, partial, of another format or unreadable reads as empty: it costs a run time, never a result or an error.

- (d) A write replaces a whole entry at once, so runs at the same time read each entry whole.

- (e) A pin's shape, its span serialised with the names it follows as they enter its hash, is reused while its file and those names read as when a run last derived it, and its digest is computed again each run from that shape and the hashes of the bodies it follows.

- (f) When `SILCROW_CACHE_VERIFY` is set, a run derives again every result it reuses and fails, naming the entry, on any difference. When `SILCROW_CACHE=off` is set, a run neither reads nor writes the store.

- (g) A hint, the files a follow index last reached from the same starting files, is keyed by the build and those files alone, since starting from more files changes no answer, and `SILCROW_CACHE_VERIFY` does not derive it again.

- (h) The store keeps the entries of the running build and of the two other builds a run used last, and drops an entry no run used for seven days once the store holds more than four times the entries the run read, plus 1024.

- (i) A build is a hash fixed when the binary is compiled, of its sources, its lockfile, its compiler, its target and its build settings.

- (j) What a run reads from the history of `HEAD`, the commit that first wrote each draft line and each value `default-branch` took in a block, is reused while `HEAD` names the commit it was read at, and the age of each such commit is read again each run.

- (k) What a search of a committed tree finds is keyed by that tree, and a run searches again only the files that differ from it.

Keying by the build rather than the version keeps a development build from reading what another build of the same version derived. The build is fixed when the binary is compiled rather than read from its bytes, since hashing a debug binary of 71 MB took a second of every run, and the same sources, lockfile, compiler, target and settings build a binary that derives the same results. Git's own index could name a file by its blob without reading it, but only after trusting the timestamps of the worktree, so a run reads every file and keys it by its text. Two other builds cover an upgrade and a second checkout on another version, and an entry is dropped only once it is a week unused and the store far outgrows what a run reads, so a file edited many times cannot grow it without bound while a branch switched back to still finds its entries. The history of a commit never changes, while an age such as `3 weeks ago` moves with the clock, so a run keeps the commit a line was first written in and asks git for its age again.
