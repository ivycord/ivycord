//! Embeds what the loader installs: `IVYCORD_EMBED` names a folder holding
//! `ivycord.exe` (the launcher), `phoenix.dll` and `plugins/*.wasm`. Without
//! it the loader builds with nothing to install and says so.

use std::{
   env,
   fmt::Write as _,
   fs,
   path::{
      Path,
      PathBuf,
   },
};

fn main() {
   println!("cargo:rerun-if-env-changed=IVYCORD_EMBED");
   let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
   let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
   let mut version = String::new();
   if let Some(dir) = env::var_os("IVYCORD_EMBED").map(PathBuf::from) {
      println!("cargo:rerun-if-changed={}", dir.display());
      for name in ["ivycord.exe", "phoenix.dll"] {
         let path = dir.join(name);
         assert!(path.is_file(), "IVYCORD_EMBED has no {name}");
         push(&mut code, name, &path);
      }
      version = loader_version(&fs::read(dir.join("phoenix.dll")).expect("read phoenix.dll"));
      let plugins = dir.join("plugins");
      let mut names = fs::read_dir(&plugins)
         .into_iter()
         .flatten()
         .filter_map(Result::ok)
         .map(|entry| entry.path())
         .filter(|path| path.extension().is_some_and(|ext| ext == "wasm" || ext == "js"))
         .collect::<Vec<_>>();
      names.sort();
      for path in names {
         let name = format!("plugins/{}", path.file_name().unwrap().to_string_lossy());
         push(&mut code, &name, &path);
      }
   }
   code.push_str("];\n");
   let _ = writeln!(code, "pub const LOADER_VERSION: &str = {version:?};");
   fs::write(out.join("embedded.rs"), code).expect("write embedded.rs");
}

fn push(code: &mut String, name: &str, path: &Path) {
   let path = path.canonicalize().expect("canonicalize an embedded file");
   let _ = writeln!(code, "   ({name:?}, include_bytes!({:?})),", path.display().to_string());
}

/// The `phoenix-version:<version>;` marker the runtime bakes into the loader.
fn loader_version(dll: &[u8]) -> String {
   // The first marker followed by `[\w.-]+;`, as bundle-plugins.ts reads it.
   let marker = b"phoenix-version:";
   dll.windows(marker.len())
      .enumerate()
      .filter(|(_, window)| *window == marker)
      .find_map(|(at, _)| {
         let rest = &dll[at + marker.len()..];
         let end = rest.iter().take(64).position(|&byte| byte == b';')?;
         let version = &rest[..end];
         (!version.is_empty()
            && version
               .iter()
               .all(|&byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-')))
         .then(|| String::from_utf8_lossy(version).into_owned())
      })
      .unwrap_or_default()
}
