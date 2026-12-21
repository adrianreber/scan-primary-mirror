table! {
    directory (id) {
        id -> Integer,
        name -> Text,
        files -> Nullable<Binary>,
        readable -> Nullable<Bool>,
        ctime -> Nullable<BigInt>,
    }
}

table! {
    category (id) {
        id -> Integer,
        name -> Text,
        topdir_id -> Integer,
        product_id -> Nullable<Integer>,
    }
}

table! {
    category_directory (category_id, directory_id) {
        category_id -> Integer,
        directory_id -> Integer,
        ctime -> BigInt,
    }
}

table! {
    arch (id) {
        id -> Integer,
        name -> Text,
    }
}

table! {
    version (id) {
        id -> Integer,
        name -> Nullable<Text>,
        product_id -> Nullable<Integer>,
        is_test -> Bool,
        sortorder -> Integer,
        display -> Bool,
        ordered_mirrorlist -> Bool,
    }
}

table! {
    repository (id) {
        id -> Integer,
        name -> Text,
        prefix -> Nullable<Text>,
        category_id -> Nullable<Integer>,
        version_id -> Nullable<Integer>,
        arch_id -> Nullable<Integer>,
        directory_id -> Nullable<Integer>,
        disabled -> Bool,
    }
}

table! {
    file_detail (id) {
        id -> Integer,
        directory_id -> Integer,
        filename -> Text,
        timestamp -> Nullable<BigInt>,
        size -> Nullable<BigInt>,
        sha1 -> Nullable<Text>,
        md5 -> Nullable<Text>,
        sha256 -> Nullable<Text>,
        sha512 -> Nullable<Text>,
    }
}

table! {
    host_category_dir (id) {
        id -> Integer,
        directory_id -> Integer,
    }
}

table! {
    directory_alias (id) {
        id -> Integer,
        name -> Text,
        directory_id -> Integer,
    }
}

joinable!(category -> directory (topdir_id));

allow_tables_to_appear_in_same_query!(category, directory);
allow_tables_to_appear_in_same_query!(category_directory, directory);
allow_tables_to_appear_in_same_query!(category_directory, directory_alias);
