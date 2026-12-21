use crate::*;

#[test]
fn basename_test() {
    let mut path = String::from("onlybase");
    assert_eq!(basename(path), "onlybase");
    path = String::from("parent/base");
    assert_eq!(basename(path), "base");
    path = String::from("/noparent");
    assert_eq!(basename(path), "noparent");
    path = String::from("nobase/");
    assert_eq!(basename(path), "");
}

#[test]
fn ctime_from_rsync_test() {
    assert_eq!(-1, ctime_from_rsync("".to_string(), "".to_string()));
    assert_eq!(
        -1,
        ctime_from_rsync("test1".to_string(), "test2".to_string())
    );
    assert_eq!(
        -1,
        ctime_from_rsync("1234/56/76".to_string(), "12:34:56".to_string())
    );
    assert_eq!(
        -1,
        ctime_from_rsync("2000/00/00".to_string(), "12:34:56".to_string())
    );
    assert_eq!(
        946730096,
        ctime_from_rsync("2000/01/01".to_string(), "12:34:56".to_string())
    );
}

#[test]
fn get_version_from_path_test() {
    assert_eq!("", get_version_from_path(""));
    assert_eq!("", get_version_from_path("/"));
    assert_eq!("77", get_version_from_path("top/77/base"));
    assert_eq!("8.8", get_version_from_path("top/8.8/base"));
    assert_eq!("3", get_version_from_path("top/3/base"));
    assert_eq!(
        "development",
        get_version_from_path("top/development/rawhide/os")
    );
    assert_eq!("", get_version_from_path("top/development/os"));
    assert_eq!("1030", get_version_from_path("top/development/1030/os"));
    assert_eq!(
        "9-stream",
        get_version_from_path("SIGs/9-stream/infra/x86_64/infra-common/")
    );
}

#[test]
fn repo_prefix_test() {
    let mut rms = vec![settings::RepositoryMapping {
        regex: "[(^^^^".to_string(),
        prefix: "some".to_string(),
        version_prefix: None,
    }];
    let mut aliases = vec![settings::RepositoryAlias {
        from: "testing-modular-epel-debug-".to_string(),
        to: "testing-modular-debug-epel".to_string(),
    }];
    assert_eq!(
        "",
        repo_prefix("path".to_string(), "76".to_string(), &rms, &aliases)
    );
    rms = vec![settings::RepositoryMapping {
        regex: "path".to_string(),
        prefix: "some".to_string(),
        version_prefix: None,
    }];
    assert_eq!(
        "some-76",
        repo_prefix("path".to_string(), "76".to_string(), &rms, &aliases)
    );
    assert_eq!(
        "some-source-76",
        repo_prefix(
            "path/SRPMS/debug".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "some-source-76",
        repo_prefix(
            "path/source/repodata".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "some-source-76",
        repo_prefix(
            "path/src/repodata".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "some-debug-76",
        repo_prefix(
            "path/debug/os".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    rms = vec![settings::RepositoryMapping {
        regex: "path".to_string(),
        prefix: "some".to_string(),
        version_prefix: Some("f".to_string()),
    }];
    assert_eq!(
        "some-f76",
        repo_prefix("path".to_string(), "76".to_string(), &rms, &aliases,)
    );
    rms = vec![
        settings::RepositoryMapping {
            regex: "^path/fedora/updates/[\\.\\d]+/.*".to_string(),
            prefix: "fedora-updates-released".to_string(),
            version_prefix: None,
        },
        settings::RepositoryMapping {
            regex: "^path/fedora/updates/testing/[\\.\\d]+/.*".to_string(),
            prefix: "fedora-updates-testing".to_string(),
            version_prefix: None,
        },
        settings::RepositoryMapping {
            regex:
                "^SIGs/\\d+(?:-stream)?/(?P<signame>\\S+?)/(?P<arch>\\S+?)/(?P<sigrepo>\\S+?)/.*"
                    .to_string(),
            prefix: "centos-${signame}-sig-${sigrepo}".to_string(),
            version_prefix: None,
        },
    ];
    assert_eq!(
        "centos-infra-sig-infra-common-9-stream",
        repo_prefix(
            "SIGs/9-stream/infra/x86_64/infra-common/repodata".to_string(),
            "9-stream".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "centos-infra-sig-infra-common-debug-9-stream",
        repo_prefix(
            "SIGs/9-stream/infra/x86_64/infra-common/debug/repodata".to_string(),
            "9-stream".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "centos-infra-sig-infra-common-source-9-stream",
        repo_prefix(
            "SIGs/9-stream/infra/source/infra-common/Packages".to_string(),
            "9-stream".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "",
        repo_prefix(
            "path/debug/os".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "",
        repo_prefix(
            "path/fedora/updates".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "fedora-updates-released-76",
        repo_prefix(
            "path/fedora/updates/76/".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    assert_eq!(
        "fedora-updates-testing-debug-76",
        repo_prefix(
            "path/fedora/updates/testing/76/debug".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
    aliases = vec![settings::RepositoryAlias {
        from: "fedora-updates-testing-debug-".to_string(),
        to: "debug-testing-updates-fedora".to_string(),
    }];
    assert_eq!(
        "debug-testing-updates-fedora76",
        repo_prefix(
            "path/fedora/updates/testing/76/debug".to_string(),
            "76".to_string(),
            &rms,
            &aliases,
        )
    );
}

#[test]
fn check_for_repo_test() {
    let repos = vec![db::models::Repository {
        id: 17,
        name: "repository/name/23".to_string(),
        prefix: Some("repository-name-23".to_string()),
        category_id: Some(6),
        version_id: Some(7),
        arch_id: Some(8),
        directory_id: Some(9),
        disabled: false,
    }];

    assert!(!check_for_repo(&repos, "prefix".to_string(), 4));
    assert!(!check_for_repo(&repos, "prefix".to_string(), 8));
    assert!(check_for_repo(&repos, "repository-name-23".to_string(), 8));
}

fn get_db_connection() -> Result<PgConnection, Box<dyn Error>> {
    let database_url = env::var("TEST_DATABASE_URL")?;

    Ok(PgConnection::establish(&database_url)?)
}

#[test]
fn age_file_details_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    let dirs = vec![
        db::models::Directory {
            id: 7,
            name: "dirname7".to_string(),
            files: Some(Vec::new()),
            readable: Some(true),
            ctime: Some(0),
        },
        db::models::Directory {
            id: 8,
            name: "dirname8".to_string(),
            files: Some(Vec::new()),
            readable: Some(true),
            ctime: Some(0),
        },
        db::models::Directory {
            id: 9,
            name: "dirname9".to_string(),
            files: Some(Vec::new()),
            readable: Some(true),
            ctime: Some(0),
        },
    ];

    assert!(diesel::delete(db::schema::file_detail::dsl::file_detail)
        .execute(&mut c)
        .is_ok());

    let five = chrono::offset::Local::now().timestamp() - (60 * 60 * 24 * 5) + 1000;
    let four = chrono::offset::Local::now().timestamp() - (60 * 60 * 24 * 4) + 1000;
    let three = chrono::offset::Local::now().timestamp() - (60 * 60 * 24 * 3) + 1000;

    let mut ifds: Vec<db::models::InsertFileDetail> = Vec::new();

    let fd_7_5 = db::models::InsertFileDetail {
        directory_id: 7,
        filename: String::from("repomd.xml"),
        timestamp: Some(five),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };
    let fd_7_5_other = db::models::InsertFileDetail {
        directory_id: 7,
        filename: String::from("other_name"),
        timestamp: Some(five),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };
    let fd_8_3 = db::models::InsertFileDetail {
        directory_id: 8,
        filename: String::from("repomd.xml"),
        timestamp: Some(three),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };
    let fd_7_4 = db::models::InsertFileDetail {
        directory_id: 7,
        filename: String::from("repomd.xml"),
        timestamp: Some(four),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };
    let fd_7_3 = db::models::InsertFileDetail {
        directory_id: 7,
        filename: String::from("repomd.xml"),
        timestamp: Some(three),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };
    let fd_10_5 = db::models::InsertFileDetail {
        directory_id: 10,
        filename: String::from("repomd.xml"),
        timestamp: Some(five),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };
    let fd_10_4 = db::models::InsertFileDetail {
        directory_id: 10,
        filename: String::from("repomd.xml"),
        timestamp: Some(four),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };
    let fd_10_3 = db::models::InsertFileDetail {
        directory_id: 10,
        filename: String::from("repomd.xml"),
        timestamp: Some(three),
        size: Some(40),
        sha1: Some(String::from("sha1")),
        md5: Some(String::from("md5")),
        sha256: Some(String::from("sha256")),
        sha512: Some(String::from("sha512")),
    };

    ifds.push(fd_7_5);
    ifds.push(fd_7_5_other);
    ifds.push(fd_8_3);
    ifds.push(fd_7_4);
    ifds.push(fd_7_3);
    ifds.push(fd_10_5);
    ifds.push(fd_10_4);
    ifds.push(fd_10_3);

    if let Err(e) = diesel::insert_into(db::schema::file_detail::dsl::file_detail)
        .values(&ifds)
        .execute(&mut c)
    {
        println!("Database insert failed {}", e);
        panic!();
    }

    let mut fds = db::functions::get_file_details(&mut c);
    let fds_org = db::functions::get_file_details(&mut c);
    if let Err(e) = age_file_details(&mut c, &mut fds, &dirs, 6, 5) {
        println!("Running age_file_details() failed {}", e);
        panic!();
    }
    assert!(fds_org
        .iter()
        .eq(db::functions::get_file_details(&mut c).iter()));

    fds = db::functions::get_file_details(&mut c);
    if let Err(e) = age_file_details(&mut c, &mut fds, &dirs, 4, 3) {
        println!("Running age_file_details() failed {}", e);
        panic!();
    }
    assert_eq!(7, db::functions::get_file_details(&mut c).len());

    fds = db::functions::get_file_details(&mut c);
    if let Err(e) = age_file_details(&mut c, &mut fds, &dirs, 1, 0) {
        println!("Running age_file_details() failed {}", e);
        panic!();
    }
    assert_eq!(6, db::functions::get_file_details(&mut c).len());
}

#[test]
fn sync_category_directories_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(
        diesel::delete(db::schema::category_directory::dsl::category_directory)
            .execute(&mut c)
            .is_ok()
    );
    assert!(diesel::delete(db::schema::file_detail::dsl::file_detail)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::directory::dsl::directory)
        .execute(&mut c)
        .is_ok());

    // this is empty
    let mut dirs = db::functions::get_directories(&mut c, 37);
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();

    let mut cd1 = CategoryDirectory {
        files: Vec::new(),
        ctime: 1000,
        readable: true,
        directory_id: 7,
        ctime_changed: true,
    };

    cds.insert("directory1".to_string(), cd1.clone());

    assert!(
        sync_category_directories(&mut c, "topdir/".to_string(), 37, &mut dirs, &mut cds).is_ok()
    );
    // now it should contain the entry from above
    assert_eq!(dirs.len(), 1);
    assert_eq!(dirs[0].ctime, Some(1000));
    assert_eq!(dirs[0].readable, Some(true));
    assert_eq!(dirs[0].name, "topdir/directory1".to_string());

    dirs = db::functions::get_directories(&mut c, 37);
    // test after reading from database
    assert_eq!(dirs.len(), 1);
    assert_eq!(dirs[0].ctime, Some(1000));
    assert_eq!(dirs[0].readable, Some(true));
    assert_eq!(dirs[0].name, "topdir/directory1".to_string());
    // update entry
    cd1.ctime = 2000;
    cds = HashMap::new();
    cds.insert("directory1".to_string(), cd1);
    assert!(
        sync_category_directories(&mut c, "topdir/".to_string(), 37, &mut dirs, &mut cds).is_ok()
    );
    dirs = db::functions::get_directories(&mut c, 37);
    assert_eq!(dirs.len(), 1);
    // this should have been updated
    assert_eq!(dirs[0].ctime, Some(2000));
    assert_eq!(dirs[0].readable, Some(true));
    assert_eq!(dirs[0].name, "topdir/directory1".to_string());
}

#[test]
fn sync_category_directories_null_columns_test() {
    use db::schema::category_directory::dsl as cd_dsl;
    use db::schema::directory::dsl as d_dsl;

    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(
        diesel::delete(db::schema::category_directory::dsl::category_directory)
            .execute(&mut c)
            .is_ok()
    );
    assert!(diesel::delete(db::schema::file_detail::dsl::file_detail)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::directory::dsl::directory)
        .execute(&mut c)
        .is_ok());

    // MirrorManager2 allows NULL in directory.files, directory.readable
    // and directory.ctime.
    let empty = Some(b"[]".to_vec());
    let rows = [
        ("topdir/null-files", None, Some(true), Some(1000_i64)),
        ("topdir/null-files-new-ctime", None, Some(true), Some(900)),
        ("topdir/null-readable", empty.clone(), None, Some(1000)),
        ("topdir/null-ctime", empty, Some(true), None),
    ];
    for (n, f, r, t) in rows {
        let dir_id: i32 = diesel::insert_into(d_dsl::directory)
            .values((
                d_dsl::name.eq(n),
                d_dsl::files.eq(f),
                d_dsl::readable.eq(r),
                d_dsl::ctime.eq(t),
            ))
            .returning(d_dsl::id)
            .get_result(&mut c)
            .unwrap();
        diesel::insert_into(cd_dsl::category_directory)
            .values((cd_dsl::category_id.eq(37), cd_dsl::directory_id.eq(dir_id)))
            .execute(&mut c)
            .unwrap();
    }

    let mut dirs = db::functions::get_directories(&mut c, 37);
    assert_eq!(dirs.len(), 4);

    let file = File {
        name: "image.iso".to_string(),
        size: 42,
        timestamp: 1000,
    };
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    for k in [
        "null-files",
        "null-files-new-ctime",
        "null-readable",
        "null-ctime",
    ] {
        cds.insert(
            k.to_string(),
            CategoryDirectory {
                files: vec![file.clone()],
                readable: true,
                ctime: 1000,
                directory_id: 0,
                ctime_changed: false,
            },
        );
    }
    let expected_files = short_filelist(&cds["null-files"]).into_bytes();

    assert!(
        sync_category_directories(&mut c, "topdir/".to_string(), 37, &mut dirs, &mut cds).is_ok()
    );

    let dirs: HashMap<String, db::models::Directory> = db::functions::get_directories(&mut c, 37)
        .into_iter()
        .map(|d| (d.name.clone(), d))
        .collect();
    assert_eq!(dirs.len(), 4);
    let expected = Some(expected_files.as_slice());

    // A NULL in directory.files alone causes no update.
    let d = &dirs["topdir/null-files"];
    assert_eq!(d.files, None);
    assert_eq!(d.readable, Some(true));
    assert_eq!(d.ctime, Some(1000));

    let d = &dirs["topdir/null-files-new-ctime"];
    assert_eq!(d.files.as_deref(), expected);
    assert_eq!(d.readable, Some(true));
    assert_eq!(d.ctime, Some(1000));

    let d = &dirs["topdir/null-readable"];
    assert_eq!(d.files.as_deref(), expected);
    assert_eq!(d.readable, Some(true));
    assert_eq!(d.ctime, Some(1000));

    let d = &dirs["topdir/null-ctime"];
    assert_eq!(d.files.as_deref(), expected);
    assert_eq!(d.readable, Some(true));
    assert_eq!(d.ctime, Some(1000));

    // find_repositories() only looks at directories with ctime_changed set.
    assert!(!cds["null-files"].ctime_changed);
    assert!(cds["null-files-new-ctime"].ctime_changed);
    assert!(!cds["null-readable"].ctime_changed);
    assert!(cds["null-ctime"].ctime_changed);
}

#[test]
fn is_excluded_test() {
    assert!(is_excluded("path".to_string(), &["[p]".to_string()]));
    assert!(!is_excluded("path".to_string(), &["[o]".to_string()]));
    assert!(is_excluded(
        "path".to_string(),
        &["[o]".to_string(), "[p]".to_string()]
    ));
    assert!(is_excluded(
        "topdir/.snapshot/directory1".to_string(),
        &[
            "pattern1".to_string(),
            "[p".to_string(),
            ".*\\.snapshot".to_string()
        ]
    ));
}

fn get_insert_versions(
    c: &mut PgConnection,
) -> Result<Vec<db::models::InsertVersion>, diesel::result::Error> {
    use crate::db::schema::version::dsl::*;
    let query = version.select((
        id,
        name.assume_not_null(),
        product_id.assume_not_null(),
        is_test,
        sortorder,
        display,
        ordered_mirrorlist,
    ));
    query.load::<db::models::InsertVersion>(c)
}

#[test]
fn guess_ver_arch_from_path_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());

    let arches = vec![db::models::Arch {
        id: 43,
        name: "unexp".to_string(),
    }];

    let mut versions: Vec<db::models::Version> = Vec::new();
    let mut test_paths: Vec<String> = Vec::new();
    let mut do_not_display_paths: Vec<String> = Vec::new();

    match guess_ver_arch_from_path(
        &mut c,
        "path/with/no/version".to_string(),
        &arches,
        &mut versions,
        87,
        &test_paths,
        &do_not_display_paths,
    ) {
        Ok(_) => panic!(),
        Err(e) => assert_eq!(format!("{}", e), "Not able to figure out architecture"),
    };

    let mut result = match guess_ver_arch_from_path(
        &mut c,
        "path/with/unexp/version".to_string(),
        &arches,
        &mut versions,
        87,
        &test_paths,
        &do_not_display_paths,
    ) {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };

    assert_eq!(-1, result.1);
    assert_eq!(43, result.2);

    result = match guess_ver_arch_from_path(
        &mut c,
        "path/with/unexp/8.88/something".to_string(),
        &arches,
        &mut versions,
        87,
        &test_paths,
        &do_not_display_paths,
    ) {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };

    assert_eq!("8.88", result.0);
    assert_eq!(43, result.2);
    versions = match db::functions::get_versions(&mut c) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };
    assert_eq!(1, versions.len());
    assert_eq!("8.88", versions[0].name);
    assert!(!versions[0].is_test);
    assert_eq!(87, versions[0].product_id);

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
    versions = Vec::new();

    test_paths.push("/with/".to_string());
    result = match guess_ver_arch_from_path(
        &mut c,
        "path/with/unexp/8.88/something".to_string(),
        &arches,
        &mut versions,
        87,
        &test_paths,
        &do_not_display_paths,
    ) {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };

    assert_eq!("8.88", result.0);
    assert_eq!(43, result.2);

    let mut insert_versions = match get_insert_versions(&mut c) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };
    assert_eq!(1, insert_versions.len());
    assert_eq!("8.88", insert_versions[0].name);
    assert!(insert_versions[0].is_test);
    assert!(insert_versions[0].display);
    assert_eq!(87, insert_versions[0].product_id);

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
    versions = Vec::new();
    do_not_display_paths = vec!["_Beta".to_string()];

    test_paths.push("/with/".to_string());
    result = match guess_ver_arch_from_path(
        &mut c,
        "path/with/unexp/8.88_Beta/something".to_string(),
        &arches,
        &mut versions,
        87,
        &test_paths,
        &do_not_display_paths,
    ) {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };

    assert_eq!("8.88_Beta", result.0);
    assert_eq!(43, result.2);

    insert_versions = match get_insert_versions(&mut c) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };
    assert_eq!(1, insert_versions.len());
    assert_eq!("8.88_Beta", insert_versions[0].name);
    assert!(insert_versions[0].is_test);
    assert!(!insert_versions[0].display);
    assert_eq!(87, insert_versions[0].product_id);
}

#[test]
fn guess_ver_arch_from_path_test_with_rawhide() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());

    let arches = vec![db::models::Arch {
        id: 43,
        name: "unexp".to_string(),
    }];

    let mut versions = vec![db::models::Version {
        id: 783,
        name: "development".to_string(),
        product_id: 87,
        is_test: false,
    }];
    let test_paths: Vec<String> = Vec::new();
    let do_not_display_paths: Vec<String> = Vec::new();

    let mut result = match guess_ver_arch_from_path(
        &mut c,
        "path/development/unexp/rawhide/something".to_string(),
        &arches,
        &mut versions,
        87,
        &test_paths,
        &do_not_display_paths,
    ) {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };

    assert_eq!("rawhide".to_string(), result.0);
    assert_eq!(43, result.2);

    result = match guess_ver_arch_from_path(
        &mut c,
        "path/development/93/unexp/something".to_string(),
        &arches,
        &mut versions,
        87,
        &test_paths,
        &do_not_display_paths,
    ) {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };

    assert_eq!("93".to_string(), result.0);
    assert_eq!(43, result.2);

    // clean tables after test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
}

#[test]
fn get_timestamp_test() {
    let mut xml1 = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    xml1.push_str("<repomd>");
    xml1.push_str("<revision>8.3</revision>");
    let mut ts = xml::get_timestamp(xml1.clone());
    assert_eq!(0, ts);

    let mut xml2 = xml1.clone();
    xml2.push_str("<data><timestamp>7</timestamp></data>");
    ts = xml::get_timestamp(xml2.clone());
    assert_eq!(0, ts);

    xml2.push_str("</repomd>");
    ts = xml::get_timestamp(xml2.clone());
    assert_eq!(7, ts);

    xml2 = xml1.clone();
    xml2.push_str("<data><timestamp>r</timestamp></data>");
    xml2.push_str("</repomd>");
    ts = xml::get_timestamp(xml2.clone());
    assert_eq!(-1, ts);

    xml2 = xml1.clone();
    xml2.push_str("<data><timestamp>7.r</timestamp></data>");
    xml2.push_str("</repomd>");
    ts = xml::get_timestamp(xml2.clone());
    assert_eq!(-1, ts);

    xml2 = xml1.clone();
    xml2.push_str("<data><timestamp>7.9</timestamp></data>");
    xml2.push_str("</repomd>");
    ts = xml::get_timestamp(xml2);
    assert_eq!(7, ts);

    xml1.push_str("<data><timestamp>7.9</timestamp></data>");
    xml1.push_str("<data><timestamp>9</timestamp></data>");
    xml1.push_str("<data><timestamp>-1</timestamp></data>");
    xml1.push_str("<data><timestamp>3</timestamp></data>");
    xml1.push_str("</repomd>");
    ts = xml::get_timestamp(xml1);
    assert_eq!(9, ts);
}

#[test]
fn get_details_test() {
    assert!(get_details(&None, "test", "", "repomd.xml", "rsync").is_err());
    println!(
        "{:#?}",
        get_details(
            &Some("http://www.example/".to_string()),
            "test",
            "",
            "repomd.xml",
            "rsync"
        )
    );
    assert!(get_details(
        &Some("http://www.example/".to_string()),
        "test",
        "",
        "repomd.xml",
        "rsync"
    )
    .is_err());

    let mut drs = match get_details(
        &Some("http://localhost:17397/".to_string()),
        "test",
        "",
        "repomd.xml",
        "rsync",
    ) {
        Ok(d) => d,
        Err(e) => {
            println!("Error {}", e);
            panic!();
        }
    };
    assert_eq!(drs[0].md5_sum, "c3002eefddc963954306e38632dbeca4");
    assert_eq!(drs[0].sha1_sum, "226c58402e3bc46d4e9f8bde740594430f4eea01");
    assert_eq!(
        drs[0].sha256_sum,
        "fa079bc0df97e4479c950b64e1f34c74a9da393f80eba7218c56edf8931907ce"
    );
    assert_eq!(drs[0].sha512_sum, "bccb1871d3b5670fdc6967155bced4d4f9978f4428c19407733bfabbf7aecb6c9de566629fed5e0d41c3ab93c96562dfc49e5ebb6a8f8dffcbbc411b5d1d9d52");
    assert_eq!(drs[0].length, 93);
    assert_eq!(drs[0].timestamp, 7);
    assert_eq!(drs[0].target, "repomd.xml");

    // Same test using 'directory' backend
    drs = match get_details(&Some("".to_string()), "test", "", "repomd.xml", "directory") {
        Ok(d) => d,
        Err(e) => {
            println!("Error {}", e);
            panic!();
        }
    };
    assert_eq!(drs[0].md5_sum, "c3002eefddc963954306e38632dbeca4");
    assert_eq!(drs[0].sha1_sum, "226c58402e3bc46d4e9f8bde740594430f4eea01");
    assert_eq!(
        drs[0].sha256_sum,
        "fa079bc0df97e4479c950b64e1f34c74a9da393f80eba7218c56edf8931907ce"
    );
    assert_eq!(drs[0].sha512_sum, "bccb1871d3b5670fdc6967155bced4d4f9978f4428c19407733bfabbf7aecb6c9de566629fed5e0d41c3ab93c96562dfc49e5ebb6a8f8dffcbbc411b5d1d9d52");
    assert_eq!(drs[0].length, 93);
    assert_eq!(drs[0].timestamp, 7);
    assert_eq!(drs[0].target, "repomd.xml");
}

#[test]
fn get_details_without_timestamp_test() {
    let tmp = std::env::temp_dir().join(format!("spm-no-timestamp-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let base = Some(format!("{}/", tmp.display()));

    for (name, content) in [
        (
            "error-page",
            "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01//EN\">\n<html><head>\n<title>404 Not Found</title>\n</head><body>\n<h1>Not Found</h1>\n<hr>\n</body></html>\n",
        ),
        ("empty", ""),
        ("no-data", "<repomd><revision>8.3</revision></repomd>"),
        (
            "bad-timestamp",
            "<repomd><data><timestamp>r</timestamp></data></repomd>",
        ),
        (
            "zero-timestamp",
            "<repomd><data><timestamp>0</timestamp></data></repomd>",
        ),
    ] {
        let dir = tmp.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("repomd.xml"), content).unwrap();

        assert!(
            get_details(&base, name, "", "repomd.xml", "directory").is_err(),
            "{} was accepted",
            name
        );

        let mut ifds: Vec<db::models::InsertFileDetail> = Vec::new();
        assert!(fill_ifds(&mut FillIfds {
            ifds: &mut ifds,
            target: "repomd.xml",
            backend: "directory",
            checksum_base: &base,
            topdir: name,
            dir: "",
            d_id: 65,
            fds: &[],
            files: &None,
        })
        .is_ok());
        assert_eq!(ifds.len(), 0, "{} created a file detail", name);
    }

    std::fs::remove_dir_all(&tmp).unwrap();
}

#[test]
fn fill_ifds_test() {
    let mut ifds: Vec<db::models::InsertFileDetail> = Vec::new();
    let mut fds: Vec<db::models::FileDetail> = Vec::new();

    if fill_ifds(&mut FillIfds {
        ifds: &mut ifds,
        target: "repomd.xml",
        backend: "never-supported",
        checksum_base: &Some("http://localhost:17397/".to_string()),
        topdir: "test",
        dir: "",
        d_id: 65,
        fds: &fds,
        files: &None,
    })
    .is_ok()
    {
        panic!();
    }
    if fill_ifds(&mut FillIfds {
        ifds: &mut ifds,
        target: "repomd.xml",
        backend: "rsync",
        checksum_base: &Some("http://localhost:17397/".to_string()),
        topdir: "test",
        dir: "",
        d_id: 65,
        fds: &fds,
        files: &None,
    })
    .is_err()
    {
        panic!();
    }

    assert_eq!(ifds.len(), 1);
    assert_eq!(ifds[0].directory_id, 65);
    assert_eq!(ifds[0].filename, "repomd.xml".to_string());
    assert_eq!(ifds[0].timestamp, Some(7));
    assert_eq!(ifds[0].size, Some(93));
    assert_eq!(
        ifds[0].sha1,
        Some("226c58402e3bc46d4e9f8bde740594430f4eea01".to_string())
    );
    assert_eq!(
        ifds[0].md5,
        Some("c3002eefddc963954306e38632dbeca4".to_string())
    );
    assert_eq!(
        ifds[0].sha256,
        Some("fa079bc0df97e4479c950b64e1f34c74a9da393f80eba7218c56edf8931907ce".to_string())
    );
    assert_eq!(ifds[0].sha512, Some("bccb1871d3b5670fdc6967155bced4d4f9978f4428c19407733bfabbf7aecb6c9de566629fed5e0d41c3ab93c96562dfc49e5ebb6a8f8dffcbbc411b5d1d9d52".to_string()));

    ifds = Vec::new();
    fds = vec![ db::models::FileDetail {
        id: 39,
        directory_id: 65,
        filename: "repomd.xml".to_string(),
        timestamp: Some(7),
        size: Some(93),
        sha1: Some("226c58402e3bc46d4e9f8bde740594430f4eea01".to_string()),
        md5: Some("c3002eefddc963954306e38632dbeca4".to_string()),
        sha256: Some("fa079bc0df97e4479c950b64e1f34c74a9da393f80eba7218c56edf8931907ce".to_string()),
        sha512: Some("bccb1871d3b5670fdc6967155bced4d4f9978f4428c19407733bfabbf7aecb6c9de566629fed5e0d41c3ab93c96562dfc49e5ebb6a8f8dffcbbc411b5d1d9d52".to_string()),
    } ];
    if fill_ifds(&mut FillIfds {
        ifds: &mut ifds,
        target: "repomd.xml",
        backend: "rsync",
        checksum_base: &Some("http://localhost:17397/".to_string()),
        topdir: "test",
        dir: "",
        d_id: 65,
        fds: &fds,
        files: &None,
    })
    .is_err()
    {
        panic!();
    }

    assert_eq!(ifds.len(), 0);

    fds[0].timestamp = Some(6);
    if fill_ifds(&mut FillIfds {
        ifds: &mut ifds,
        target: "repomd.xml",
        backend: "rsync",
        checksum_base: &Some("http://localhost:17397/".to_string()),
        topdir: "test",
        dir: "",
        d_id: 65,
        fds: &fds,
        files: &None,
    })
    .is_err()
    {
        panic!();
    }

    assert_eq!(ifds.len(), 1);
}

#[test]
fn scan_with_rsync_test() {
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();

    if scan_with_rsync(&mut cds, &[], "topdir/", &[], &[], "/this/should/not/exist").is_err() {
        panic!();
    }
    assert_eq!(cds.len(), 0);
    if scan_with_rsync(&mut cds, &[], "topdir/", &[], &[], "test").is_err() {
        panic!();
    }
    assert_eq!(cds.len(), 1);

    let mut repomd_found = false;

    for f in cds["test"].files.clone() {
        if f.name == "repomd.xml" && f.size == 93 {
            repomd_found = true;
        }
    }

    assert!(repomd_found);

    if scan_with_rsync(&mut cds, &[], "", &[], &[], "test").is_err() {
        panic!();
    }
    assert_eq!(cds.len(), 1);

    repomd_found = false;

    for f in cds["test"].files.clone() {
        if f.name == "repomd.xml" && f.size == 93 {
            repomd_found = true;
        }
    }

    assert!(repomd_found);
}

#[test]
fn scan_local_directory_test() {
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();

    if scan_local_directory(
        &mut cds,
        &[],
        "topdir/",
        "/this/should/not/exist",
        false,
        "Test Category",
    )
    .is_err()
    {
        panic!();
    }
    assert_eq!(cds.len(), 0);
    if scan_local_directory(&mut cds, &[], "es", "test", false, "Test Category").is_err() {
        panic!();
    }
    println!("{:#?}", cds);
    assert_eq!(cds.len(), 1);

    let mut repomd_found = false;

    for f in cds["t"].files.clone() {
        if f.name == "repomd.xml" && f.size == 93 {
            repomd_found = true;
        }
    }

    assert!(repomd_found);

    repomd_found = false;
    cds = HashMap::new();
    let mut sql_found = false;
    let content = format!(
        "some random line\n{}\t{}\t{}\t{}\n{}\t{}\t{}\t{}\n",
        "1621350993",
        "f",
        "3330",
        "test/database-setup.sql",
        "1621350994",
        "f",
        "3334",
        "test/repomd.xml",
    );
    use std::fs;
    use std::fs::File;
    use std::io::Write;
    let mut f = File::create("test/fullfiletimelist-something").expect("Unable to create file");
    f.write_all(content.as_bytes())
        .expect("Unable to write data");

    if scan_local_directory(&mut cds, &[], "es", "test", false, "Test Category").is_err() {
        panic!();
    }
    for f in cds["test"].files.clone() {
        if f.name == "repomd.xml" && f.size == 3334 && f.timestamp == 1621350994 {
            repomd_found = true;
        }
    }

    for f in cds["test"].files.clone() {
        if f.name == "database-setup.sql" && f.size == 3330 && f.timestamp == 1621350993 {
            sql_found = true;
        }
    }

    assert!(repomd_found);
    assert!(sql_found);

    repomd_found = false;
    cds = HashMap::new();

    if scan_local_directory(&mut cds, &[], "es", "test", true, "Test Category").is_err() {
        panic!();
    }
    assert_eq!(cds.len(), 1);

    for f in cds["t"].files.clone() {
        if f.name == "repomd.xml" && f.size == 93 {
            repomd_found = true;
        }
    }

    if fs::remove_file("test/fullfiletimelist-something").is_err() {
        panic!();
    }

    assert!(repomd_found);
}

#[test]
fn scan_local_directory_fedora_linux_test() {
    use std::fs;
    use std::fs::File;
    use std::io::Write;

    // Create test directory structure for Fedora Linux category
    // Fedora Linux category expects fullfiletimelist one level up
    if fs::create_dir_all("test/fedora-linux/releases").is_err() {
        // Directory might already exist
    }

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();

    // Create fullfiletimelist in parent directory with "linux/" prefixed paths
    let content = format!(
        "{}\t{}\t{}\t{}\n{}\t{}\t{}\t{}\n{}\t{}\t{}\t{}\n",
        "1621350993",
        "drwxr-xr-x",
        "4096",
        "linux/releases",
        "1621350994",
        "drwxr-xr-x",
        "4096",
        "linux/releases/42",
        "1621350995",
        "-rw-r--r--",
        "1234",
        "linux/releases/42/repomd.xml",
    );

    let mut f = File::create("test/fullfiletimelist-fedora").expect("Unable to create file");
    f.write_all(content.as_bytes())
        .expect("Unable to write data");

    // Test with "Fedora Linux" category - should find file in parent dir and strip prefix
    if scan_local_directory(
        &mut cds,
        &[],
        "releases",
        "test/fedora-linux",
        false,
        "Fedora Linux",
    )
    .is_err()
    {
        panic!();
    }

    // Verify the paths had "linux/" prefix stripped
    // The category directories should exist without "linux/" prefix
    let mut releases_dir_found = false;
    let mut releases_42_dir_found = false;
    let mut repomd_found = false;

    // Debug output
    for key in cds.keys() {
        println!("Category directory key: {}", key);
    }

    // Check that directories were created with stripped paths
    if cds.contains_key("releases") {
        releases_dir_found = true;
    }

    if cds.contains_key("releases/42") {
        releases_42_dir_found = true;
    }

    // Check in the specific category directory for the file
    if let Some(cd) = cds.get("releases/42") {
        for f in &cd.files {
            println!(
                "File in releases/42: {} (size: {}, timestamp: {})",
                f.name, f.size, f.timestamp
            );
            if f.name == "repomd.xml" && f.size == 1234 && f.timestamp == 1621350995 {
                repomd_found = true;
            }
        }
    }

    // Clean up
    if fs::remove_file("test/fullfiletimelist-fedora").is_err() {
        panic!();
    }
    if fs::remove_dir_all("test/fedora-linux").is_err() {
        // Ignore errors - directory might not exist
    }

    assert!(
        releases_dir_found,
        "releases directory should be found with prefix stripped"
    );
    assert!(
        releases_42_dir_found,
        "releases/42 directory should be found with prefix stripped"
    );
    assert!(
        repomd_found,
        "repomd.xml should be found with correct size and timestamp"
    );
}

#[test]
fn find_repositories_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    if scan_with_rsync(&mut cds, &[], "", &[], &[], "test").is_err() {
        panic!();
    }
    assert_eq!(cds.len(), 1);
    cds.get_mut("test").unwrap().ctime_changed = true;

    let category = db::functions::Category {
        id: 1,
        name: "Category".to_string(),
        topdir: "".to_string(),
        product_id: Some(5),
    };

    let repositories = vec![db::models::Repository {
        id: 1000,
        name: "RepositoryName".to_string(),
        prefix: Some("Prefix".to_string()),
        category_id: Some(1),
        version_id: Some(1),
        arch_id: Some(1),
        directory_id: Some(1),
        disabled: false,
    }];

    let rms = vec![settings::RepositoryMapping {
        regex: "[(^^^^".to_string(),
        prefix: "some".to_string(),
        version_prefix: None,
    }];

    let mut fds = db::functions::get_file_details(&mut c);
    let aliases = vec![settings::RepositoryAlias {
        from: "testing-modular-epel-debug-".to_string(),
        to: "testing-modular-debug-epel".to_string(),
    }];

    let mut find_parameter = FindRepositories {
        c: &mut c,
        cds: &mut cds,
        checksum_base: Some("http://localhost:17397/".to_string()),
        top: "".to_string(),
        cat: &category,
        repos: &repositories,
        rms: &rms,
        fds: &mut fds,
        skip_paths: &["skip".to_string()],
        test_paths: &["skip-test".to_string()],
        skip_repository_paths: &["skip".to_string()],
        do_not_display_paths: &["skip".to_string()],
        backend: "rsync".to_string(),
        aliases: &aliases,
    };
    if let Err(e) = find_repositories(&mut find_parameter) {
        println!("Creating repositories in database failed {}", e);
        panic!();
    }
    assert_eq!(
        fds.last().unwrap().sha256.as_ref().unwrap(),
        "55bd241dae474d89225650a0dd6446d21cbdccb607062e675543b91e074364a3"
    );
}

#[test]
fn find_repositories_no_prefix_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::repository::dsl::repository)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::arch::dsl::arch)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::insert_into(db::schema::arch::dsl::arch)
        .values(db::schema::arch::dsl::name.eq("x86_64"))
        .execute(&mut c)
        .is_ok());

    // Only the repository mapping for "mapped" matches. The repository
    // below "mapped" shows that find_repositories() reaches the repository
    // creation for these directories.
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    for dir in [
        "mapped/43/x86_64/os",
        "mapped/43/x86_64/os/repodata",
        "unmapped/43/x86_64/os",
        "unmapped/43/x86_64/os/repodata",
    ] {
        cds.insert(
            dir.to_string(),
            CategoryDirectory {
                ctime_changed: true,
                ..Default::default()
            },
        );
    }

    let category = db::functions::Category {
        id: 1,
        name: "Category".to_string(),
        topdir: "pub/test/".to_string(),
        product_id: Some(5),
    };

    let rms = vec![settings::RepositoryMapping {
        regex: "^pub/test/mapped/".to_string(),
        prefix: "mapped".to_string(),
        version_prefix: None,
    }];

    // No repomd.xml exists below this directory. Reading the file fails,
    // and find_repositories() continues without file details.
    let mut fds: Vec<db::models::FileDetail> = Vec::new();
    let mut find_parameter = FindRepositories {
        c: &mut c,
        cds: &mut cds,
        checksum_base: Some("test/no-prefix/".to_string()),
        top: "pub/test/".to_string(),
        cat: &category,
        repos: &[],
        rms: &rms,
        fds: &mut fds,
        skip_paths: &[],
        test_paths: &[],
        skip_repository_paths: &[],
        do_not_display_paths: &[],
        backend: "directory".to_string(),
        aliases: &[],
    };
    if let Err(e) = find_repositories(&mut find_parameter) {
        println!("Creating repositories in database failed {}", e);
        panic!();
    }

    let repos = match db::schema::repository::dsl::repository
        .select((
            db::schema::repository::dsl::name,
            db::schema::repository::dsl::prefix,
        ))
        .load::<(String, Option<String>)>(&mut c)
    {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };
    assert_eq!(
        repos,
        vec![(
            "pub/test/mapped/43/x86_64/os".to_string(),
            Some("mapped-43".to_string())
        )]
    );
}

#[test]
fn find_repositories_existing_name_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::repository::dsl::repository)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::arch::dsl::arch)
        .execute(&mut c)
        .is_ok());
    let arch_id = match diesel::insert_into(db::schema::arch::dsl::arch)
        .values(db::schema::arch::dsl::name.eq("x86_64"))
        .returning(db::schema::arch::dsl::id)
        .get_result::<i32>(&mut c)
    {
        Ok(id) => id,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };

    // The repository for this directory exists with a prefix that the
    // repository mapping below does not produce. The test database has no
    // unique constraint on repository.name, so a second INSERT for the same
    // directory would succeed and show up in the result.
    let name = "pub/test/mapped/43/x86_64/os".to_string();
    let existing = match diesel::insert_into(db::schema::repository::dsl::repository)
        .values((
            db::schema::repository::dsl::name.eq(&name),
            db::schema::repository::dsl::prefix.eq("old-43"),
            db::schema::repository::dsl::arch_id.eq(arch_id),
            db::schema::repository::dsl::disabled.eq(false),
        ))
        .returning(db::schema::repository::dsl::id)
        .get_result::<i32>(&mut c)
    {
        Ok(id) => id,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };
    let repos = vec![db::models::Repository {
        id: existing,
        name: name.clone(),
        prefix: Some("old-43".to_string()),
        category_id: None,
        version_id: None,
        arch_id: Some(arch_id),
        directory_id: None,
        disabled: false,
    }];

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    for dir in ["mapped/43/x86_64/os", "mapped/43/x86_64/os/repodata"] {
        cds.insert(
            dir.to_string(),
            CategoryDirectory {
                ctime_changed: true,
                ..Default::default()
            },
        );
    }

    let category = db::functions::Category {
        id: 1,
        name: "Category".to_string(),
        topdir: "pub/test/".to_string(),
        product_id: Some(5),
    };

    let rms = vec![settings::RepositoryMapping {
        regex: "^pub/test/mapped/".to_string(),
        prefix: "mapped".to_string(),
        version_prefix: None,
    }];

    // No repomd.xml exists below this directory. Reading the file fails,
    // and find_repositories() continues without file details.
    let mut fds: Vec<db::models::FileDetail> = Vec::new();
    let mut find_parameter = FindRepositories {
        c: &mut c,
        cds: &mut cds,
        checksum_base: Some("test/existing-name/".to_string()),
        top: "pub/test/".to_string(),
        cat: &category,
        repos: &repos,
        rms: &rms,
        fds: &mut fds,
        skip_paths: &[],
        test_paths: &[],
        skip_repository_paths: &[],
        do_not_display_paths: &[],
        backend: "directory".to_string(),
        aliases: &[],
    };
    if let Err(e) = find_repositories(&mut find_parameter) {
        println!("Creating repositories in database failed {}", e);
        panic!();
    }

    let result = match db::schema::repository::dsl::repository
        .select((
            db::schema::repository::dsl::name,
            db::schema::repository::dsl::prefix,
        ))
        .load::<(String, Option<String>)>(&mut c)
    {
        Ok(r) => r,
        Err(e) => {
            println!("{}", e);
            panic!();
        }
    };
    assert_eq!(result, vec![(name, Some("old-43".to_string()))]);
}

#[test]
fn scan_local_directory_fedora_linux_edges_test() {
    use std::fs;
    use std::fs::File;
    use std::io::Write;

    // Use a directory of its own. The fullfiletimelist of the "Fedora Linux"
    // category is looked up one level above the category, so two tests
    // sharing a parent directory would race for the same file.
    let _ = fs::create_dir_all("test/fl-edges/linux");

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();

    // These lines have the same shape as the ones in the real
    // fullfiletimelist-fedora, which describes pub/fedora and not
    // pub/fedora/linux. It contains an entry for "linux" itself and
    // entries for the siblings of "linux/".
    let content = concat!(
        "1519244422\td\t4096\tlinux\n",
        "1621350993\td\t4096\tlinux/releases\n",
        "1621350994\td\t4096\tlinux/releases/42\n",
        "1621350995\tf\t1234\tlinux/releases/42/repomd.xml\n",
        "1792528785\tf\t0\tupdate-fullfiletimelist.lock\n",
    );

    let mut f =
        File::create("test/fl-edges/fullfiletimelist-fedora").expect("Unable to create file");
    f.write_all(content.as_bytes())
        .expect("Unable to write data");

    if scan_local_directory(
        &mut cds,
        &[],
        "",
        "test/fl-edges/linux",
        false,
        "Fedora Linux",
    )
    .is_err()
    {
        panic!();
    }

    let _ = fs::remove_dir_all("test/fl-edges");

    // The entry for "linux" is the topdir of the category and not a
    // directory called "linux" below it.
    assert!(
        cds.contains_key(""),
        "the entry for 'linux' should become the topdir, got {:?}",
        cds.keys().collect::<Vec<_>>()
    );
    assert!(
        !cds.contains_key("linux"),
        "there should be no directory called 'linux' below the topdir"
    );
    // The line for "linux" replaces the top directory entry that
    // scan_local_directory() takes from the file system.
    assert_eq!(cds[""].ctime, 1519244422);

    // Everything below "linux/" keeps working.
    assert!(cds.contains_key("releases"));
    assert!(cds.contains_key("releases/42"));
    let repomd = cds["releases/42"]
        .files
        .iter()
        .find(|f| f.name == "repomd.xml")
        .expect("repomd.xml should be in releases/42");
    assert_eq!(repomd.size, 1234);
    assert_eq!(repomd.timestamp, 1621350995);

    // A sibling of "linux/" keeps its name instead of losing its first six
    // characters, and ends up in the topdir of the category.
    assert!(
        cds[""]
            .files
            .iter()
            .any(|f| f.name == "update-fullfiletimelist.lock"),
        "found {:?} in the topdir",
        cds[""].files.iter().map(|f| &f.name).collect::<Vec<_>>()
    );
}

#[test]
fn skip_chars_test() {
    assert_eq!(skip_chars("linux/releases", 6), "releases");
    // Shorter than the prefix: nothing is left, like "linux"[6:] in Python.
    assert_eq!(skip_chars("linux", 6), "");
    assert_eq!(skip_chars("", 6), "");
    // Exactly as long as the prefix.
    assert_eq!(skip_chars("linux/", 6), "");
    // Multi byte characters must not panic.
    assert_eq!(skip_chars("äöüäöü/rest", 6), "/rest");
    assert_eq!(skip_chars("äöü", 6), "");
}

#[test]
fn fedora_linux_path_test() {
    assert_eq!(fedora_linux_path("linux", true), "");
    assert_eq!(fedora_linux_path("linux/releases", true), "releases");
    assert_eq!(
        fedora_linux_path("linux/releases/42/repomd.xml", false),
        "releases/42/repomd.xml"
    );
    // Not below "linux/": the Python implementation takes the name from the
    // unmodified path and records the file in the topdir of the category.
    assert_eq!(
        fedora_linux_path("update-fullfiletimelist.lock", false),
        "update-fullfiletimelist.lock"
    );
}

#[test]
fn scan_local_directory_top_directory_test() {
    use std::fs;
    use std::fs::File;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    let dir = "test/fftl-top";
    let _ = fs::create_dir_all(dir);

    // A fullfiletimelist-* file has no line for the directory it describes.
    let content = concat!(
        "[Files]\n",
        "1621350993\td\t4096\treleases\n",
        "1621350994\tf\t1234\treleases/image.iso\n",
        "1621350995\tf\t4321\tfullfiletimelist-top\n",
    );
    File::create(format!("{}/fullfiletimelist-top", dir))
        .expect("Unable to create file")
        .write_all(content.as_bytes())
        .expect("Unable to write data");

    let scan = |mode: u32| {
        fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
        let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
        if scan_local_directory(&mut cds, &[], "pub/top/", dir, false, "Test Category").is_err() {
            panic!();
        }
        handle_unreadable(&mut cds);
        cds
    };

    let readable = scan(0o755);
    let unreadable = scan(0o750);
    let _ = fs::remove_dir_all(dir);

    assert!(readable[""].readable);
    assert_eq!(readable[""].ctime, 0);
    assert!(readable[""]
        .files
        .iter()
        .any(|f| f.name == "fullfiletimelist-top"));
    assert!(readable["releases"].readable);
    assert_eq!(readable["releases"].ctime, 1621350993);

    assert!(!unreadable[""].readable);
    assert!(!unreadable["releases"].readable);
}

#[test]
fn resolve_symlink_test() {
    assert_eq!(resolve_symlink("10z", "10.3"), Some("10.3".to_string()));
    assert_eq!(resolve_symlink("10z", "./10.3/"), Some("10.3".to_string()));
    assert_eq!(
        resolve_symlink("testing/10z", "10.3"),
        Some("testing/10.3".to_string())
    );
    assert_eq!(
        resolve_symlink("testing/10z", "../10.3/Everything"),
        Some("10.3/Everything".to_string())
    );
    assert_eq!(resolve_symlink("testing/10z", ".."), Some("".to_string()));
    assert_eq!(resolve_symlink("10z", "../10.3"), None);
    assert_eq!(resolve_symlink("testing/10z", "../../10.3"), None);
    assert_eq!(resolve_symlink("10z", "/srv/pub/epel/10.3"), None);
}

#[test]
fn directory_aliases_test() {
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    for (name, id) in [
        ("", 1),
        ("10.3", 2),
        ("10.3/Everything", 3),
        ("testing", 4),
        ("testing/10.3", 5),
    ] {
        cds.insert(
            name.to_string(),
            CategoryDirectory {
                directory_id: id,
                ..Default::default()
            },
        );
    }

    let link = |name: &str, target: &str| Symlink {
        name: name.to_string(),
        target: target.to_string(),
    };

    let symlinks = vec![
        link("10z", "10.3"),
        // points to another symbolic link
        link("10", "10z"),
        link("testing/10z", "10.3"),
        link("testing/stable", "../10.3/Everything"),
        // points to a file or to nothing
        link("latest.rpm", "10.3/Everything/some.rpm"),
        // points outside of the category
        link("outside", "../fedora"),
        link("absolute", "/srv/pub/epel/10.3"),
        // points to a parent directory
        link("10.3/self", "."),
        link("testing/top", ".."),
        // a loop
        link("loop1", "loop2"),
        link("loop2", "loop1"),
        // excluded
        link("excluded", "10.3"),
        // a directory with this name was scanned
        link("testing", "10.3"),
    ];

    let aliases = directory_aliases(
        &symlinks,
        &cds,
        &["^pub/epel/excluded".to_string()],
        "pub/epel/",
    );

    let mut expected: HashMap<String, i32> = HashMap::new();
    expected.insert("pub/epel/10z".to_string(), 2);
    expected.insert("pub/epel/10".to_string(), 2);
    expected.insert("pub/epel/testing/10z".to_string(), 5);
    expected.insert("pub/epel/testing/stable".to_string(), 3);

    assert_eq!(aliases, expected);
}

#[test]
fn scan_local_directory_symlinks_test() {
    use std::fs;
    use std::fs::File;
    use std::io::Write;
    use std::os::unix::fs::symlink;

    let dir = "test/symlinks";
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(format!("{}/10.3/Everything", dir)).unwrap();
    File::create(format!("{}/10.3/Everything/some.rpm", dir)).unwrap();
    symlink("10.3", format!("{}/10z", dir)).unwrap();
    symlink("10.3/Everything/some.rpm", format!("{}/latest.rpm", dir)).unwrap();

    let expected = vec![
        Symlink {
            name: "10z".to_string(),
            target: "10.3".to_string(),
        },
        Symlink {
            name: "latest.rpm".to_string(),
            target: "10.3/Everything/some.rpm".to_string(),
        },
    ];

    // Without a fullfiletimelist-* file the directory is walked.
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    let mut symlinks =
        scan_local_directory(&mut cds, &[], "symlinks/", dir, false, "Test Category").unwrap();
    symlinks.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(symlinks, expected);
    // The symbolic link is not followed.
    assert!(cds.contains_key("10.3/Everything"));
    assert!(!cds.contains_key("10z"));
    assert!(!cds.contains_key("10z/Everything"));

    let content = concat!(
        "[Files]\n",
        "1621350993\td\t4096\t10.3\n",
        "1621350993\td\t4096\t10.3/Everything\n",
        "1621350994\tf\t0\t10.3/Everything/some.rpm\n",
        "1621350995\tl\t4\t10z\n",
        "1621350995\tl\t24\tlatest.rpm\n",
        // This symbolic link does not exist in the file system.
        "1621350995\tl\t4\tgone\n",
    );
    File::create(format!("{}/fullfiletimelist-symlinks", dir))
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    let symlinks =
        scan_local_directory(&mut cds, &[], "symlinks/", dir, false, "Test Category").unwrap();
    let _ = fs::remove_dir_all(dir);
    assert_eq!(symlinks, expected);
    assert!(cds.contains_key("10.3/Everything"));
    assert!(!cds.contains_key("10z"));

    let aliases = directory_aliases(&symlinks, &cds, &[], "symlinks/");
    assert_eq!(aliases.len(), 1);
    assert!(aliases.contains_key("symlinks/10z"));
}

#[test]
fn sync_directory_aliases_test() {
    use db::schema::directory_alias::dsl;

    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(
        diesel::delete(db::schema::category_directory::dsl::category_directory)
            .execute(&mut c)
            .is_ok()
    );
    assert!(diesel::delete(db::schema::directory::dsl::directory)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(dsl::directory_alias).execute(&mut c).is_ok());

    let mut dirs = db::functions::get_directories(&mut c, 37);
    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    cds.insert("10.3".to_string(), CategoryDirectory::default());
    cds.insert("10.4".to_string(), CategoryDirectory::default());
    assert!(
        sync_category_directories(&mut c, "pub/epel/".to_string(), 37, &mut dirs, &mut cds).is_ok()
    );
    let id_103 = cds["10.3"].directory_id;
    let id_104 = cds["10.4"].directory_id;
    assert_ne!(id_103, id_104);

    let load = |c: &mut PgConnection| {
        let mut aliases: Vec<(String, i32)> = db::functions::get_directory_aliases(c, 37)
            .unwrap()
            .into_iter()
            .map(|a| (a.name, a.directory_id))
            .collect();
        aliases.sort();
        aliases
    };

    let link = |name: &str, target: &str| Symlink {
        name: name.to_string(),
        target: target.to_string(),
    };

    assert!(db::functions::directory_alias_table_exists(&mut c).unwrap());

    let mut symlinks = vec![link("10z", "10.3"), link("10s", "10.4")];
    let aliases = directory_aliases(&symlinks, &cds, &[], "pub/epel/");
    assert!(sync_directory_aliases(&mut c, 37, &aliases).is_ok());
    assert_eq!(
        load(&mut c),
        vec![
            ("pub/epel/10s".to_string(), id_104),
            ("pub/epel/10z".to_string(), id_103)
        ]
    );
    // The aliases belong to category 37 only.
    assert!(db::functions::get_directory_aliases(&mut c, 38)
        .unwrap()
        .is_empty());

    // A second run with the same symbolic links changes nothing.
    let ids_before: Vec<i32> = db::functions::get_directory_aliases(&mut c, 37)
        .unwrap()
        .iter()
        .map(|a| a.id)
        .collect();
    assert!(sync_directory_aliases(&mut c, 37, &aliases).is_ok());
    let ids_after: Vec<i32> = db::functions::get_directory_aliases(&mut c, 37)
        .unwrap()
        .iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(ids_before, ids_after);

    // 10z now points to 10.4 and 10s is gone.
    symlinks = vec![link("10z", "10.4")];
    let aliases = directory_aliases(&symlinks, &cds, &[], "pub/epel/");
    assert!(sync_directory_aliases(&mut c, 37, &aliases).is_ok());
    assert_eq!(load(&mut c), vec![("pub/epel/10z".to_string(), id_104)]);

    // An alias which points to a directory outside of the category is not
    // returned by get_directory_aliases(). Its name is updated in place.
    assert!(
        diesel::sql_query("INSERT INTO directory (name) VALUES ('pub/other')")
            .execute(&mut c)
            .is_ok()
    );
    let id_other = db::schema::directory::dsl::directory
        .select(db::schema::directory::dsl::id)
        .filter(db::schema::directory::dsl::name.eq("pub/other"))
        .get_result::<i32>(&mut c)
        .unwrap();
    assert!(diesel::update(dsl::directory_alias)
        .set(dsl::directory_id.eq(id_other))
        .execute(&mut c)
        .is_ok());
    assert!(load(&mut c).is_empty());
    assert!(sync_directory_aliases(&mut c, 37, &aliases).is_ok());
    assert_eq!(load(&mut c), vec![("pub/epel/10z".to_string(), id_104)]);
    assert_eq!(
        dsl::directory_alias.count().get_result::<i64>(&mut c),
        Ok(1)
    );

    // No symbolic links removes all aliases of the category.
    assert!(sync_directory_aliases(&mut c, 37, &HashMap::new()).is_ok());
    assert!(load(&mut c).is_empty());

    // A database which has not been migrated has no table directory_alias.
    assert!(
        diesel::sql_query("ALTER TABLE directory_alias RENAME TO directory_alias_renamed")
            .execute(&mut c)
            .is_ok()
    );
    let exists = db::functions::directory_alias_table_exists(&mut c);
    assert!(
        diesel::sql_query("ALTER TABLE directory_alias_renamed RENAME TO directory_alias")
            .execute(&mut c)
            .is_ok()
    );
    assert_eq!(exists, Ok(false));
}

#[test]
fn scan_with_rsync_symlinks_test() {
    use std::fs;
    use std::fs::File;
    use std::os::unix::fs::symlink;

    let dir = "test/rsync-symlinks";
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(format!("{}/10.3/Everything", dir)).unwrap();
    fs::create_dir_all(format!("{}/testing/10.3", dir)).unwrap();
    File::create(format!("{}/10.3/Everything/some.rpm", dir)).unwrap();
    symlink("10.3", format!("{}/10z", dir)).unwrap();
    symlink("../10.3/Everything", format!("{}/testing/stable", dir)).unwrap();
    symlink("10.3/Everything/some.rpm", format!("{}/latest.rpm", dir)).unwrap();

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    // The trailing slash makes rsync list paths relative to the directory.
    let result = scan_with_rsync(&mut cds, &[], "pub/epel/", &[], &[], &format!("{}/", dir));
    let _ = fs::remove_dir_all(dir);
    let mut symlinks = result.unwrap();
    symlinks.sort_by(|a, b| a.name.cmp(&b.name));

    let link = |name: &str, target: &str| Symlink {
        name: name.to_string(),
        target: target.to_string(),
    };
    assert_eq!(
        symlinks,
        vec![
            link("10z", "10.3"),
            link("latest.rpm", "10.3/Everything/some.rpm"),
            link("testing/stable", "../10.3/Everything"),
        ]
    );

    // A symbolic link is neither a directory nor a file of its parent.
    assert!(cds.contains_key("10.3/Everything"));
    assert!(!cds.contains_key("10z"));
    assert!(!cds.keys().any(|k| k.contains("->")));
    assert!(!cds.values().any(|cd| cd
        .files
        .iter()
        .any(|f| f.name.contains("10z") || f.name.contains("latest.rpm"))));

    let aliases = directory_aliases(&symlinks, &cds, &[], "pub/epel/");
    assert_eq!(aliases.len(), 2);
    assert!(aliases.contains_key("pub/epel/10z"));
    assert!(aliases.contains_key("pub/epel/testing/stable"));
}

#[test]
fn get_categories_null_product_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    assert!(diesel::sql_query("DELETE FROM category")
        .execute(&mut c)
        .is_ok());
    assert!(
        diesel::delete(db::schema::category_directory::dsl::category_directory)
            .execute(&mut c)
            .is_ok()
    );
    assert!(diesel::delete(db::schema::directory::dsl::directory)
        .execute(&mut c)
        .is_ok());

    assert!(diesel::sql_query(
        "INSERT INTO directory (id, name) VALUES (9001, 'pub/epel'), (9002, 'pub/centos')"
    )
    .execute(&mut c)
    .is_ok());
    assert!(diesel::sql_query(
        "INSERT INTO category (id, name, product_id, topdir_id) VALUES \
         (4, 'Fedora EPEL', 1, 9001), (17, 'CentOS', NULL, 9002)"
    )
    .execute(&mut c)
    .is_ok());

    let mut categories: Vec<(i32, String, String, Option<i32>)> =
        db::functions::get_categories(&mut c)
            .into_iter()
            .map(|c| (c.id, c.name, c.topdir, c.product_id))
            .collect();
    categories.sort();
    assert_eq!(
        categories,
        vec![
            (
                4,
                "Fedora EPEL".to_string(),
                "pub/epel".to_string(),
                Some(1)
            ),
            (17, "CentOS".to_string(), "pub/centos".to_string(), None),
        ]
    );

    assert!(diesel::sql_query("DELETE FROM category")
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::directory::dsl::directory)
        .execute(&mut c)
        .is_ok());
}

#[test]
fn get_versions_null_columns_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::sql_query(
        "INSERT INTO version (name, product_id, is_test, display, ordered_mirrorlist, sortorder) \
         VALUES ('10.3', 1, false, true, true, 0), (NULL, 1, false, true, true, 0), \
         ('10.4', NULL, false, true, true, 0)"
    )
    .execute(&mut c)
    .is_ok());

    let versions = db::functions::get_versions(&mut c).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].name, "10.3");
    assert_eq!(versions[0].product_id, 1);

    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
}

#[test]
fn find_repositories_no_product_test() {
    let mut c = match get_db_connection() {
        Ok(c) => c,
        Err(e) => {
            println!("Database connection failed {}", e);
            panic!();
        }
    };

    // clean tables for test
    assert!(diesel::delete(db::schema::version::dsl::version)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::repository::dsl::repository)
        .execute(&mut c)
        .is_ok());
    assert!(diesel::delete(db::schema::arch::dsl::arch)
        .execute(&mut c)
        .is_ok());

    assert!(diesel::insert_into(db::schema::arch::dsl::arch)
        .values(db::schema::arch::dsl::name.eq("x86_64"))
        .execute(&mut c)
        .is_ok());

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();
    for dir in ["mapped/43/x86_64/os", "mapped/43/x86_64/os/repodata"] {
        cds.insert(
            dir.to_string(),
            CategoryDirectory {
                ctime_changed: true,
                ..Default::default()
            },
        );
    }

    // With a product the same directories and the same mapping create the
    // repository "pub/test/mapped/43/x86_64/os" and the version "43". See
    // find_repositories_no_prefix_test().
    let category = db::functions::Category {
        id: 1,
        name: "Category".to_string(),
        topdir: "pub/test/".to_string(),
        product_id: None,
    };

    let rms = vec![settings::RepositoryMapping {
        regex: "^pub/test/mapped/".to_string(),
        prefix: "mapped".to_string(),
        version_prefix: None,
    }];

    let mut fds: Vec<db::models::FileDetail> = Vec::new();
    let mut find_parameter = FindRepositories {
        c: &mut c,
        cds: &mut cds,
        checksum_base: Some("test/no-prefix/".to_string()),
        top: "pub/test/".to_string(),
        cat: &category,
        repos: &[],
        rms: &rms,
        fds: &mut fds,
        skip_paths: &[],
        test_paths: &[],
        skip_repository_paths: &[],
        do_not_display_paths: &[],
        backend: "directory".to_string(),
        aliases: &[],
    };
    if let Err(e) = find_repositories(&mut find_parameter) {
        println!("Creating repositories in database failed {}", e);
        panic!();
    }

    assert_eq!(
        db::schema::repository::dsl::repository
            .count()
            .get_result::<i64>(&mut c),
        Ok(0)
    );
    assert_eq!(
        db::schema::version::dsl::version
            .count()
            .get_result::<i64>(&mut c),
        Ok(0)
    );
}
