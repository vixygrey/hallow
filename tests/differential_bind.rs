//! The differential harness for binding (#134): Python's `Setup.apply()` and
//! Rust's `Binding::bind()` side by side, each in an identical world at the
//! same path, with the same synthetic catalog, the same fixture downloads,
//! and the same fake `sudo`, `pacman`, `flatpak`, `pnpm`, `uv`, `git`, `bat`,
//! and `llama-cli`. The fakes keep state, so installs confirm, and record
//! every call. The two sides must agree on exit code, stdout, stderr, the
//! calls in order, and every file under the world's root.
//!
//! Both rites refuse to bind anywhere but Ryoku, which a test can't fake for
//! Python's `main()` (it reads `/etc/os-release` and `/usr/bin/ryoku`). So
//! Python runs `Setup.apply()` from a small driver, and Rust runs the same
//! step in-process; the gate in front of it is tested on its own.
//!
//! Differences the port decided on, normalized here and nowhere else:
//! - each backup directory is a random hex name, shown as `<backup of X>`
//!   for the file X it holds;
//! - `vulkan-verified` is 0600 in Rust, where Python's `touch()` left 0644
//!   (#132).
//!
//! Set `HALLOW_HARNESS_TRACE=1` to print what Python printed for each case.
//!
//! The harness is deleted with the Python runtime (#139).

use flate2::Compression;
use flate2::write::GzEncoder;
use hallow::bind::Binding;
use hallow::catalog::{Catalog, Entry};
use hallow::cli::Intent;
use hallow::env::Env;
use hallow::fetch::FixtureFetcher;
use hallow::files::{self, Files, digest};
use hallow::runner::ProcessRunner;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn write(path: &Path, data: &[u8], mode: u32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A tar member: a file (with mode), a directory, or a symlink.
enum Member<'a> {
    File(&'a str, &'a [u8], u32),
    Directory(&'a str),
    Symlink(&'a str, &'a str),
}

fn tar(members: &[Member]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for member in members {
        let mut header = tar::Header::new_gnu();
        header.set_mtime(0);
        match member {
            Member::File(name, data, mode) => {
                header.set_size(data.len() as u64);
                header.set_mode(*mode);
                builder.append_data(&mut header, name, *data).unwrap();
            }
            Member::Directory(name) => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_size(0);
                header.set_mode(0o755);
                builder.append_data(&mut header, name, &[][..]).unwrap();
            }
            Member::Symlink(name, target) => {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_size(0);
                header.set_mode(0o777);
                builder.append_link(&mut header, name, target).unwrap();
            }
        }
    }
    builder.into_inner().unwrap()
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// An `ar` container holding `data.tar.gz`, as a Debian package does.
fn deb(data: &[u8]) -> Vec<u8> {
    let mut bytes = b"!<arch>\n".to_vec();
    for (name, member) in [
        (&b"debian-binary"[..], &b"2.0\n"[..]),
        (b"data.tar.gz", data),
    ] {
        let field = |value: &[u8], width: usize| {
            let mut value = value.to_vec();
            value.resize(width, b' ');
            value
        };
        bytes.extend(field(name, 16));
        bytes.extend(field(b"0", 12));
        bytes.extend(field(b"0", 6));
        bytes.extend(field(b"0", 6));
        bytes.extend(field(b"100644", 8));
        bytes.extend(field(member.len().to_string().as_bytes(), 10));
        bytes.extend(b"`\n");
        bytes.extend(member);
        if member.len() % 2 == 1 {
            bytes.push(b'\n');
        }
    }
    bytes
}

/// The artifacts the fixture fetcher serves, by URL.
fn fixtures() -> BTreeMap<String, Vec<u8>> {
    let tool = gzip(&tar(&[
        Member::Directory("tool-1.0"),
        Member::File("tool-1.0/bin/tool", b"#!/bin/sh\necho tool\n", 0o755),
        Member::File("tool-1.0/lib/libtool.so.1", b"library\n", 0o644),
        Member::Symlink("tool-1.0/lib/libtool.so", "libtool.so.1"),
    ]));
    let debtool = deb(&gzip(&tar(&[Member::File(
        "./usr/bin/debtool",
        b"#!/bin/sh\necho deb\n",
        0o755,
    )])));
    [
        ("tool.tar.gz", tool),
        ("rawtool", b"#!/bin/sh\necho raw\n".to_vec()),
        ("debtool.deb", debtool),
        ("tampered", b"not what was pinned".to_vec()),
    ]
    .into_iter()
    .map(|(name, data)| (format!("https://fixtures.invalid/{name}"), data))
    .collect()
}

/// An archive entry for the fixture at `name`, pinned to `pinned`'s digest.
fn archive(id: &str, version: &str, name: &str, pinned: &[u8], extra: Value) -> Value {
    let artifact =
        json!({"url": format!("https://fixtures.invalid/{name}"), "sha256": digest(pinned)});
    let mut fields = json!({
        "id": id, "name": id, "method": "archive", "package": id, "version": version,
        "source": format!("https://example.invalid/{id}"), "notes": "", "third_party": true,
    });
    let object = fields.as_object_mut().unwrap();
    for (key, value) in extra.as_object().unwrap() {
        object.insert(key.clone(), value.clone());
    }
    let mut artifacts = serde_json::Map::new();
    for architecture in ["x86_64", "aarch64"] {
        let mut artifact = artifact.clone();
        if let Some(format) = extra.get("format") {
            artifact["format"] = format.clone();
            object.remove("format");
        }
        if let Some(filename) = extra.get("filename") {
            artifact["filename"] = filename.clone();
            object.remove("filename");
        }
        artifacts.insert(architecture.to_string(), artifact);
    }
    object.insert("artifacts".into(), Value::Object(artifacts));
    fields
}

fn package(id: &str, method: &str, package: &str, extra: Value) -> Value {
    let mut fields = json!({
        "id": id, "name": id, "method": method, "package": package,
        "source": format!("https://example.invalid/{id}"), "notes": "",
        "third_party": method != "pacman",
    });
    let object = fields.as_object_mut().unwrap();
    for (key, value) in extra.as_object().unwrap() {
        object.insert(key.clone(), value.clone());
    }
    fields
}

/// The synthetic grimoire: one entry for every install path a binding takes.
fn entries() -> Vec<Value> {
    let fixtures = fixtures();
    let pinned = |name: &str| fixtures[&format!("https://fixtures.invalid/{name}")].clone();
    vec![
        package("ncdu", "pacman", "ncdu", json!({})),
        package("delta", "pacman", "git-delta", json!({})),
        package("bat", "pacman", "bat", json!({})),
        package(
            "llama-cpp-vulkan",
            "pacman",
            "llama-cpp",
            json!({"runtime_libs": ["vulkan-radeon"]}),
        ),
        package("obsidian", "flatpak", "md.obsidian.Obsidian", json!({})),
        package(
            "prettier",
            "pnpm",
            "prettier",
            json!({"version": "3.0.0", "command": "prettier"}),
        ),
        package(
            "posting",
            "uv",
            "posting",
            json!({"version": "2.0.0", "python": "3.13"}),
        ),
        archive(
            "tool",
            "1.0",
            "tool.tar.gz",
            &pinned("tool.tar.gz"),
            json!({
                "commands": {"tool": "tool-1.0/bin/tool", "tool-alias": "bin/tool-alias"},
                "copies": {"bin/tool-alias": "tool-1.0/bin/tool"},
            }),
        ),
        archive(
            "rawtool",
            "2",
            "rawtool",
            &pinned("rawtool"),
            json!({"format": "raw", "filename": "bin/rawtool", "commands": {"rawtool": "bin/rawtool"}}),
        ),
        archive(
            "debtool",
            "3",
            "debtool.deb",
            &pinned("debtool.deb"),
            json!({"format": "deb", "commands": {"debtool": "usr/bin/debtool"}}),
        ),
        archive(
            "tampered",
            "1",
            "tampered",
            b"the pinned bytes",
            json!({"format": "raw", "filename": "bin/tampered", "commands": {"tampered": "bin/tampered"}}),
        ),
        package("broken", "pacman", "broken", json!({})),
    ]
}

/// Fake tools: each logs `name args` to `calls`, keeps state under `state/`,
/// and prints nothing a binding doesn't read.
fn tools(root: &Path) -> Vec<(&'static str, String)> {
    let calls = root.join("calls").display().to_string();
    let state = root.join("state").display().to_string();
    let head = |name: &str| {
        format!("#!/bin/sh\nprintf '%s\\n' \"{name} $*\" >> '{calls}'\nSTATE='{state}'\n")
    };
    let tool = |name: &'static str, body: &str| {
        // Every tool but sudo uses the system's utilities after logging.
        let path = if name == "sudo" {
            ""
        } else {
            "PATH=/usr/bin:/bin\n"
        };
        (name, format!("{}{path}{body}\n", head(name)))
    };
    vec![
        tool("sudo", "exec \"$@\""),
        tool(
            "pacman",
            r#"case "$1" in
  -Qq) cat "$STATE/pacman" ;;
  -S) [ "$3" = broken ] && exit 1; echo "$3" >> "$STATE/pacman" ;;
  *) exit 2 ;;
esac"#,
        ),
        tool(
            "flatpak",
            r#"case "$1" in
  remote-add) ;;
  install) app="$HOME/.local/share/flatpak/app/$6/current/active"; mkdir -p "$app"; : > "$app/metadata" ;;
  *) exit 2 ;;
esac"#,
        ),
        tool(
            "pnpm",
            r#"case "$1" in
  list) if [ -f "$STATE/pnpm" ]; then printf '[{"name": "global", "dependencies": {"prettier": {"version": "%s"}}}]\n' "$(cat "$STATE/pnpm")"; else echo '[]'; fi ;;
  add) printf '%s' "${3#prettier@}" > "$STATE/pnpm"; mkdir -p "$PNPM_HOME/bin"; printf '#!/bin/sh\necho prettier\n' > "$PNPM_HOME/bin/prettier"; chmod 755 "$PNPM_HOME/bin/prettier" ;;
  *) exit 2 ;;
esac"#,
        ),
        tool(
            "uv",
            r#"case "$2" in
  list) cat "$STATE/uv" ;;
  install) for last; do :; done; echo "${last%%==*} v${last#*==}" >> "$STATE/uv" ;;
  *) exit 2 ;;
esac"#,
        ),
        tool(
            "git",
            r#"[ "$1 $2" = "config --global" ] || exit 2
if [ "$3" = --get ]; then cat "$STATE/git-$4" 2>/dev/null || exit 1; else printf '%s\n' "$4" > "$STATE/git-$3"; fi"#,
        ),
        tool("bat", "[ \"$1 $2\" = 'cache --build' ] || exit 2"),
        tool(
            "llama-cli",
            "printf 'Available devices:\\n  Vulkan0: Fake GPU (RADV)\\n'",
        ),
    ]
}

/// The Python side: `Setup.apply()` for the given selection, with urllib
/// answering from the fixtures, and `main()`'s error handling.
const DRIVER: &str = r#"
import io, json, subprocess, sys
from types import SimpleNamespace
from unittest.mock import patch
config = json.loads(sys.argv[2])
sys.path.insert(0, sys.argv[1])
import archives, setup
from safe_files import SafetyError

class Response(io.BytesIO):
    def __init__(self, url, data):
        super().__init__(data)
        self.url = url
        self.headers = {"Content-Length": str(len(data))}

def urlopen(request, timeout):
    url = request.full_url
    with open(config["fixtures"][url], "rb") as stream:
        return Response(url, stream.read())

app = setup.Setup(SimpleNamespace(
    replace=config["replace"], trust=config["trust"], profile=[],
    apps_only=config["apps_only"], quiet=False, fixed_theme=False, apply=True,
))
app.selected = config["entries"]
try:
    with patch.object(archives.urllib.request, "urlopen", urlopen):
        app.apply()
except (SafetyError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
    sys.stdout.flush()
    print(f"ERROR: {error}", file=sys.stderr)
    sys.exit(2)
sys.exit(3 if app.preserved else 0)
"#;

/// One binding to compare: what is selected and approved.
#[derive(Clone, Debug)]
struct Case {
    name: &'static str,
    ids: Vec<&'static str>,
    apps_only: bool,
    replace: Vec<&'static str>,
    trust: Vec<&'static str>,
}

/// A world: `home`, `bin` with the fakes, `state`, and the `calls` log.
struct World {
    root: PathBuf,
    home: PathBuf,
    bin: PathBuf,
}

impl World {
    fn new(root: &Path) -> Self {
        if root.exists() {
            std::fs::remove_dir_all(root).unwrap();
        }
        let (home, bin) = (root.join("home"), root.join("bin"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(root.join("state")).unwrap();
        for state in ["pacman", "uv"] {
            write(&root.join("state").join(state), b"", 0o644);
        }
        for (name, script) in tools(root) {
            write(&bin.join(name), script.as_bytes(), 0o755);
        }
        World {
            root: root.to_path_buf(),
            home,
            bin,
        }
    }

    /// Every path under root except `bin`, with its kind, mode, and bytes.
    fn snapshot(&self) -> BTreeMap<String, String> {
        let mut entries = BTreeMap::new();
        let mut stack = vec![self.root.clone()];
        while let Some(directory) = stack.pop() {
            for item in std::fs::read_dir(&directory).unwrap() {
                let path = item.unwrap().path();
                if path == self.bin {
                    continue;
                }
                let metadata = std::fs::symlink_metadata(&path).unwrap();
                let mut mode = metadata.permissions().mode() & 0o7777;
                if path.ends_with(".local/state/hallow/vulkan-verified") {
                    mode = 0o600;
                }
                let value = if metadata.file_type().is_symlink() {
                    format!("link -> {}", std::fs::read_link(&path).unwrap().display())
                } else if metadata.is_dir() {
                    stack.push(path.clone());
                    format!("dir {mode:o}")
                } else {
                    let data = std::fs::read(&path).unwrap();
                    format!("file {mode:o} {}", String::from_utf8_lossy(&data))
                };
                let name = path.strip_prefix(&self.root).unwrap().display().to_string();
                entries.insert(self.normalize(&name), self.normalize(&value));
            }
        }
        entries
    }

    /// Each random backup directory, and a stable label: what it backs up.
    fn backup_labels(&self) -> Vec<(String, String)> {
        let backups = self.home.join(".local/state/hallow/backups");
        let Ok(directories) = std::fs::read_dir(&backups) else {
            return Vec::new();
        };
        directories
            .map(|item| {
                let directory = item.unwrap().path();
                let mut path = directory.clone();
                while path.is_dir() {
                    let mut inside: Vec<PathBuf> = std::fs::read_dir(&path)
                        .unwrap()
                        .map(|item| item.unwrap().path())
                        .collect();
                    inside.sort();
                    path = inside.remove(0);
                }
                let what = path.strip_prefix(&directory).unwrap().display().to_string();
                let name = directory
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                (name, format!("<backup of {what}>"))
            })
            .collect()
    }

    /// The root as `<root>`, and each random backup directory by its label.
    fn normalize(&self, text: &str) -> String {
        let mut text = text.replace(self.root.to_str().unwrap(), "<root>");
        for (name, label) in self.backup_labels() {
            text = text.replace(&name, &label);
        }
        text
    }
}

/// How one side's binding ended.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    code: i32,
    stdout: String,
    stderr: String,
    files: BTreeMap<String, String>,
}

struct Harness {
    catalog: Catalog,
    entries: Vec<Value>,
    fixtures: BTreeMap<String, Vec<u8>>,
    fixture_files: BTreeMap<String, String>,
    architecture: String,
    python: PathBuf,
    _parent: tempfile::TempDir,
    root: PathBuf,
}

impl Harness {
    fn new() -> Self {
        let entries = entries();
        let catalog_bytes = serde_json::to_vec(&entries).unwrap();
        let catalog = Catalog::from_sources(
            &[("catalog/differential.json", &catalog_bytes)],
            br#"{"terminal": ["ncdu"]}"#,
        )
        .unwrap();
        let parent = tempfile::tempdir().unwrap();
        let base = parent.path().canonicalize().unwrap();
        let fixtures = fixtures();
        let mut fixture_files = BTreeMap::new();
        for (index, (url, data)) in fixtures.iter().enumerate() {
            let path = base.join(format!("fixtures/{index}"));
            write(&path, data, 0o600);
            fixture_files.insert(url.clone(), path.display().to_string());
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        Harness {
            catalog,
            entries,
            fixtures,
            fixture_files,
            architecture: Env::from_process().machine,
            python: hallow::env::which("python3", &path).expect("python3 is needed"),
            root: base.join("world"),
            _parent: parent,
        }
    }

    fn selected(&self, case: &Case) -> Vec<&Entry> {
        case.ids
            .iter()
            .map(|id| self.catalog.entry(id).unwrap())
            .collect()
    }

    fn python(&self, world: &World, case: &Case) -> Outcome {
        let selected: Vec<&Value> = case
            .ids
            .iter()
            .map(|id| {
                self.entries
                    .iter()
                    .find(|entry| entry["id"] == *id)
                    .unwrap()
            })
            .collect();
        let config = json!({
            "entries": selected,
            "fixtures": self.fixture_files,
            "replace": case.replace,
            "trust": case.trust,
            "apps_only": case.apps_only,
        });
        let output = Command::new(&self.python)
            .args(["-B", "-c", DRIVER, ROOT, &config.to_string()])
            .env_clear()
            .env("HOME", &world.home)
            .env("PATH", &world.bin)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .current_dir(&world.root)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        Outcome {
            code: output.status.code().unwrap_or(-1),
            stdout: world.normalize(&String::from_utf8_lossy(&output.stdout)),
            stderr: world.normalize(&String::from_utf8_lossy(&output.stderr)),
            files: world.snapshot(),
        }
    }

    fn rust(&self, world: &World, case: &Case) -> Outcome {
        let vars = [
            (OsString::from("HOME"), world.home.clone().into_os_string()),
            (OsString::from("PATH"), world.bin.clone().into_os_string()),
        ]
        .into_iter()
        .collect();
        let env = Env {
            home: world.home.clone(),
            cwd: world.root.clone(),
            vars,
            euid: 1000,
            os_release: Ok("ID=cachyos\n".to_string()),
            ryoku_installed: true,
            platform: "linux".to_string(),
            machine: self.architecture.clone(),
        };
        let files = Files::new(&world.home, &case.replace).unwrap();
        let command_vars = env.command_vars(files.home());
        let intent = Intent {
            apps_only: case.apps_only,
            replace: case.replace.iter().map(|path| path.to_string()).collect(),
            trust: case
                .trust
                .iter()
                .map(|id| id.to_string())
                .collect::<BTreeSet<_>>(),
            ..Intent::default()
        };
        let binding = Binding {
            env: &env,
            files: &files,
            vars: &command_vars,
            intent: &intent,
            selected: self.selected(case),
            quiet: false,
            color: false,
        };
        let mut fetcher = FixtureFetcher::new();
        for (url, data) in &self.fixtures {
            fetcher.serve(url, data);
        }
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = match binding.bind(&mut ProcessRunner, &mut fetcher, &mut out, &mut err) {
            Ok(preserved) if preserved.is_empty() => 0,
            Ok(_) => 3,
            Err(files::Error::Interrupted) => 130,
            Err(error) => {
                writeln!(err, "ERROR: {error}").unwrap();
                2
            }
        };
        Outcome {
            code,
            stdout: world.normalize(&String::from_utf8_lossy(&out)),
            stderr: world.normalize(&String::from_utf8_lossy(&err)),
            files: world.snapshot(),
        }
    }

    /// A world at the shared root, prepared by `seed` (which may bind).
    fn world(&self, seed: &dyn Fn(&Harness, &World)) -> World {
        let world = World::new(&self.root);
        seed(self, &world);
        // Seeding calls are not part of what is compared.
        let _ = std::fs::remove_file(world.root.join("calls"));
        world
    }
}

/// Every entry that installs cleanly.
const CLEAN: [&str; 10] = [
    "ncdu",
    "delta",
    "bat",
    "llama-cpp-vulkan",
    "obsidian",
    "prettier",
    "posting",
    "tool",
    "rawtool",
    "debtool",
];
const STRANGERS: [&str; 6] = [
    "obsidian", "prettier", "posting", "tool", "rawtool", "debtool",
];

fn case(name: &'static str, ids: &[&'static str]) -> Case {
    Case {
        name,
        ids: ids.to_vec(),
        apps_only: false,
        replace: Vec::new(),
        trust: STRANGERS.to_vec(),
    }
}

/// Bind everything cleanly with Python, as a machine set up before the port.
fn bound_by_python(harness: &Harness, world: &World) {
    let outcome = harness.python(world, &case("seed", &CLEAN));
    assert_eq!(outcome.code, 0, "seeding failed: {}", outcome.stderr);
}

/// Seed with Python, then make the home lived-in: an edited sigil approved
/// for replacement, a symlinked one, and a version 0 receipt to migrate.
fn lived_in(harness: &Harness, world: &World) {
    bound_by_python(harness, world);
    write(&world.home.join(".zshrc"), b"# my own shell\n", 0o644);
    let starship = world.home.join(".config/hallow/starship.toml");
    std::fs::remove_file(&starship).unwrap();
    let elsewhere = world.root.join("elsewhere.toml");
    write(&elsewhere, b"# mine\n", 0o644);
    std::os::unix::fs::symlink(&elsewhere, &starship).unwrap();
    let receipt_path = world.home.join(".local/state/hallow/receipts/rawtool.json");
    let mut receipt: Value =
        serde_json::from_slice(&std::fs::read(&receipt_path).unwrap()).unwrap();
    let object = receipt.as_object_mut().unwrap();
    object.remove("spec_version");
    let rawtool = harness.catalog.entry("rawtool").unwrap();
    object.insert("spec".into(), json!(hallow::archives::legacy_spec(rawtool)));
    write(&receipt_path, receipt.to_string().as_bytes(), 0o600);
}

/// A launcher path someone else already uses.
fn launcher_taken(harness: &Harness, world: &World) {
    let _ = harness;
    write(
        &world.home.join(".local/bin/rawtool"),
        b"#!/bin/sh\necho mine\n",
        0o755,
    );
}

#[test]
fn python_and_rust_bind_alike() {
    let harness = Harness::new();
    let nothing = |_: &Harness, _: &World| {};
    type Seed = fn(&Harness, &World);
    let cases: Vec<(Case, Seed)> = vec![
        (case("fresh", &CLEAN), nothing),
        (
            Case {
                apps_only: true,
                ..case("apps only", &CLEAN)
            },
            nothing,
        ),
        (case("rebind a Python home", &CLEAN), bound_by_python),
        (
            Case {
                replace: vec![".zshrc", ".config/hallow/starship.toml"],
                ..case("lived-in home", &CLEAN)
            },
            lived_in,
        ),
        (
            case("a failing install", &["ncdu", "broken", "bat"]),
            nothing,
        ),
        (
            Case {
                trust: vec!["tool", "tampered"],
                ..case("a tampered download", &["tool", "tampered"])
            },
            nothing,
        ),
        (
            Case {
                trust: vec!["tool"],
                ..case("an uninvited stranger", &["tool", "rawtool"])
            },
            nothing,
        ),
        (case("a taken launcher", &["rawtool"]), launcher_taken),
    ];
    let mut differences = Vec::new();
    let mut seen = String::new();
    for (case, seed) in &cases {
        let world = harness.world(seed);
        let before = world.snapshot();
        let expected = harness.python(&world, case);
        let world = harness.world(seed);
        assert_eq!(before, world.snapshot(), "{}: identical worlds", case.name);
        let actual = harness.rust(&world, case);
        if std::env::var_os("HALLOW_HARNESS_TRACE").is_some() {
            eprintln!("== {}\n{}{}", case.name, expected.stdout, expected.stderr);
        }
        seen.push_str(&expected.stdout);
        seen.push_str(&expected.stderr);
        if expected != actual {
            let mut report = format!("{}: exit {} vs {}", case.name, expected.code, actual.code);
            if expected.stdout != actual.stdout {
                report.push_str(&format!(
                    "\n  stdout python: {:?}\n  stdout rust:   {:?}",
                    expected.stdout, actual.stdout
                ));
            }
            if expected.stderr != actual.stderr {
                report.push_str(&format!(
                    "\n  stderr python: {:?}\n  stderr rust:   {:?}",
                    expected.stderr, actual.stderr
                ));
            }
            let names: BTreeSet<&String> =
                expected.files.keys().chain(actual.files.keys()).collect();
            for name in names {
                let (python, rust) = (expected.files.get(name), actual.files.get(name));
                if python != rust {
                    report.push_str(&format!(
                        "\n  {name}\n    python: {python:?}\n    rust:   {rust:?}"
                    ));
                }
            }
            differences.push(report);
        }
        if case.name == "rebind a Python home" {
            let mut after = actual.files.clone();
            after.remove("calls");
            let mut seeded = before.clone();
            seeded.remove("calls");
            if after != seeded {
                differences.push("rebind: Rust changed a home Python set up".to_string());
            }
        }
    }
    let missing: Vec<&str> = [
        "+ sudo pacman -S --needed ncdu",
        "+ sudo pacman -S --needed vulkan-radeon",
        "+ flatpak remote-add --user --if-not-exists flathub",
        "+ flatpak install --user --noninteractive --assumeyes flathub md.obsidian.Obsidian",
        "+ pnpm add --global prettier@3.0.0",
        "+ uv tool install --python 3.13 posting==2.0.0",
        "+ git config --global core.pager delta",
        "+ bat cache --build",
        "Vulkan0: Fake GPU",
        "CONFIRMED tool",
        "CONFIRMED debtool",
        "DOWNLOAD tool: ",
        "CREATE .zshrc",
        "INSTALLED rawtool",
        "PLAN receipt-migrate: {",
        "BACKUP .zshrc -> ",
        "REPLACE .zshrc",
        "PROTECTED .config/hallow/starship.toml",
        "old wards stand unbroken",
        "The rite is sealed.",
        "Command failed with exit 1",
        "Artifact SHA256 mismatch",
        "The omens changed since the scrying",
        "command path .local/bin/rawtool conflicts",
    ]
    .into_iter()
    .filter(|marker| !seen.contains(marker))
    .collect();
    assert!(
        differences.is_empty(),
        "{} of {} cases differ:\n{}",
        differences.len(),
        cases.len(),
        differences.join("\n\n")
    );
    assert!(missing.is_empty(), "the cases never reached: {missing:?}");
}
