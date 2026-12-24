//! `composer:` entries in `extends`, for a file in an installed Composer package.

use std::path::Path;
use std::path::PathBuf;

use serde_json::Value;

use crate::error::Error;

/// Prefix of an `extends` entry for an installed Composer package.
pub(super) const COMPOSER_PREFIX: &str = "composer:";

/// Where a Composer package was found by [`find_composer_package`].
#[derive(Debug, PartialEq, Eq)]
enum PackageLookup {
    /// The package's directory.
    Installed(PathBuf),
    /// The package is a metapackage, listed without an install path in this `installed.json`.
    Metapackage(PathBuf),
    /// The package isn't installed. Holds the `installed.json` files read while looking for it.
    NotInstalled(Vec<PathBuf>),
}

/// Resolve `composer:<vendor>/<name>[/<path>]` to a path inside the installed package.
///
/// `entry` is the whole entry and `package_entry` the part after the prefix. The package is
/// found by [`find_composer_package`]. The path after the package name can be a file or a
/// directory, and is checked by the caller like any other entry.
pub(super) fn resolve_composer_entry(
    entry: &str,
    package_entry: &str,
    base_dir: &Path,
    declaring_file: &Path,
) -> Result<PathBuf, Error> {
    let Some((package, sub_path)) = split_composer_package_entry(package_entry) else {
        return Err(Error::InvalidExtendsEntry {
            path: declaring_file.to_path_buf(),
            reason: format!(
                "`{entry}` isn't a Composer package name; expected `composer:<vendor>/<name>`, \
                 optionally followed by a path inside the package"
            ),
        });
    };

    let vendor_override = std::env::var_os("COMPOSER_VENDOR_DIR").filter(|value| !value.is_empty());
    let install_path = match find_composer_package(package, base_dir, vendor_override.as_deref().map(Path::new)) {
        PackageLookup::Installed(install_path) => install_path,
        PackageLookup::Metapackage(installed_file) => {
            return Err(Error::InvalidExtendsEntry {
                path: declaring_file.to_path_buf(),
                reason: format!(
                    "`{entry}` names a metapackage, which doesn't have any files to extend (listed \
                     without an install path in `{}`)",
                    installed_file.display()
                ),
            });
        }
        PackageLookup::NotInstalled(searched) => {
            return Err(Error::ExtendsPackageNotFound {
                entry: entry.to_string(),
                package: package.to_string(),
                base_dir: base_dir.to_path_buf(),
                searched,
            });
        }
    };

    tracing::debug!(
        "Resolved `extends` entry `{}` to the Composer package installed at {}.",
        entry,
        install_path.display()
    );

    Ok(if sub_path.is_empty() { install_path } else { install_path.join(sub_path) })
}

/// Split the part of an `extends` entry after [`COMPOSER_PREFIX`] into a package name and the
/// path inside the package.
///
/// Returns `None` unless the first two segments are valid in a Composer package name
/// (`vendor/name`). Letters of either case are accepted, because Composer compares package
/// names without regard to case.
fn split_composer_package_entry(entry: &str) -> Option<(&str, &str)> {
    fn is_name_segment(segment: &str) -> bool {
        segment.bytes().next().is_some_and(|byte| byte.is_ascii_alphanumeric())
            && segment.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
    }

    let mut segments = entry.splitn(3, '/');
    let (vendor, name) = (segments.next()?, segments.next()?);
    if !is_name_segment(vendor) || !is_name_segment(name) {
        return None;
    }

    let package_length = vendor.len() + 1 + name.len();

    Some((&entry[..package_length], entry[package_length..].trim_start_matches('/')))
}

/// Find where the Composer package `package` is installed, as seen from `base_dir`.
///
/// Walks up from `base_dir`. A directory whose `composer.json` has `package` as its name is
/// the package itself: Composer doesn't list the root package in `installed.json`. Otherwise
/// the `composer/installed.json` of the directory's vendor directory is read (see
/// [`vendor_directory_of`]). The first one with the package in it wins. The package's
/// `install-path` (relative to `<vendor>/composer`) is returned. `install-path` is used instead
/// of `<vendor>/<package>` because packages can be installed elsewhere by installer plugins,
/// and path repositories are symlinks. For an entry without `install-path` (Composer 1), the
/// path is `<vendor>/<package>`. Package names are compared without regard to case, as
/// Composer does.
///
/// An `installed.json` that can't be read or parsed is skipped with a warning. It can be part
/// of a project unrelated to the configuration.
///
/// `vendor_override` is the value of `COMPOSER_VENDOR_DIR`, passed in so tests don't have to
/// set the variable.
fn find_composer_package(package: &str, base_dir: &Path, vendor_override: Option<&Path>) -> PackageLookup {
    let is_package =
        |name: Option<&Value>| name.and_then(Value::as_str).is_some_and(|name| name.eq_ignore_ascii_case(package));
    let base_dir = std::path::absolute(base_dir).unwrap_or_else(|_| base_dir.to_path_buf());

    let mut searched = Vec::new();
    for directory in base_dir.ancestors() {
        let manifest = read_json_file(&directory.join("composer.json"));
        if is_package(manifest.as_ref().and_then(|manifest| manifest.get("name"))) {
            return PackageLookup::Installed(directory.to_path_buf());
        }

        let vendor_directory = vendor_directory_of(directory, manifest.as_ref(), vendor_override);
        let composer_directory = vendor_directory.join("composer");
        let installed_file = composer_directory.join("installed.json");
        let Some(installed) = read_json_file(&installed_file) else {
            continue;
        };

        // Composer 2 puts the list under `packages`. Composer 1 wrote a bare list.
        let packages = installed.get("packages").unwrap_or(&installed).as_array().map_or(&[][..], Vec::as_slice);
        let Some(found) = packages.iter().find(|candidate| is_package(candidate.get("name"))) else {
            searched.push(installed_file);
            continue;
        };

        return match found.get("install-path") {
            Some(Value::String(install_path)) => {
                // `install-path` is relative to `<vendor>/composer`, a plain directory created by
                // Composer, so a leading `../` is the vendor directory itself. Later `..` segments
                // are kept. The vendor directory can be a symbolic link, and a `..` past it has to
                // be resolved through the link.
                PackageLookup::Installed(match install_path.strip_prefix("../") {
                    Some(rest) => vendor_directory.join(rest),
                    None => composer_directory.join(install_path),
                })
            }
            Some(_) => PackageLookup::Metapackage(installed_file),
            // Composer installs a package in `<vendor>/<name>`, with the name as listed.
            None => PackageLookup::Installed(
                vendor_directory.join(found.get("name").and_then(Value::as_str).unwrap_or(package)),
            ),
        };
    }

    PackageLookup::NotInstalled(searched)
}

/// The JSON in `file`, or `None` when there isn't such a file.
///
/// A file that can't be read or parsed is skipped with a warning.
fn read_json_file(file: &Path) -> Option<Value> {
    let content = match std::fs::read_to_string(file) {
        Ok(content) => content,
        Err(error) => {
            if !matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) {
                tracing::warn!("Cannot read {}: {}.", file.display(), error);
            }

            return None;
        }
    };

    serde_json::from_str::<Value>(&content)
        .inspect_err(|error| tracing::warn!("Cannot parse {}: {}.", file.display(), error))
        .ok()
}

/// The vendor directory of a Composer project in `directory`, whose `composer.json` is
/// `manifest`.
///
/// For a directory with a `composer.json`, Composer takes `COMPOSER_VENDOR_DIR`, then
/// `config.vendor-dir`, and defaults to `vendor`. A directory without one is checked for
/// `vendor`, so a vendor directory copied without its manifest is still found. A relative
/// value is relative to `directory`.
fn vendor_directory_of(directory: &Path, manifest: Option<&Value>, vendor_override: Option<&Path>) -> PathBuf {
    let Some(manifest) = manifest else {
        return directory.join("vendor");
    };

    if let Some(vendor_override) = vendor_override {
        return directory.join(vendor_override);
    }

    match manifest.pointer("/config/vendor-dir").and_then(Value::as_str) {
        Some(vendor_dir) => directory.join(vendor_dir),
        None => directory.join("vendor"),
    }
}

#[cfg(test)]
mod tests {
    use std::env::temp_dir;
    use std::fs;

    use super::*;

    fn write_file(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn test_entries_split_into_package_and_path() {
        assert_eq!(split_composer_package_entry("acme/mago-config"), Some(("acme/mago-config", "")));
        assert_eq!(split_composer_package_entry("acme/mago-config/"), Some(("acme/mago-config", "")));
        assert_eq!(split_composer_package_entry("acme/mago-config/a/b.toml"), Some(("acme/mago-config", "a/b.toml")));
        assert_eq!(split_composer_package_entry("Acme/Config"), Some(("Acme/Config", "")));

        for entry in ["acme", "acme/", "./acme/mago-config", "/acme/mago-config", "acme/-config"] {
            assert_eq!(split_composer_package_entry(entry), None, "{entry}");
        }
    }

    #[test]
    fn test_vendor_directory_override() {
        let dir = temp_dir().join("composer-vendor-override");
        let _ = fs::remove_dir_all(&dir);

        write_file(&dir.join("composer.json"), "{\"config\": {\"vendor-dir\": \"libraries\"}}");
        write_file(
            &dir.join("deps/composer/installed.json"),
            "{\"packages\": [{\"name\": \"acme/mago-config\", \"install-path\": \"../acme/mago-config\"}]}",
        );

        let found = find_composer_package("acme/mago-config", &dir, Some(Path::new("deps")));
        assert_eq!(found, PackageLookup::Installed(dir.join("deps/acme/mago-config")));

        // Without the override, the vendor directory from `config.vendor-dir` doesn't exist.
        let missing = find_composer_package("acme/mago-config", &dir, None);
        assert_eq!(missing, PackageLookup::NotInstalled(Vec::new()));
    }
}
