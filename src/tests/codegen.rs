//! Snapshot tests of the sources generated from the WIT of a main component in
//! `tests/fixtures/proxy`, which compare them with `tests/snapshots/<mode>`, and from the P3
//! guest `tests/fixtures/p3/guest.wat`, compared with `tests/snapshots/p3/<mode>`.
//! `BLESS=1 cargo test` rewrites the snapshots. `make test` builds and runs generated sources.
use crate::Mode;
use crate::instrument::{InstrumentArgs, generate_sources};
use std::fs;
use std::path::{Path, PathBuf};

const FIXTURE: &str = "tests/fixtures/proxy";
const P3_GUEST: &str = "tests/fixtures/p3/guest.wat";
const SNAPSHOTS: &str = "tests/snapshots";
/// The generated files to compare, relative to the generation directory.
const OUTPUTS: &[&str] = &[
    "wit/component.wit",
    "wit/deps/conversion.wit",
    "record_imports/lib.rs",
    "record_exports/lib.rs",
];

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// Compares `actual` with the snapshot at `path`, or rewrites it with `BLESS` set.
fn check(path: &Path, actual: &str) -> Result<(), String> {
    if std::env::var_os("BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, actual).unwrap();
        return Ok(());
    }
    let Ok(expected) = fs::read_to_string(path) else {
        return Err(format!("{} is missing", path.display()));
    };
    if expected == actual {
        return Ok(());
    }
    let line = expected
        .lines()
        .zip(actual.lines())
        .position(|(e, a)| e != a)
        .unwrap_or_else(|| expected.lines().count().min(actual.lines().count()));
    Err(format!(
        "{} differs at line {}:\n  expected: {}\n  actual:   {}",
        path.display(),
        line + 1,
        expected.lines().nth(line).unwrap_or("<end of file>"),
        actual.lines().nth(line).unwrap_or("<end of file>"),
    ))
}

/// Generates the sources for `mode` into a new directory, of the P3 guest if `p3`.
fn generate(mode: &Mode, p3: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let wit = dir.path().join("wit");
    // The P3 guest goes through the rewriter, as the CLI's guests do. The fixture's WIT is a
    // guest the rewriter finds nothing to hook in.
    let mut sites = Vec::new();
    if p3 {
        let guest = wat::parse_file(P3_GUEST).unwrap();
        let hooked = abi_instrument::instrument(&guest).unwrap();
        let path = dir.path().join("guest.wasm");
        fs::write(&path, &hooked.component).unwrap();
        crate::wit_util::extract_wit(&path, &wit).unwrap();
        sites = hooked
            .sites
            .iter()
            .map(|s| (s.op.to_string(), s.instance, s.functions.clone()))
            .collect();
    } else {
        copy_dir(Path::new(FIXTURE), &wit);
    }
    let args = InstrumentArgs {
        wasm_file: PathBuf::new(),
        mode: mode.clone(),
        use_host_recorder: false,
        one_byte_page_size: false,
        fastly: false,
    };
    generate_sources(&args, dir.path(), &sites).unwrap();
    dir
}

fn snapshot(mode: Mode) {
    check_all(&mode, false, Path::new(SNAPSHOTS).join(mode.to_str()));
}

fn check_all(mode: &Mode, p3: bool, snapshots: PathBuf) {
    let dir = generate(mode, p3);
    let errors: Vec<_> = OUTPUTS
        .iter()
        .filter_map(|output| {
            let actual = fs::read_to_string(dir.path().join(output)).unwrap();
            let snapshot = snapshots.join(output);
            check(&snapshot, &actual).err()
        })
        .collect();
    assert!(
        errors.is_empty(),
        "{}\nIf the change is intended, run `BLESS=1 cargo test` and review the snapshots.",
        errors.join("\n")
    );
}

#[test]
fn record() {
    snapshot(Mode::Record);
}
#[test]
fn replay() {
    snapshot(Mode::Replay);
}
#[test]
fn fuzz() {
    snapshot(Mode::Fuzz);
}
#[test]
fn dialog() {
    snapshot(Mode::Dialog);
}
#[test]
fn p3_record() {
    check_all(&Mode::Record, true, Path::new(SNAPSHOTS).join("p3/record"));
}
#[test]
fn p3_replay() {
    check_all(&Mode::Replay, true, Path::new(SNAPSHOTS).join("p3/replay"));
}
