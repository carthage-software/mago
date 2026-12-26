use std::fs;
use std::io;
use std::path::Path;

use mago_prelude::Prelude;

const PRELUDE_FRAMES: usize = 4;

pub fn main() -> io::Result<()> {
    println!("cargo:rustc-env=TARGET={}", std::env::var("TARGET").unwrap());
    println!("cargo:rerun-if-changed=crates/prelude/assets");
    println!("cargo:rerun-if-changed=src/config/schemas.json");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=CARGO_ENCODED_RUSTFLAGS");
    println!("cargo:rustc-check-cfg=cfg(mago_instrumented)");

    let rustflags = std::env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    if rustflags.split('\x1f').any(|flag| {
        let flag = flag.strip_prefix("-C").or_else(|| flag.strip_prefix("--codegen=")).unwrap_or(flag);
        let name = flag.split('=').next().unwrap_or_default();

        matches!(name, "profile-generate" | "instrument-coverage")
    }) {
        println!("cargo:rustc-cfg=mago_instrumented");
    }

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR environment variable not set");
    let out_dir = Path::new(&out_dir);

    let schemas = fs::read("src/config/schemas.json")?;
    fs::write(out_dir.join("schemas.zst"), zstd::bulk::compress(&schemas, 19)?)?;

    let prelude = std::thread::Builder::new()
        .stack_size(36 * 1024 * 1024)
        .name("prelude_builder".into())
        .spawn(Prelude::build)?
        .join()
        .expect("Failed to join prelude thread");

    let encoded = prelude.encode().expect("Failed to encode the prelude");
    let chunks: Vec<&[u8]> = encoded.chunks(encoded.len().div_ceil(PRELUDE_FRAMES)).collect();
    let compressed: Vec<io::Result<Vec<u8>>> = std::thread::scope(|scope| {
        let handles: Vec<_> = chunks.iter().map(|chunk| scope.spawn(|| zstd::bulk::compress(chunk, 19))).collect();
        handles.into_iter().map(|handle| handle.join().expect("Failed to join compression thread")).collect()
    });

    let mut stream = Vec::new();
    let mut frames = Vec::with_capacity(chunks.len());
    for (chunk, frame) in chunks.iter().zip(compressed) {
        let frame = frame?;
        frames.push(format!("({}, {})", frame.len(), chunk.len()));
        stream.extend(frame);
    }
    fs::write(out_dir.join("prelude.zst"), stream)?;
    fs::write(
        out_dir.join("prelude_frames.rs"),
        format!("const FRAMES: [(usize, usize); {}] = [{}];\n", frames.len(), frames.join(", ")),
    )?;

    let plain =
        bincode::serde::encode_to_vec(&prelude, bincode::config::standard()).expect("Failed to encode the prelude");
    fs::write(out_dir.join("prelude.bin"), plain)?;
    fs::write(out_dir.join("builtin_symbols.rs"), builtin_symbols(&prelude))?;

    Ok(())
}

/// Sorted tables of the prelude's symbol names, keyed as the codebase keys them.
fn builtin_symbols(prelude: &Prelude) -> String {
    let metadata = &prelude.metadata;
    let class_like = |name| {
        metadata.class_likes.get(name).or_else(|| metadata.class_likes.get(metadata.class_like_aliases.get(name)?))
    };
    let class_like_names = || metadata.class_likes.keys().chain(metadata.class_like_aliases.keys());

    let class_likes = class_like_names()
        .filter(|name| class_like(*name).is_some_and(|class| class.flags.is_built_in()))
        .map(|name| name.as_bytes());
    let functions = metadata
        .function_likes
        .iter()
        .filter(|((scope, _), function)| scope.is_empty() && function.flags.is_built_in())
        .map(|((_, name), _)| name.as_bytes());
    let constants =
        metadata.constants.iter().filter(|(_, constant)| constant.flags.is_built_in()).map(|(name, _)| name.as_bytes());
    let classes = |is_final| {
        class_like_names().filter(move |name| {
            class_like(*name).is_some_and(|class| class.kind.is_class() && class.flags.is_final() == is_final)
        })
    };

    let mut source = String::new();
    table(&mut source, "BUILTIN_CLASS_LIKES", class_likes);
    table(&mut source, "BUILTIN_FUNCTIONS", functions);
    table(&mut source, "BUILTIN_CONSTANTS", constants);
    table(&mut source, "FINAL_CLASSES", classes(true).map(|name| name.as_bytes()));
    table(&mut source, "OPEN_CLASSES", classes(false).map(|name| name.as_bytes()));
    source
}

fn table<'name>(source: &mut String, name: &str, names: impl Iterator<Item = &'name [u8]>) {
    let mut names: Vec<_> = names.collect();
    names.sort_unstable();
    names.dedup();

    let mut end = 0;
    let ends: Vec<usize> = names
        .iter()
        .map(|name| {
            end += name.len();
            end
        })
        .collect();
    let bytes = names.concat().escape_ascii().to_string();
    source.push_str(&format!("static {name}: Names = Names {{ bytes: b\"{bytes}\", ends: &{ends:?} }};\n"));
}
