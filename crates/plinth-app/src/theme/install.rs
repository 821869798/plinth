//! 将本地主题包与随应用提供的主题示例安装到本机目录。

#![allow(
    clippy::disallowed_methods,
    reason = "theme installation only operates on local packages"
)]

use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) struct Example {
    pub id: &'static str,
    pub name: &'static str,
    manifest: &'static str,
    cover: &'static [u8],
}

pub(crate) const EXAMPLES: [Example; 2] = [
    Example {
        id: "plinth.han",
        name: "Han",
        manifest: include_str!("../../../../examples/themes/plinth.han/theme.toml"),
        cover: include_bytes!("../../../../examples/themes/plinth.han/cover.webp"),
    },
    Example {
        id: "plinth.ash",
        name: "Ash",
        manifest: include_str!("../../../../examples/themes/plinth.ash/theme.toml"),
        cover: include_bytes!("../../../../examples/themes/plinth.ash/cover.webp"),
    },
];

pub(crate) fn local(path: &Path, root: &Path) -> Result<String, String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let source = if metadata.is_dir() {
        path
    } else if metadata.is_file() && path.file_name().is_some_and(|name| name == "theme.toml") {
        path.parent()
            .ok_or_else(|| "theme.toml has no package directory".to_owned())?
    } else {
        return Err("Select a theme.toml file or its package folder.".to_owned());
    };
    let (theme, report) = plinth_theme::load_dir(source);
    let id = theme.ok_or_else(|| report.errors.join("\n"))?.meta.id;
    let mut budget = 20 * 1024 * 1024;
    install(root, &id, |destination| {
        copy_package(source, destination, &mut budget)
    })?;
    Ok(id)
}

pub(crate) fn example(example: &Example, root: &Path) -> Result<String, String> {
    install(root, example.id, |destination| {
        fs::write(destination.join("theme.toml"), example.manifest)?;
        fs::write(destination.join("cover.webp"), example.cover)
    })?;
    Ok(example.id.to_owned())
}

fn install(
    root: &Path,
    id: &str,
    write: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<(), String> {
    use std::io::ErrorKind;

    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let destination = root.join(id);
    match fs::symlink_metadata(&destination) {
        Ok(_) => return Err(format!("{id} already exists.")),
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temporary = loop {
        let index = NEXT.fetch_add(1, Ordering::Relaxed);
        let candidate = root.join(format!(".install-{}-{index}", std::process::id()));
        match fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    };
    let staged = temporary.join(id);
    let result = (|| {
        fs::create_dir(&staged).map_err(|e| e.to_string())?;
        write(&staged).map_err(|e| e.to_string())?;
        let (_, diagnostics) = plinth_theme::load_dir(&staged);
        if !diagnostics.passed() {
            return Err(diagnostics.errors.join("\n"));
        }
        match fs::symlink_metadata(&destination) {
            Ok(_) => return Err(format!("{id} already exists.")),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        fs::rename(staged, destination).map_err(|e| e.to_string())
    })();
    let _ = fs::remove_dir_all(temporary);
    result
}

fn copy_package(source: &Path, destination: &Path, remaining: &mut u64) -> std::io::Result<()> {
    let invalid = || {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid theme package entry",
        )
    };
    if !fs::symlink_metadata(source)?.is_dir() {
        return Err(invalid());
    }
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let to = destination.join(entry.file_name());
        if kind.is_dir() {
            fs::create_dir(&to)?;
            copy_package(&entry.path(), &to, remaining)?;
        } else if kind.is_file() {
            let file = fs::File::open(entry.path())?;
            let mut output = fs::File::create(to)?;
            let copied = std::io::copy(&mut file.take(*remaining + 1), &mut output)?;
            *remaining = remaining.checked_sub(copied).ok_or_else(invalid)?;
            output.flush()?;
        } else {
            return Err(invalid());
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn bundled_and_file_installations_validate_and_refuse_existing_ids() {
    let root = std::env::temp_dir().join(format!("plinth-theme-install-{}", std::process::id()));
    let source = root.join("source");
    let target = root.join("target");
    let id = example(&EXAMPLES[0], &source).unwrap();
    let manifest = source.join(&id).join("theme.toml");
    assert_eq!(local(&manifest, &target).unwrap(), id);
    assert!(plinth_theme::load_dir(&target.join(&id)).1.passed());
    assert!(local(&manifest, &target).is_err());
    assert!(
        fs::read_dir(&target)
            .unwrap()
            .all(|entry| entry.unwrap().file_name() == id.as_str())
    );
    fs::remove_dir_all(root).unwrap();
}
