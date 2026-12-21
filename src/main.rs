// SPDX-License-Identifier: MIT

#![allow(clippy::extra_unused_lifetimes)]

#[macro_use]
extern crate prettytable;
#[macro_use]
extern crate diesel;
#[macro_use]
extern crate derivative;
extern crate config;

#[macro_use]
extern crate serde_derive;

mod db;
mod debug;
mod settings;
mod xml;

use settings::Settings;

use regex::Regex;
use std::collections::HashMap;
use std::env;
use std::error::Error;
use std::path::Path;
use std::process;
use std::process::Command;

use prettytable::format;

use diesel::pg::PgConnection;
use diesel::prelude::*;
use getopts::Options;

use chrono::prelude::*;

use serde::{Deserialize, Serialize};
use std::time::SystemTime;

use walkdir::{DirEntry, WalkDir};

#[derive(Debug)]
struct FileInfo {
    is_directory: bool,
    is_readable: bool,
    size: i64,
    timestamp: i64,
    name: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct File {
    name: String,
    size: i64,
    timestamp: i64,
}

#[derive(Debug, Default, Clone)]
struct CategoryDirectory {
    files: Vec<File>,
    readable: bool,
    ctime: i64,
    directory_id: i32,
    // this is used if entries have been added to the database
    // either because they are new or because they have changed
    ctime_changed: bool,
}

/// A symbolic link found during the scan of a category.
#[derive(Debug, Clone, PartialEq)]
struct Symlink {
    /// Path of the symbolic link relative to the top directory of the category
    name: String,
    /// The unresolved content of the symbolic link
    target: String,
}

struct UpdateDirectory {
    dir: db::models::Directory,
    ctime_changed: bool,
    readable_changed: bool,
    files_changed: bool,
}

/// Ages (cleans up) entries in the `file_detail` table.
///
/// For each file it is possible to have multiple entries in
/// the `file_detail` table. The main use case is to have
/// multiple entries (`<mm0:alternates>`) in the metalink
/// which gives mirrors time to pick up the most recent changes.
///
/// # Arguments
///
/// * `max_stale_days` - The number of days to keep additional entries
///   in the file_detail table
/// * `max_propagation_days` - The number of days the file has to
///   be propagated to all mirrors.
/// * `fds` - The list of all file_details which is used as the basis
///   for the clean up operation.
///
/// # Further Details
///
/// Usually `max_propagation_days` will be lesser than `max_stale_days`.
/// Both parameters can be controlled by the configuration file. If these
/// parameters are not set in the configuration file `max_stale_days`
/// defaults to 3 and `max_propagation_days` defaults to 2.
///
/// If the newest entry is at least `max_propagation_days` old all other
/// entries will be removed if older than `max_stale_days`.
///
/// If the newest entry is not older than `max_propagation_days` at least
/// two entries will be kept in the database.
///
/// The aged file_detail entries will directly be deleted from the
/// database. `fds` will not be updated to reflect the missing entries.
fn age_file_details(
    c: &mut PgConnection,
    fds: &mut Vec<db::models::FileDetail>,
    dirs: &[db::models::Directory],
    max_stale_days: i64,
    max_propagation_days: i64,
) -> Result<(), diesel::result::Error> {
    fds.sort_by(|a, b| {
        b.directory_id
            .cmp(&a.directory_id)
            .then(b.filename.cmp(&a.filename))
            .then(b.timestamp.cmp(&a.timestamp))
    });

    // At this point fds should be sorted by directory_id, filename and
    // timestamp descending. The newest entry should always come first.

    let mut old_id: i32 = -1;
    let mut old_ts: i64 = -1;
    let mut old_name = String::new();
    let now = chrono::offset::Local::now().timestamp();
    let stale = now - (60 * 60 * 24 * max_stale_days);
    let propagation = now - (60 * 60 * 24 * max_propagation_days);
    let mut same_entries = 1;

    let mut delete_list: Vec<i32> = Vec::new();

    for fd in fds {
        let mut in_dirs = false;
        for d in dirs {
            if fd.directory_id == d.id {
                in_dirs = true;
                break;
            }
        }

        if !in_dirs {
            continue;
        }

        let ts = match fd.timestamp {
            Some(t) => t,
            _ => continue,
        };
        if fd.directory_id == old_id && fd.filename == old_name {
            same_entries += 1;
            if ts < stale && (same_entries > 2 || old_ts < propagation) {
                delete_list.push(fd.id);
            }
        } else {
            same_entries = 1;
            old_ts = ts;
        }
        old_id = fd.directory_id;
        old_name = fd.filename.clone();
    }

    if !delete_list.is_empty() {
        debug::STEPS.fetch_add(delete_list.len(), std::sync::atomic::Ordering::SeqCst);
    }

    for d in delete_list {
        let delete = diesel::delete(
            db::schema::file_detail::dsl::file_detail
                .filter(db::schema::file_detail::dsl::id.eq(d)),
        );
        let debug = diesel::debug_query::<diesel::pg::Pg, _>(&delete);
        debug::print_step(debug.to_string());
        delete.execute(c)?;
    }

    Ok(())
}

/// Returns a timestamp from rsync `date` and `time`
fn ctime_from_rsync(date: String, time: String) -> i64 {
    let dt: i64 = match NaiveDateTime::parse_from_str(
        format!("{} {}", date, time).as_str(),
        "%Y/%m/%d %H:%M:%S",
    ) {
        Ok(d) => d.and_utc().timestamp(),
        Err(_) => -1,
    };

    dt
}

/// This should return the same `basename` from the shell
fn basename(path: String) -> String {
    path.split('/').next_back().unwrap().to_string()
}

/// This tries to figure out the version from a given path.
fn get_version_from_path(path: &str) -> String {
    if path.contains("rawhide") {
        return String::from("development");
    }

    let pattern = Regex::new(r"/(([\.\d]+)([-_]\w+)?)/").unwrap();
    let version = match pattern.captures(path) {
        Some(v) if v.len() > 1 => v.get(1).unwrap().as_str().to_string(),
        _ => String::new(),
    };

    if !version.is_empty() {
        return version;
    }

    String::new()
}

/// Guess version and architecture from a given path.
///
/// This returns the version name, the version ID and
/// the architecture ID as found in the database. Both IDs
/// are necessary to add a new entry to the table `repository`.
///
/// If the found version does not exist in the database it is added
/// to the database and to the parameter `versions`. This way the
/// database has not to be contacted to update `versions`.
fn guess_ver_arch_from_path(
    c: &mut PgConnection,
    path: String,
    arches: &[db::models::Arch],
    versions: &mut Vec<db::models::Version>,
    product_id: i32,
    test_paths: &[String],
    do_not_display_paths: &[String],
) -> Result<(String, i32, i32), Box<dyn Error>> {
    let mut arch_id: i32 = -1;
    let mut version_id: i32 = -1;
    let mut version_name = String::new();

    for a in arches {
        let pattern = Regex::new(format!(r".*(^|/){}(/|$).*", a.name).as_str()).unwrap();
        if pattern.is_match(&path) {
            arch_id = a.id;
            break;
        }
    }

    if arch_id == -1 && (path.contains("SRPMS") || path.contains("/src")) {
        for a in arches {
            if a.name == "source" {
                arch_id = a.id;
                break;
            }
        }
    }

    if arch_id == -1 {
        println!("Not able to figure out architecture from {}", path);
        return Err("Not able to figure out architecture".into());
    }

    for v in &mut *versions {
        // This, just like the SRPMS <-> source connection above is a bit
        // unfortunate and hard coded for now. Can easily be pulled into
        // the configuration file if necessary.
        // In the database the version is called 'development' but the
        // repository prefix uses 'rawhide' as the version string.
        let v_name = match v.name.as_str() {
            "development" => "rawhide".to_string(),
            _ => v.name.clone(),
        };
        let pattern = Regex::new(format!(r".*(^|/){}(/|$).*", v_name).as_str()).unwrap();
        if pattern.is_match(&path) && product_id == v.product_id {
            version_id = v.id;
            version_name = v_name;
            break;
        }
    }

    if version_id == -1 {
        let version = get_version_from_path(&path);
        if !version.is_empty() {
            // Version does not exist yet in the database. Let's create it
            let mut is_test = false;
            let mut display = true;
            for tp in test_paths {
                if path.contains(tp) {
                    is_test = true;
                    break;
                }
            }
            for tp in do_not_display_paths {
                if path.contains(tp) {
                    display = false;
                    break;
                }
            }
            let insert = diesel::insert_into(db::schema::version::dsl::version).values((
                db::schema::version::dsl::product_id.eq(product_id),
                db::schema::version::dsl::name.eq(version),
                db::schema::version::dsl::sortorder.eq(0),
                db::schema::version::dsl::is_test.eq(is_test),
                db::schema::version::dsl::display.eq(display),
                db::schema::version::dsl::ordered_mirrorlist.eq(true),
            ));
            debug::STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);

            let debug = diesel::debug_query::<diesel::pg::Pg, _>(&insert);
            debug::print_step(debug.to_string());
            let result = insert
                .returning((
                    db::schema::version::dsl::id,
                    db::schema::version::dsl::name.assume_not_null(),
                    db::schema::version::dsl::product_id.assume_not_null(),
                    db::schema::version::dsl::is_test,
                    db::schema::version::dsl::sortorder,
                    db::schema::version::dsl::display,
                    db::schema::version::dsl::ordered_mirrorlist,
                ))
                .get_results::<db::models::InsertVersion>(c)?;

            versions.push(db::models::Version {
                id: result[0].id,
                name: result[0].name.clone(),
                product_id: result[0].product_id,
                is_test: result[0].is_test,
            });
            version_id = result[0].id;
            version_name = result[0].name.clone();
        }
    }

    Ok((version_name, version_id, arch_id))
}

/// Return the repository prefix based on the `path`, `version` and `rms`.
///
/// * `rms` - this is the repository mapping as found in the configuration file.
///   It consists of a regex and a prefix. If a patch matches the regex the given
///   prefix is used to create the repository prefix.
///
/// The returned repository_prefix consists of the prefix from the configuration file
/// to which the version is added and if appropriate `-source` or `-debug`.
fn repo_prefix(
    path: String,
    version: String,
    rms: &[settings::RepositoryMapping],
    aliases: &[settings::RepositoryAlias],
) -> String {
    let mut is_source_or_debug = String::new();

    if path.contains("/source") || path.contains("/SRPMS") || path.contains("/src") {
        is_source_or_debug = String::from("-source");
    } else if path.contains("/debug") {
        is_source_or_debug = String::from("-debug");
    }

    for rm in rms {
        let pattern = match Regex::new(rm.regex.as_str()) {
            Ok(p) => p,
            Err(_) => {
                println!("Cannot handle regex {}. Skipping", rm.regex);
                continue;
            }
        };

        if pattern.is_match(&path) {
            if version == *"rawhide" {
                return format!("{}{}", rm.prefix, is_source_or_debug);
            } else {
                let mut prefix = format!(
                    "{}{}-",
                    match rm.prefix.contains('$') {
                        // A '$' means that this contains a replacement group. Probably.
                        true => pattern.replace(&path, &rm.prefix).to_string(),
                        _ => rm.prefix.to_string(),
                    },
                    is_source_or_debug
                );

                for a in aliases {
                    if prefix == a.from {
                        prefix = a.to.to_string();
                    }
                }

                let version_with_prefix = match &rm.version_prefix {
                    Some(vp) => format!("{}{}", vp, version),
                    _ => version,
                };

                return format!("{}{}", prefix, version_with_prefix);
            }
        }
    }

    String::new()
}

/// Check if there already is a repository for this prefix and architecture
///
/// This functions goes through `repos` to see if there is already a
/// repository with `prefix` and `arch_id`.
fn check_for_repo(repos: &[db::models::Repository], prefix: String, arch_id: i32) -> bool {
    for r in repos {
        let db_prefix = match &r.prefix {
            Some(p) => p,
            _ => continue,
        };
        let db_arch_id = match &r.arch_id {
            Some(a) => a,
            _ => continue,
        };
        if *db_prefix == prefix && *db_arch_id == arch_id {
            return true;
        }
    }

    false
}

/// Remove non-existing directories from the database
///
/// If a directory has been deleted on the file system it will still exist in the database. This
/// function goes through the list of database directories and if it does not exist on the file
/// system it will be removed from `category_directory`, `host_category_dir`, `directory`,
/// `repository' and `file_detail`.
fn cleanup_database(
    c: &mut PgConnection,
    cds: &HashMap<String, CategoryDirectory>,
    dirs: &[db::models::Directory],
    topdir: String,
) -> Result<usize, diesel::result::Error> {
    for d in dirs {
        let mut dir_gone_from_fs = true;

        for k in cds.keys() {
            let mut with_topdir = format!("{}{}", topdir, k);
            if k.is_empty() {
                with_topdir.pop();
            }

            if d.name == with_topdir {
                dir_gone_from_fs = false;
                break;
            }
        }

        if dir_gone_from_fs {
            debug::STEPS.fetch_add(5, std::sync::atomic::Ordering::SeqCst);
            // Delete from CategoryDirectory (Is it possible to delete multiple entries at once???)
            // Something like 'DELETE FROM category_directory where directory_id = 10 or directory_id = 20'.
            let delete_cd = diesel::delete(
                db::schema::category_directory::dsl::category_directory
                    .filter(db::schema::category_directory::dsl::directory_id.eq(d.id)),
            );
            let debug_cd = diesel::debug_query::<diesel::pg::Pg, _>(&delete_cd);
            debug::print_step(debug_cd.to_string());
            delete_cd.execute(c)?;

            // Delete from HostCategoryDir
            let delete_host_category_dir = diesel::delete(
                db::schema::host_category_dir::dsl::host_category_dir
                    .filter(db::schema::host_category_dir::dsl::directory_id.eq(d.id)),
            );
            let debug_host_category_dir =
                diesel::debug_query::<diesel::pg::Pg, _>(&delete_host_category_dir);
            debug::print_step(debug_host_category_dir.to_string());
            delete_host_category_dir.execute(c)?;

            // Delete from Repository
            let delete_repository = diesel::delete(
                db::schema::repository::dsl::repository
                    .filter(db::schema::repository::dsl::directory_id.eq(d.id)),
            );
            let debug_repository = diesel::debug_query::<diesel::pg::Pg, _>(&delete_repository);
            debug::print_step(debug_repository.to_string());
            delete_repository.execute(c)?;

            // And remove if from FileDetail
            let delete_fd = diesel::delete(
                db::schema::file_detail::dsl::file_detail
                    .filter(db::schema::file_detail::dsl::directory_id.eq(d.id)),
            );
            let debug_fd = diesel::debug_query::<diesel::pg::Pg, _>(&delete_fd);
            debug::print_step(debug_fd.to_string());
            delete_fd.execute(c)?;

            // Delete from Directory
            let delete_dir = diesel::delete(
                db::schema::directory::dsl::directory
                    .filter(db::schema::directory::dsl::id.eq(d.id)),
            );
            let debug_dir = diesel::debug_query::<diesel::pg::Pg, _>(&delete_dir);
            debug::print_step(debug_dir.to_string());
            delete_dir.execute(c)?;
        }
    }
    Ok(0)
}

#[derive(Debug)]
struct DetailsResult {
    md5_sum: String,
    sha1_sum: String,
    sha256_sum: String,
    sha512_sum: String,
    length: i64,
    timestamp: i64,
    target: String,
}

fn get_file_content(
    base: &Option<String>,
    topdir: &str,
    dir: &str,
    target: &str,
    backend: &str,
) -> Result<(String, i64), Box<dyn Error>> {
    use std::fs;

    let backend_config_name = match backend {
        "directory" => "local_prefix",
        "rsync" => "checksum_base",
        _ => return Err(format!("Do not know how to handle backend '{}'", backend).into()),
    };

    let full_target = format!(
        "{}{}{}/{}",
        match base {
            Some(c) => c,
            _ =>
                return Err(format!(
                    "For backend '{}' '{}' needs to be set",
                    backend, backend_config_name
                )
                .into()),
        },
        topdir,
        dir,
        target,
    );

    debug::STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    debug::print_step(format!("Reading {} for checksum creation", full_target));

    if backend == "directory" {
        return Ok((
            fs::read_to_string(&full_target)?,
            fs::metadata(full_target)?.len() as i64,
        ));
    }

    let resp = match reqwest::blocking::get(&full_target) {
        Ok(r) => r,
        Err(e) => return Err(format!("Error '{}' retrieving '{}'", e, full_target).into()),
    };

    {
        use reqwest::StatusCode;

        if resp.status() != StatusCode::OK {
            return Err(format!(
                "Downloading '{}' returned status '{}'",
                full_target,
                resp.status()
            )
            .into());
        };
    }
    let content_length: i64 = match resp.headers().get("content-length") {
        Some(r) => r.to_str()?.parse::<i64>()?,
        _ => 0,
    };

    Ok((resp.text()?, content_length))
}

fn get_details(
    checksum_base: &Option<String>,
    topdir: &str,
    dir: &str,
    target: &str,
    backend: &str,
) -> Result<Vec<DetailsResult>, Box<dyn Error>> {
    let (body, content_length) = get_file_content(checksum_base, topdir, dir, target, backend)?;

    // A web server can answer with status 200 and an error or maintenance
    // page. The checksums of that page in a metalink make every client
    // reject the real repomd.xml of the mirrors.
    let timestamp = xml::get_timestamp(body.clone());
    if timestamp <= 0 {
        return Err(format!(
            "'{}{}/{}' is not a repomd.xml with a timestamp",
            topdir, dir, target
        )
        .into());
    }

    use md5::{Digest, Md5};
    use sha1::Sha1;
    use sha2::{Sha256, Sha512};

    let mut md5 = Md5::new();
    md5.update(&body);
    let mut sha1 = Sha1::new();
    sha1.update(&body);
    let mut sha256 = Sha256::new();
    sha256.update(&body);
    let mut sha512 = Sha512::new();
    sha512.update(&body);

    let to_hex = |hash: &[u8]| -> String { hash.iter().map(|b| format!("{:02x}", b)).collect() };

    Ok(vec![DetailsResult {
        md5_sum: to_hex(&md5.finalize()),
        sha1_sum: to_hex(&sha1.finalize()),
        sha256_sum: to_hex(&sha256.finalize()),
        sha512_sum: to_hex(&sha512.finalize()),
        length: content_length,
        timestamp,
        target: target.to_string(),
    }])
}

fn get_details_via_checksum_file(
    checksum_base: &Option<String>,
    topdir: &str,
    dir: &str,
    target: &str,
    backend: &str,
    files: &Option<Vec<File>>,
) -> Result<Vec<DetailsResult>, Box<dyn Error>> {
    let (body, _) = get_file_content(checksum_base, topdir, dir, target, backend)?;

    // Pre-allocate drs based on the number of files
    let estimated_capacity = files.as_ref().map_or(0, |f| f.len());
    let mut drs: Vec<DetailsResult> = Vec::with_capacity(estimated_capacity);

    if files.is_none() {
        return Ok(Vec::new());
    }

    'outer: for line in body.lines() {
        let elements = line.split(' ').collect::<Vec<_>>();
        if elements.len() == 4 {
            // We are looking for lines like this
            // SHA256 (Fedora-Cloud-Base-34_Beta-1.3.x86_64.qcow2) = e2f87e760162a596a0adeb14d4d563fcad25b5954d3064d98eefda24691574b5
            // Currently only SHA256 is used in the files so let's look for that and SHA512
            if elements[0] != "SHA256" && elements[0] != "SHA512" {
                continue 'outer;
            }

            // Check if the file exists
            let mut file = File::default();
            let file_name = elements[1].trim_start_matches('(').trim_end_matches(')');
            for f in files.as_ref().unwrap() {
                if f.name == file_name {
                    file = f.clone();
                    break;
                }
            }
            if file.name.is_empty() {
                continue 'outer;
            }

            let dr = DetailsResult {
                md5_sum: String::new(),
                sha1_sum: String::new(),
                sha256_sum: match elements[0] {
                    "SHA256" => elements[3].to_string(),
                    _ => String::new(),
                },
                sha512_sum: match elements[0] {
                    "SHA512" => elements[3].to_string(),
                    _ => String::new(),
                },
                length: file.size,
                timestamp: file.timestamp,
                target: file.name,
            };
            drs.push(dr);
        }
    }

    Ok(drs)
}

/// Parameter for the `fill_ifds()` funcion
struct FillIfds<'a> {
    /// InsertFileDetail return vector
    ifds: &'a mut Vec<db::models::InsertFileDetail>,
    /// The name of the checksum target file
    target: &'a str,
    /// Which backend this is using
    backend: &'a str,
    /// The base for creating checksums. For rsync a http URL
    /// For file a directory path
    checksum_base: &'a Option<String>,
    /// topdir as defined by the category
    topdir: &'a str,
    /// The current directory this is about
    dir: &'a str,
    /// The directory for newly created entries
    d_id: i32,
    /// The currently in the database existing entries
    fds: &'a [db::models::FileDetail],
    /// The list of files in this directory. Only used
    /// for '-CHECKSUM' files.
    files: &'a Option<Vec<File>>,
}

fn fill_ifds(p: &mut FillIfds) -> Result<(), Box<dyn Error>> {
    let drs_result = match p.backend {
        "rsync" | "directory" if p.target.ends_with("-CHECKSUM") => get_details_via_checksum_file(
            p.checksum_base,
            p.topdir,
            p.dir,
            p.target,
            p.backend,
            p.files,
        ),
        "rsync" | "directory" => get_details(p.checksum_base, p.topdir, p.dir, p.target, p.backend),
        _ => return Err(format!("Unsupported scan backend '{}'", p.backend).into()),
    };

    let drs = match drs_result {
        Ok(d) => d,
        Err(e) => {
            println!(
                "Getting file details for {} via {} failed: {}. Skipping.",
                p.target, p.backend, e
            );
            return Ok(());
        }
    };

    for dr in drs {
        let mut found_in_db = false;

        // find repomd.xml in file_details
        for fd in p.fds {
            let timestamp_db = fd.timestamp.unwrap_or_default();

            let size_db = fd.size.unwrap_or_default();

            let sha1_db = fd.sha1.clone().unwrap_or_default();

            let md5_db = fd.md5.clone().unwrap_or_default();

            let sha256_db = fd.sha256.clone().unwrap_or_default();

            let sha512_db = fd.sha512.clone().unwrap_or_default();

            if fd.directory_id == p.d_id
                && fd.filename == dr.target
                && size_db == dr.length
                && timestamp_db == dr.timestamp
                && sha1_db == dr.sha1_sum
                && md5_db == dr.md5_sum
                && sha256_db == dr.sha256_sum
                && sha512_db == dr.sha512_sum
            {
                found_in_db = true;
            }
        }

        if !found_in_db {
            p.ifds.push(db::models::InsertFileDetail {
                directory_id: p.d_id,
                filename: dr.target.to_string(),
                timestamp: Some(dr.timestamp),
                size: Some(dr.length),
                sha1: Some(dr.sha1_sum),
                md5: Some(dr.md5_sum),
                sha256: Some(dr.sha256_sum),
                sha512: Some(dr.sha512_sum),
            });
        }
    }

    Ok(())
}

/// Parameter for the `find_repositories()` function.
struct FindRepositories<'a> {
    /// The connection to the database
    c: &'a mut PgConnection,
    /// The hashmap of the file system scan
    cds: &'a mut HashMap<String, CategoryDirectory>,
    /// For rsync based scans a HTTP(S) URL where files can
    /// be downloaded from for checksum creation.
    /// For file based scans the path on the local file system
    /// which contains all the files.
    checksum_base: Option<String>,
    top: String,
    /// The category all these files belong to
    cat: &'a db::functions::Category,
    /// List of existing repositories which will be used
    /// to decide if a new repository needs to be created.
    repos: &'a [db::models::Repository],
    /// Repository mappings from the configuration file
    /// which will be used to create repository prefixes.
    rms: &'a [settings::RepositoryMapping],
    /// The content from the table `file_detail` which will be
    /// amended if a new repomd.xml file has been found.
    fds: &'a mut Vec<db::models::FileDetail>,
    /// List of directory prefixes which should be ignored
    /// when trying to find repositories.
    skip_paths: &'a [String],
    /// If a path contains one of the following strings the
    /// repository will be marked as a test release.
    test_paths: &'a [String],
    /// If one of the following strings is part of the repository
    /// path the repository creation will be skipped.
    skip_repository_paths: &'a [String],
    /// If one of the following strings is part of the path
    /// a newly created version will be set to display = false
    do_not_display_paths: &'a [String],
    /// Which backend is used to scan the primary mirror
    backend: String,
    /// List of Repository aliases for some repositories not
    /// following the default naming scheme.
    aliases: &'a [settings::RepositoryAlias],
}

/// Find repositories in the list of scanned directories.
///
/// Based on the input structure `FindRepositories` this
/// function will create new repository objects in the database.
fn find_repositories(p: &mut FindRepositories) -> Result<usize, Box<dyn Error>> {
    if p.backend != "rsync" && p.backend != "directory" {
        return Err(format!("Cannot handle backend type {}", p.backend).into());
    }

    // Pre-allocate ifds with estimated capacity
    // Estimate: ~10% of directories might have CHECKSUM files with ~5 checksums each
    let estimated_capacity = (p.cds.len() / 10).max(1) * 5;
    let mut ifds: Vec<db::models::InsertFileDetail> = Vec::with_capacity(estimated_capacity);

    let arches = db::functions::get_arches(p.c)?;
    let mut versions = db::functions::get_versions(p.c)?;
    let fds = p.fds.clone();

    let list: Vec<String> = p.cds.keys().cloned().collect();
    'outer: for k in list {
        // No need to look at unchanged entries
        if !p.cds.get(&k).unwrap().ctime_changed {
            continue;
        }
        // Let's go over the files in this directory to see if there
        // is a file ending with '-CHECKSUM' which might contain
        // checksums.
        for f in &p.cds.get(&k).unwrap().files {
            // Currently only files ending in '-CHECKSUM' exist
            if f.name.ends_with("-CHECKSUM") {
                // We found such a file. Now let's parse it and add it
                // to 'ifds' to be later added to the database.
                println!("Found CHECKSUM {}", f.name);
                fill_ifds(&mut FillIfds {
                    ifds: &mut ifds,
                    target: &f.name,
                    backend: &p.backend,
                    checksum_base: &p.checksum_base,
                    topdir: &p.top,
                    dir: &k,
                    d_id: p.cds[&k].directory_id,
                    fds: &fds,
                    files: &Some(p.cds.get(&k).unwrap().files.clone()),
                })?;
            }
        }
        if basename(k.to_string()) == *"repodata" {
            fill_ifds(&mut FillIfds {
                ifds: &mut ifds,
                target: "repomd.xml",
                backend: &p.backend,
                checksum_base: &p.checksum_base,
                topdir: &p.top,
                dir: &k,
                d_id: p.cds[&k].directory_id,
                fds: &fds,
                files: &None,
            })?;

            for s in p.skip_repository_paths {
                if k.contains(s) {
                    continue 'outer;
                }
            }
            let parent = String::from(Path::new(&k).parent().unwrap().to_str().unwrap());
            // 'parent' should always be a key of cds
            let cd = p.cds.get(&parent).unwrap();
            let with_topdir = match parent.is_empty() {
                true => p.top.clone(),
                false => format!("{}{}", p.top, parent),
            };

            for s in p.skip_paths {
                if with_topdir.starts_with(s) {
                    // Never create a repository for this path
                    continue 'outer;
                }
            }

            let Some(product_id) = p.cat.product_id else {
                println!(
                    "Category {} has no product. No version for {}",
                    p.cat.name, with_topdir
                );
                println!("Not creating repository in database");
                continue;
            };
            let (version_name, version_id, arch_id) = guess_ver_arch_from_path(
                p.c,
                with_topdir.clone(),
                &arches,
                &mut versions,
                product_id,
                p.test_paths,
                p.do_not_display_paths,
            )?;
            if version_id == -1 {
                println!("Not able to guess version for {}", with_topdir);
                println!("Not creating repository in database");
                continue;
            }
            let prefix = repo_prefix(with_topdir.clone(), version_name, p.rms, p.aliases);
            if prefix.is_empty() {
                println!("Not able to determine prefix for {}", with_topdir);
                println!("Not creating repository in database");
                continue;
            }
            if !check_for_repo(p.repos, prefix.clone(), arch_id) {
                // repository.name is unique, so the INSERT fails for a
                // directory that already has a repository with another prefix
                // or arch. A repository_mapping that produces a different
                // prefix than the one in the database causes this.
                if let Some(r) = p.repos.iter().find(|r| r.name == with_topdir) {
                    println!(
                        "Repository {} exists with prefix={}, arch={}, not prefix={}, arch={}. \
                         Check repository_mapping. Skipping.",
                        with_topdir,
                        r.prefix.as_deref().unwrap_or("NULL"),
                        r.arch_id.map_or("NULL".to_string(), |a| a.to_string()),
                        prefix,
                        arch_id
                    );
                    continue;
                }
                if let Err(e) = db::functions::create_repository(
                    p.c,
                    cd.directory_id,
                    with_topdir,
                    p.cat.id,
                    version_id,
                    arch_id,
                    prefix.clone(),
                ) {
                    println!(
                        "Repository creation failed for {}: {}. Skipping.",
                        prefix, e
                    );
                    continue;
                }
            }
        }
    }

    if !ifds.is_empty() {
        let insert = diesel::insert_into(db::schema::file_detail::dsl::file_detail).values(&ifds);

        debug::STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let debug = diesel::debug_query::<diesel::pg::Pg, _>(&insert);
        debug::print_step(debug.to_string());

        let result = insert.get_results::<db::models::FileDetail>(p.c)?;
        for r in result {
            p.fds.push(r.clone());
        }
    }

    Ok(0)
}

fn is_excluded(path: String, excludes: &[String]) -> bool {
    for ex in excludes {
        let pattern = match Regex::new(ex.as_str()) {
            Ok(p) => p,
            Err(_) => {
                println!("Cannot handle exclude regex {}. Skipping", ex);
                continue;
            }
        };

        if pattern.is_match(&path) {
            println!("{} is excluded because of {}", path, ex);
            return true;
        }
    }

    false
}

fn add_entry_to_category_directories(
    fi: FileInfo,
    cds: &mut HashMap<String, CategoryDirectory>,
    excludes: &[String],
    topdir: &str,
) {
    let name = match fi.name {
        Some(n) => n,
        _ => return,
    };

    let base = basename(String::from(&name));
    let dir = match Path::new(&name).parent() {
        Some(parent) => match parent.to_str() {
            Some(p) => match fi.is_directory {
                true if base == "." => String::new(),
                true => name,
                _ => String::from(p),
            },
            _ => {
                println!("Failed getting parent path for {}", name);
                return;
            }
        },
        _ => String::new(),
    };

    let with_topdir = match dir.is_empty() {
        true => String::from(topdir),
        false => format!("{}{}", topdir, dir),
    };

    if is_excluded(with_topdir, excludes) {
        return;
    }

    let cd: &mut CategoryDirectory = match cds.get_mut(&dir) {
        Some(v) => &mut *v,
        None => {
            cds.insert(String::from(&dir), CategoryDirectory::default());
            &mut *cds.get_mut(&dir).unwrap()
        }
    };

    if fi.is_directory {
        cd.ctime = fi.timestamp;
        cd.readable = fi.is_readable;
    } else {
        let file = File {
            name: base,
            size: fi.size,
            timestamp: fi.timestamp,
        };
        cd.files.push(file);
    }
}

fn list_categories(cl: &[db::functions::Category]) {
    let mut table = prettytable::Table::new();
    table.set_format(*format::consts::FORMAT_NO_BORDER_LINE_SEPARATOR);

    table.set_titles(row!["Category Name", "Category top directory"]);

    for c in cl {
        table.add_row(row![c.name, c.topdir]);
    }

    table.printstd();
}

// This function returns a JSON string of the newest
// files in the given directory.
// If there are more than max (10) of either .rpm
// or .html files only the newest 10 files are
// returned.
// This is the list of files the crawler will search for.
fn short_filelist(cd: &CategoryDirectory) -> String {
    let mut files = cd.files.clone();
    let mut html = 0;
    let mut rpm = 0;
    let max = 10;
    files.sort_by_key(|f| std::cmp::Reverse(f.timestamp));
    for f in &files {
        if f.name.ends_with(".html") {
            html += 1;
        }
        if f.name.ends_with(".rpm") {
            rpm += 1;
        }
    }
    let limit: usize = if rpm > max || html > max {
        max
    } else {
        files.len()
    };
    serde_json::to_string(&files[0..limit]).unwrap_or_default()
}

fn update_category_directory(
    c: &mut PgConnection,
    uc: &[db::models::Directory],
    cat_id: i32,
) -> Result<usize, diesel::result::Error> {
    use db::schema::category_directory;
    use db::schema::category_directory::dsl::*;
    #[derive(Insertable)]
    #[diesel(table_name = category_directory)]
    struct InsertCategoryDirectory<'a> {
        category_id: &'a i32,
        directory_id: &'a i32,
    }

    let new_cds: Vec<InsertCategoryDirectory> = uc
        .iter()
        .map(|i| InsertCategoryDirectory {
            category_id: &cat_id,
            directory_id: &i.id,
        })
        .collect();

    let insert = diesel::insert_into(category_directory).values(&new_cds);

    debug::STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let debug = diesel::debug_query::<diesel::pg::Pg, _>(&insert);
    debug::print_step(debug.to_string());

    insert.execute(c)
}

fn add_directories(
    c: &mut PgConnection,
    ad: &HashMap<String, CategoryDirectory>,
    cat_id: i32,
) -> Result<Vec<db::models::Directory>, diesel::result::Error> {
    if ad.is_empty() {
        return Ok(Vec::new());
    }

    use db::schema::directory;
    use db::schema::directory::dsl::*;
    #[derive(Insertable, Derivative)]
    #[derivative(Debug)]
    #[diesel(table_name = directory)]
    struct InsertDirectory<'a> {
        readable: &'a bool,
        ctime: &'a i64,
        #[derivative(Debug = "ignore")]
        files: Vec<u8>,
        name: &'a String,
    }

    let new_directories: Vec<InsertDirectory> = ad
        .iter()
        .map(|(k, v)| InsertDirectory {
            readable: &v.readable,
            ctime: &v.ctime,
            name: k,
            files: short_filelist(v).as_bytes().to_vec(),
        })
        .collect();

    let insert = diesel::insert_into(directory).values(&new_directories);

    debug::STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    debug::print_step(format!("INSERT INTO directory {:?}", new_directories));

    let result = insert.get_results::<db::models::Directory>(c)?;

    update_category_directory(c, &result, cat_id)?;

    Ok(result)
}

fn sync_category_directories(
    c: &mut PgConnection,
    topdir: String,
    cat_id: i32,
    dirs: &mut Vec<db::models::Directory>,
    cds: &mut HashMap<String, CategoryDirectory>,
) -> Result<(), Box<dyn Error>> {
    let mut update_directories: Vec<UpdateDirectory> = Vec::new();
    let mut ad: HashMap<String, CategoryDirectory> = HashMap::new();
    let keys: Vec<_> = cds.keys().cloned().collect();
    for k in &keys {
        let mut not_found = true;
        let cd = cds.get_mut(k).unwrap();
        let mut with_topdir = format!("{}{}", topdir, k);
        if k.is_empty() {
            with_topdir.pop();
        }
        for d in &*dirs {
            if d.name == with_topdir {
                not_found = false;
                // A NULL in directory.ctime or directory.readable differs
                // from every scanned value and causes an update. A NULL in
                // directory.files alone causes no update. The file list is
                // written the next time directory.ctime changes.
                let ctime_changed = d.ctime != Some(cd.ctime);
                let readable_changed = d.readable != Some(cd.readable);
                if ctime_changed || readable_changed {
                    let mut entry = UpdateDirectory {
                        dir: d.clone(),
                        ctime_changed,
                        readable_changed,
                        files_changed: false,
                    };
                    if ctime_changed {
                        entry.dir.ctime = Some(cd.ctime);
                        cd.ctime_changed = true;
                    }
                    if readable_changed {
                        entry.dir.readable = Some(cd.readable);
                    }
                    if readable_changed || ctime_changed {
                        let json = short_filelist(cd);
                        if d.files.as_deref() != Some(json.as_bytes()) {
                            entry.dir.files = Some(json.into_bytes());
                            entry.files_changed = true;
                        }
                    }
                    entry.dir.id = d.id;
                    update_directories.push(entry);
                }
                cd.directory_id = d.id;
                break;
            }
        }
        if not_found {
            ad.insert(with_topdir, cd.clone());
        }
    }

    debug::STEPS.fetch_add(
        update_directories.len(),
        std::sync::atomic::Ordering::SeqCst,
    );

    let new_dirs = add_directories(c, &ad, cat_id)?;
    for i in &new_dirs {
        dirs.push(i.clone());

        cds.get_mut(i.name.trim_start_matches(&topdir))
            .unwrap()
            .directory_id = i.id;
        // Track that this is a new entry
        cds.get_mut(i.name.trim_start_matches(&topdir))
            .unwrap()
            .ctime_changed = true;
    }

    for u in update_directories {
        use db::schema::directory;
        use db::schema::directory::dsl::*;
        #[derive(AsChangeset, Default, Derivative)]
        #[derivative(Debug)]
        #[diesel(table_name = directory)]
        struct UpdateDirectory<'a> {
            readable: Option<&'a bool>,
            ctime: Option<&'a i64>,
            #[derivative(Debug = "ignore")]
            files: Option<&'a Vec<u8>>,
        }

        let mut ud = UpdateDirectory::default();

        if u.ctime_changed {
            ud.ctime = u.dir.ctime.as_ref();
        }
        if u.readable_changed {
            ud.readable = u.dir.readable.as_ref();
        }
        if u.files_changed {
            ud.files = u.dir.files.as_ref();
        }

        let target = directory.filter(db::schema::directory::dsl::id.eq(u.dir.id));

        let update = diesel::update(target).set(&ud);

        debug::print_step(format!("UPDATE directory {:?} where ID = {}", ud, u.dir.id));

        update.execute(c)?;
    }

    Ok(())
}

/// Resolve the content of a symbolic link to a path relative to the top
/// directory of the category.
///
/// Returns `None` for an absolute `target` and for a `target` which points
/// outside of the top directory of the category.
fn resolve_symlink(name: &str, target: &str) -> Option<String> {
    if target.starts_with('/') {
        return None;
    }

    let mut parts: Vec<&str> = name.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }

    Some(parts.join("/"))
}

/// Find the symbolic links which point to a scanned directory.
///
/// Returns a map from the name of the symbolic link, including `topdir`, to
/// the ID of the directory it points to. `cds` needs to have the directory
/// IDs from the database, so this has to run after
/// `sync_category_directories()`.
fn directory_aliases(
    symlinks: &[Symlink],
    cds: &HashMap<String, CategoryDirectory>,
    excludes: &[String],
    topdir: &str,
) -> HashMap<String, i32> {
    let links: HashMap<&str, &str> = symlinks
        .iter()
        .map(|s| (s.name.as_str(), s.target.as_str()))
        .collect();
    let mut aliases: HashMap<String, i32> = HashMap::new();

    for s in symlinks {
        if cds.contains_key(&s.name) {
            continue;
        }

        let mut name = s.name.clone();
        let mut resolved: Option<String> = None;
        // A symbolic link can point to another symbolic link, and such a
        // chain can be a loop. Stop after eight symbolic links.
        for _ in 0..8 {
            let target = match links.get(name.as_str()) {
                Some(t) => match resolve_symlink(&name, t) {
                    Some(r) => r,
                    None => break,
                },
                None => break,
            };
            if cds.contains_key(&target) {
                resolved = Some(target);
                break;
            }
            name = target;
        }

        let target = match resolved {
            Some(t) => t,
            None => continue,
        };

        // An alias makes every directory below its target available below
        // the name of the symbolic link. A target which contains the
        // symbolic link, like `latest -> .`, would repeat the whole
        // directory tree below itself.
        if target.is_empty() || s.name.starts_with(&format!("{}/", target)) {
            println!(
                "Not creating an alias for {}, {} is one of its parent directories",
                s.name, s.target
            );
            continue;
        }

        let with_topdir = format!("{}{}", topdir, s.name);
        if is_excluded(with_topdir.clone(), excludes) {
            continue;
        }

        aliases.insert(with_topdir, cds[&target].directory_id);
    }

    aliases
}

/// Make the table `directory_alias` match `aliases` for the given category.
///
/// `aliases` is the result of `directory_aliases()`. An alias of this
/// category which is in the database but not in `aliases` is deleted, also
/// without `--delete`. Deleting an alias loses no data, because the next
/// scan which finds the symbolic link creates the alias again.
fn sync_directory_aliases(
    c: &mut PgConnection,
    cat_id: i32,
    aliases: &HashMap<String, i32>,
) -> Result<(), diesel::result::Error> {
    use db::schema::directory_alias::dsl;

    let existing = db::functions::get_directory_aliases(c, cat_id)?;

    let stale: Vec<i32> = existing
        .iter()
        .filter(|e| !aliases.contains_key(&e.name))
        .map(|e| e.id)
        .collect();

    if !stale.is_empty() {
        let delete = diesel::delete(dsl::directory_alias.filter(dsl::id.eq_any(&stale)));
        debug::STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let debug = diesel::debug_query::<diesel::pg::Pg, _>(&delete);
        debug::print_step(debug.to_string());
        delete.execute(c)?;
    }

    let changed: Vec<_> = aliases
        .iter()
        .filter(|(name, directory_id)| {
            !existing
                .iter()
                .any(|e| e.name == **name && e.directory_id == **directory_id)
        })
        .map(|(name, directory_id)| (dsl::name.eq(name), dsl::directory_id.eq(directory_id)))
        .collect();

    if changed.is_empty() {
        return Ok(());
    }

    // An alias whose directory is no longer part of the category is not in
    // `existing`, but its name is still in the table. The upsert moves such
    // an alias to the new directory.
    let upsert = diesel::insert_into(dsl::directory_alias)
        .values(&changed)
        .on_conflict(dsl::name)
        .do_update()
        .set(dsl::directory_id.eq(diesel::upsert::excluded(dsl::directory_id)));
    debug::STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let debug = diesel::debug_query::<diesel::pg::Pg, _>(&upsert);
    debug::print_step(debug.to_string());
    upsert.execute(c)?;

    Ok(())
}

fn handle_unreadable(cds: &mut HashMap<String, CategoryDirectory>) {
    let mut cds_keys: Vec<String> = cds.keys().cloned().collect();
    cds_keys.sort();

    let cds_copy = cds.clone();

    for d in &cds_keys {
        let cd = match cds.get_mut(d) {
            Some(c) => c,
            _ => continue,
        };

        let parent: String = match Path::new(&d).parent() {
            Some(p) => match p.to_str() {
                Some(pp) => pp.to_string(),
                _ => continue,
            },
            _ => continue,
        };

        let parent_entry = match cds_copy.get(&parent) {
            Some(p) => p,
            _ => continue,
        };
        if !parent_entry.readable && cd.readable {
            cd.readable = false;
        }
    }
}

fn is_not_hidden(entry: &DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .map(|s| entry.depth() == 0 || !s.starts_with('.'))
        .unwrap_or(false)
}

/// Remove the first `n` characters of `s`.
///
/// This works on characters and not on bytes to avoid panicking on a path
/// which has a multi byte character in the first `n` bytes.
fn skip_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((offset, _)) => &s[offset..],
        // The string is not longer than `n` characters, nothing is left.
        None => "",
    }
}

/// Turn a path from `fullfiletimelist-fedora` into a path relative to the
/// topdir of the "Fedora Linux" category.
///
/// "Fedora Linux" is the only category which starts one directory level
/// lower than its fullfiletimelist:
///
/// * "Fedora Linux" -> pub/fedora/linux
/// * "Fedora EPEL"  -> pub/epel
///
/// fullfiletimelist-fedora describes pub/fedora and its paths therefore
/// start at "linux/", which has to be removed so that topdir + path points
/// to the right entry. This is the same transformation the Python
/// implementation in mirrormanager2 does, including the two quirks it has
/// for entries which are not below "linux/":
///
/// * the entry for "linux" itself becomes the topdir of the category
/// * for files the name is taken from the unmodified path, so a sibling of
///   "linux/" such as "update-fullfiletimelist.lock" keeps its name and is
///   recorded in the topdir of the category
fn fedora_linux_path(path: &str, is_directory: bool) -> String {
    let stripped = skip_chars(path, 6);

    if is_directory {
        return stripped.to_string();
    }

    let name = basename(path.to_string());
    match Path::new(stripped).parent().and_then(Path::to_str) {
        Some("") | None => name,
        Some(parent) => format!("{}/{}", parent, name),
    }
}

fn scan_local_directory(
    cds: &mut HashMap<String, CategoryDirectory>,
    excludes: &[String],
    topdir: &str,
    url: &str,
    skip_fftl: bool,
    category_name: &str,
) -> Result<Vec<Symlink>, Box<dyn Error>> {
    use glob::glob;
    use std::os::unix::fs::PermissionsExt;

    let mut symlinks: Vec<Symlink> = Vec::new();

    // For "Fedora Linux" category, fullfiletimelist is one directory up
    let fftl_pattern = if category_name == "Fedora Linux" {
        format!("{}/../fullfiletimelist-*", url)
    } else {
        format!("{}/fullfiletimelist-*", url)
    };

    let fullfiletimelist = match glob(&fftl_pattern)?.next() {
        Some(Ok(fftm)) => fftm.into_os_string().into_string().unwrap(),
        _ => "".to_string(),
    };

    if !fullfiletimelist.is_empty() && !skip_fftl {
        debug::print_step(format!(
            "Local directory ({}) scan using {}",
            url, fullfiletimelist
        ));
        // A fullfiletimelist-* file has no line for the directory it
        // describes. Without an entry for the top directory,
        // add_entry_to_category_directories() creates the top directory as
        // unreadable when it adds the first file in it. handle_unreadable()
        // then marks every direct subdirectory as unreadable. Add the top
        // directory with the readable state from the file system before
        // reading the list. For "Fedora Linux", the line for "linux" in
        // fullfiletimelist-fedora is the top directory and replaces the
        // entry added here. mm2_update-master-directory-list also stores a
        // ctime of 0 for the top directory.
        let top = std::fs::metadata(url)?;
        add_entry_to_category_directories(
            FileInfo {
                is_directory: true,
                is_readable: (top.permissions().mode() & 0o4) != 0,
                size: 0,
                timestamp: 0,
                name: Some(String::new()),
            },
            cds,
            excludes,
            topdir,
        );

        let file = std::fs::File::open(fullfiletimelist)?;
        let data = unsafe { memmap::MmapOptions::new().map(&file)? };
        for line in data.split(|elem| elem == &b'\n') {
            let v: Vec<&str> = std::str::from_utf8(line)?.split('\t').collect();
            if v.len() < 4 {
                continue;
            }
            if v[1].starts_with('l') {
                // A fullfiletimelist-* file does not contain the target of a
                // symbolic link. Read the target from the file system.
                let name = match category_name {
                    "Fedora Linux" => v[3].strip_prefix("linux/"),
                    _ => Some(v[3]),
                };
                if let Some(name) = name {
                    if let Ok(target) = std::fs::read_link(Path::new(url).join(name)) {
                        symlinks.push(Symlink {
                            name: name.to_string(),
                            target: target.to_string_lossy().into_owned(),
                        });
                    }
                }
            }
            let is_directory = v[1].starts_with('d');
            let path = match category_name {
                "Fedora Linux" => fedora_linux_path(v[3], is_directory),
                _ => v[3].to_string(),
            };
            let info = FileInfo {
                is_directory,
                is_readable: !v[1].contains('-'),
                size: v[2].parse()?,
                timestamp: v[0].parse()?,
                name: Some(path),
            };
            add_entry_to_category_directories(info, cds, excludes, topdir);
        }

        return Ok(symlinks);
    }

    debug::print_step(format!("Local directory ({}) scan", url));
    WalkDir::new(url)
        .into_iter()
        .filter_entry(is_not_hidden)
        .filter_map(|v| v.ok())
        .inspect(|info| {
            if !info.path_is_symlink() {
                return;
            }
            let name = info
                .path()
                .display()
                .to_string()
                .split(topdir)
                .map(str::to_string)
                .collect::<Vec<String>>()
                .get(1)
                .cloned();
            if let (Some(name), Ok(target)) = (name, std::fs::read_link(info.path())) {
                symlinks.push(Symlink {
                    name,
                    target: target.to_string_lossy().into_owned(),
                });
            }
        })
        .map(|info| FileInfo {
            is_directory: info.file_type().is_dir(),
            is_readable: (info.metadata().unwrap().permissions().mode() & 0o4) != 0,
            size: info.metadata().unwrap().len() as i64,
            timestamp: info
                .metadata()
                .unwrap()
                .modified()
                .unwrap()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64,
            name: info
                .path()
                .display()
                .to_string()
                .split(topdir)
                .map(str::to_string)
                .collect::<Vec<String>>()
                .get(1)
                .cloned(),
        })
        .for_each(|x| {
            add_entry_to_category_directories(x, cds, excludes, topdir);
        });

    Ok(symlinks)
}

fn scan_with_rsync(
    cds: &mut HashMap<String, CategoryDirectory>,
    excludes: &[String],
    topdir: &str,
    category_rsync_options: &[String],
    rsync_options: &[String],
    url: &str,
) -> Result<Vec<Symlink>, Box<dyn Error>> {
    debug::print_step(format!(
        "Running rsync -r -l --no-human-readable {:?} {:?} {}",
        rsync_options, category_rsync_options, url
    ));

    let output = Command::new("rsync")
        // We always need '-r' and '--no-human-readable'
        .arg("-r")
        // Without '-l' rsync lists a symbolic link without its target.
        .arg("-l")
        .arg("--no-human-readable")
        .args(rsync_options)
        .args(category_rsync_options)
        .arg(url)
        .output();

    let pattern = Regex::new(r"([drwSsx-]{10})\s*(.*) (.*) (.*) (.*)")?;
    let readable_pattern = Regex::new(r"^d......r.x").unwrap();
    // rsync lists a symbolic link as "lrwxrwxrwx 4 2026/11/10 20:43:28 10z -> 10.3".
    // `pattern` does not match a line which starts with 'l'. A symbolic
    // link therefore never becomes a file of its parent directory.
    let symlink_pattern = Regex::new(r"^l\S{9}\s+\d+ \S+ \S+ (.*)$")?;

    let listing = String::from_utf8(output?.stdout)?;

    let symlinks: Vec<Symlink> = listing
        .lines()
        .filter_map(|line| symlink_pattern.captures(line))
        .filter_map(|info| {
            info[1].split_once(" -> ").map(|(name, target)| Symlink {
                name: name.to_string(),
                target: target.to_string(),
            })
        })
        .collect();

    listing
        .lines()
        .filter_map(|line| pattern.captures(line))
        .map(|info| FileInfo {
            is_directory: info[1].starts_with('d'),
            is_readable: readable_pattern.is_match(&info[1]),
            size: info[2].parse().unwrap(),
            timestamp: ctime_from_rsync(info[3].to_string(), info[4].to_string()),
            name: info.get(5).map(|n| n.as_str().trim().to_string()),
        })
        .for_each(|x| {
            add_entry_to_category_directories(x, cds, excludes, topdir);
        });

    Ok(symlinks)
}

struct Parameters {
    list_categories: bool,
    category_specified: bool,
    category_name: String,
    delete_directories: bool,
    config_file: String,
    skip_fftl: bool,
}

fn setup_params() -> Parameters {
    let args: Vec<String> = env::args().collect();
    let program = args[0].clone();
    let mut opts = Options::new();

    let mut params = Parameters {
        list_categories: false,
        category_specified: false,
        category_name: "".to_string(),
        delete_directories: false,
        config_file: String::from("/etc/mirrormanager/scan-primary-mirror.toml"),
        skip_fftl: false,
    };

    opts.optmulti(
        "c",
        "config",
        &format!("configuration file ({})", params.config_file),
        "CONFIG",
    );
    opts.optflagmulti("d", "debug", "enable debug");
    opts.optflagmulti("", "list-categories", "list available catagories");
    opts.optflagmulti(
        "",
        "delete-directories",
        "delete directories from the database that no longer exist",
    );
    opts.optflagmulti(
        "",
        "skip-fullfiletimelist",
        "do not look for a fullfiletimelist-*; actually scan the filesystem",
    );

    opts.optmulti("", "category", "only scan category CATEGORY", "CATEGORY");

    let matches = match opts.parse(&args[1..]) {
        Ok(m) => m,
        _ => {
            print!(
                "{}",
                opts.usage(format!("Usage: {} [options]", program).as_str())
            );
            process::exit(0);
        }
    };

    if matches.opt_present("debug") {
        debug::DEBUG.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    if matches.opt_present("list-categories") {
        params.list_categories = true;
    }

    if matches.opt_present("skip-fullfiletimelist") {
        params.skip_fftl = true;
    }

    if matches.opt_present("category") {
        params.category_specified = true;
        params.category_name =
            matches.opt_strs("category")[matches.opt_count("category") - 1].to_string();
    }

    if matches.opt_present("delete-directories") {
        params.delete_directories = true;
    }

    if matches.opt_present("config") {
        params.config_file =
            matches.opt_strs("config")[matches.opt_count("config") - 1].to_string();
    }

    params
}

fn main() {
    let mut category = db::functions::Category {
        id: -1,
        name: "".to_string(),
        topdir: "".to_string(),
        product_id: None,
    };

    let params = setup_params();

    let settings = match Settings::new(params.config_file) {
        Ok(s) => s,
        Err(e) => {
            println!("Configuration file parsing failed: {}", e);
            process::exit(1);
        }
    };

    let mut connection = match PgConnection::establish(&settings.database.url) {
        Ok(c) => c,
        Err(e) => {
            println!("Connection to the database failed: {}", e);
            process::exit(1);
        }
    };

    let cl = db::functions::get_categories(&mut connection);

    if params.list_categories {
        list_categories(&cl);
        process::exit(0);
    }

    if !params.category_specified {
        println!("Please specify a category using '--category'\n");
        list_categories(&cl);
        process::exit(1);
    }
    for c in &cl {
        if params.category_name == c.name {
            category = c.clone();
        }
    }

    if category.id == -1 {
        println!(
            "Category {} not found. Please use one of the following:\n",
            params.category_name
        );
        list_categories(&cl);
        process::exit(1);
    }

    // Now we know that the category specified exists in the database also check if
    // it exists in the configuration file
    let config_file_categories = match &settings.category {
        Some(c) => c,
        _ => {
            println!("No categories found in the configuration file");
            process::exit(1);
        }
    };

    let mut config_file_category = settings::Category::default();

    for c in config_file_categories {
        if c.name == params.category_name {
            config_file_category = c.clone();
        }
    }

    if config_file_category.name.is_empty() {
        println!(
            "Category '{}' not found in configuration file",
            params.category_name
        );
        process::exit(1);
    }

    let category_rsync_options: Vec<String> = match &config_file_category.options {
        Some(opt) => opt.split(' ').map(str::to_string).collect::<Vec<String>>(),
        _ => vec![],
    };

    let rsync_options: Vec<String> = match &settings.common_rsync_options {
        Some(ro) => ro.split(' ').map(str::to_string).collect::<Vec<String>>(),
        _ => vec![],
    };

    let mut excludes: Vec<String> = match &settings.excludes {
        Some(ex) => ex.to_vec(),
        _ => vec![],
    };

    let category_excludes: Vec<String> = match &config_file_category.excludes {
        Some(ex) => ex.to_vec(),
        _ => vec![],
    };

    excludes.extend(category_excludes);

    let mut cds: HashMap<String, CategoryDirectory> = HashMap::new();

    let topdir = match category.topdir.ends_with('/') {
        true => String::from(&category.topdir),
        false if category.topdir.is_empty() => String::from(""),
        false => format!("{}/", category.topdir),
    };

    let symlinks = match match config_file_category.r#type.as_str() {
        "rsync" => scan_with_rsync(
            &mut cds,
            &excludes,
            &topdir,
            &category_rsync_options,
            &rsync_options,
            &config_file_category.url,
        ),
        "directory" => scan_local_directory(
            &mut cds,
            &excludes,
            &topdir,
            &config_file_category.url,
            params.skip_fftl,
            &config_file_category.name,
        ),
        _ => {
            println!(
                "Cannot handle type '{}' of category '{}'",
                config_file_category.r#type, params.category_name
            );
            process::exit(1);
        }
    } {
        Ok(s) => s,
        Err(e) => {
            println!("Scanning {} failed with {}", config_file_category.url, e);
            process::exit(1);
        }
    };

    handle_unreadable(&mut cds);

    let mut d = db::functions::get_directories(&mut connection, category.id);

    if let Err(e) = sync_category_directories(
        &mut connection,
        topdir.clone(),
        category.id,
        &mut d,
        &mut cds,
    ) {
        println!("Syncing changes to database failed {}", e);
        process::exit(1);
    }

    match db::functions::directory_alias_table_exists(&mut connection) {
        Ok(true) => {
            let aliases = directory_aliases(&symlinks, &cds, &excludes, &topdir);
            if let Err(e) = sync_directory_aliases(&mut connection, category.id, &aliases) {
                println!("Syncing directory aliases to database failed {}", e);
                process::exit(1);
            }
        }
        Ok(false) => {
            println!("Table directory_alias does not exist. Not recording symbolic links.")
        }
        Err(e) => {
            println!("Checking for table directory_alias failed {}", e);
            process::exit(1);
        }
    }

    let repositories = match db::functions::get_repositories(&mut connection) {
        Ok(r) => r,
        Err(e) => {
            println!("Reading repositories from the database failed: {:#?}", e);
            process::exit(1);
        }
    };
    let repository_mappings: Vec<settings::RepositoryMapping> = match &settings.repository_mapping {
        Some(rm) => rm.to_vec(),
        _ => Vec::new(),
    };

    let repository_aliases: Vec<settings::RepositoryAlias> = match &settings.repository_aliases {
        Some(ra) => ra.to_vec(),
        _ => Vec::new(),
    };

    let skip_paths: Vec<String> = match &settings.skip_paths_for_version {
        Some(ex) => ex.to_vec(),
        _ => vec![],
    };
    let test_paths: Vec<String> = match &settings.test_paths {
        Some(ex) => ex.to_vec(),
        _ => vec![],
    };
    let skip_repository_paths: Vec<String> = match &settings.skip_repository_paths {
        Some(ex) => ex.to_vec(),
        _ => vec![],
    };
    let do_not_display_paths: Vec<String> = match &settings.do_not_display_paths {
        Some(ex) => ex.to_vec(),
        _ => vec![],
    };
    let mut fds = db::functions::get_file_details(&mut connection);
    let mut find_parameter = FindRepositories {
        c: &mut connection,
        cds: &mut cds,
        checksum_base: match config_file_category.r#type.as_str() {
            "rsync" => config_file_category.checksum_base,
            "directory" => Some(
                config_file_category
                    .url
                    .split(&topdir)
                    .map(str::to_string)
                    .collect::<Vec<String>>()[0]
                    .clone(),
            ),
            _ => None,
        },
        top: topdir.clone(),
        cat: &category,
        repos: &repositories,
        rms: &repository_mappings,
        fds: &mut fds,
        skip_paths: &skip_paths,
        test_paths: &test_paths,
        skip_repository_paths: &skip_repository_paths,
        do_not_display_paths: &do_not_display_paths,
        backend: config_file_category.r#type,
        aliases: &repository_aliases,
    };
    if let Err(e) = find_repositories(&mut find_parameter) {
        println!("Creating repositories in database failed {}", e);
        process::exit(1);
    }

    if let Err(e) = age_file_details(
        &mut connection,
        &mut fds,
        &d,
        settings.max_stale_days.unwrap_or(3),
        settings.max_propagation_days.unwrap_or(2),
    ) {
        println!("File Detail aging failed {}", e);
        process::exit(1);
    }

    if params.delete_directories {
        if let Err(e) = cleanup_database(&mut connection, &cds, &d, topdir) {
            println!("Database cleanup failed {}", e);
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod scan_primary_mirror_test;
