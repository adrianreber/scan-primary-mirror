scan-primary-mirror
===================

`scan-primary-mirror` is a tool to scan the primary mirror for a
`MirrorManager2 <https://github.com/fedora-infra/mirrormanager2>`_ setup.

This is (another) rewrite of a MirrorManager2 Python tool in Rust just like
the `mirrorlist-server` and the `generate-mirrorlist-cache` tool which can be
found at https://github.com/adrianreber/mirrorlist-server.

`scan-primary-mirror` requires a database set up by MirrorManager2. It will
scan the configured primary mirror to see which files have changed since the
last scan based on the timestamps of the files.

The MirrorManager2 crawler will use the information collected by
`scan-primary-mirror` to decide if a mirror is up to date or not.

In addition to scanning timestamps `scan-primary-mirror` will also detect
*repositories*. A *repository* is a directory with a `repodata` directory.

If a *repository* is found `scan-primary-mirror` will retrieve different
hashsums of the `repomd.xml` file which is then used by the
`mirrorlist-server` to create *metalinks* for YUM/DNF clients.

Symbolic links
--------------

`scan-primary-mirror` does not follow symbolic links. It records each
symbolic link which points to a directory of the same category in the table
``directory_alias``. For ``pub/epel/10z -> 10.3`` the table contains the name
``pub/epel/10z`` and the ID of the directory ``pub/epel/10.3``. An alias is
removed as soon as the symbolic link is gone. A symbolic link which points to
a file, to a parent directory or outside of the category is ignored.

The table has the following layout::

  CREATE TABLE directory_alias (
      id serial PRIMARY KEY,
      name text NOT NULL UNIQUE,
      directory_id integer NOT NULL REFERENCES directory (id) ON DELETE CASCADE
  );

If the table does not exist, `scan-primary-mirror` prints a message and
records no symbolic links.

For a category of type ``rsync`` the targets of the symbolic links are taken
from the rsync listing, which `scan-primary-mirror` requests with ``-l``. For
a category of type ``directory`` the targets are read from the file system,
also if a ``fullfiletimelist-*`` file is used.

Running tests
-------------

Tests are managed using `bats <https://github.com/bats-core/bats-core>`_
and require ``podman`` and ``python3`` to be installed. The test suite starts
a PostgreSQL container, loads the test schema, and launches a local HTTP
server automatically::

  bats tests/test_cargo.bats

The PostgreSQL container publishes port 5432. If another PostgreSQL server
already listens on 5432, set ``DB_PORT`` to another port::

  DB_PORT=15432 bats tests/test_cargo.bats
