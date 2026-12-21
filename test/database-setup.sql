DROP TABLE file_detail;

CREATE TABLE file_detail (
    id serial NOT NULL,
    directory_id integer NOT NULL,
    filename text NOT NULL,
    "timestamp" bigint,
    size bigint,
    sha1 text,
    md5 text,
    sha256 text,
    sha512 text
);

DROP TABLE directory_alias;
DROP TABLE directory;
CREATE TABLE directory (
    id serial PRIMARY KEY,
    name text NOT NULL,
    files bytea,
    readable boolean,
    ctime bigint
);

CREATE TABLE directory_alias (
    id serial PRIMARY KEY,
    name text NOT NULL UNIQUE,
    directory_id integer NOT NULL REFERENCES directory (id) ON DELETE CASCADE
);

DROP TABLE category;
CREATE TABLE category (
    id serial PRIMARY KEY,
    name text NOT NULL UNIQUE,
    product_id integer,
    topdir_id integer
);

DROP TABLE category_directory;
CREATE TABLE category_directory (
    category_id integer NOT NULL,
    directory_id integer NOT NULL,
    ctime bigint
);

DROP TABLE version;
CREATE TABLE version (
    id serial NOT NULL,
    name text,
    product_id integer,
    is_test boolean,
    display boolean,
    display_name text,
    ordered_mirrorlist boolean,
    sortorder integer NOT NULL,
    codename text
);

DROP TABLE arch;
CREATE TABLE arch (
    id serial NOT NULL,
    name text
);

DROP TABLE repository;
CREATE TABLE repository (
    id serial NOT NULL,
    name text NOT NULL,
    prefix text,
    category_id integer,
    version_id integer,
    arch_id integer,
    directory_id integer,
    disabled boolean NOT NULL
);
