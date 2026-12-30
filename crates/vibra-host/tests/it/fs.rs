//! The directory driver: `@host.fs.directory` through `Context` over a
//! `SystemDriver`, on the real filesystem (M2 step 31).
//!
//! Where the adapter exists (`vibra_fs_scope::supported`: Windows, Linux,
//! and macOS) each row makes its objects in a new temporary directory whose
//! `r` is the held root and whose `outside` is a sibling the attacks aim at.
//! `P(…)` in a row's name is the root grant's policy. After a refused write
//! the row reads the directory with `std::fs`: "unchanged" means the listing
//! of `r`, recursively, and the bytes of every file equal what they were
//! before the call. A row that needs an object the machine cannot make (a
//! symbolic link, a junction, an 8.3 short name, a case alias on a
//! case-sensitive volume, a case-sensitive directory, a file identity from
//! `fsutil`) prints `NOT RUN <row>: <reason>` and returns.
//!
//! The rows "names agree with the adapter", "no remove and no rename", and
//! "a driver where the adapter is" run on every platform.

use std::path::Path;

use vibra_syntax::decode_string;

/// Row "names agree with the adapter": the name profile of `vibra-host`
/// (`path::Name`, over `vibra_ir::names`) and the adapter's own
/// `vibra_fs_scope::check_name` give the verdict of every vector of
/// `names.tsv`, on every platform.
#[test]
fn names_agree_with_the_adapter() {
    let vectors = include_str!("names.tsv");
    let mut lines = vectors.lines();
    assert_eq!(lines.next(), Some("name\tverdict"));
    let mut seen = 0;
    for line in lines {
        let (literal, verdict) = line.split_once('\t').expect("two columns");
        let name = decode_string(literal).expect("a string literal");
        let accepted = match verdict {
            "accepted" => true,
            "rejected" => false,
            other => panic!("unknown verdict {other:?}"),
        };
        let host = vibra_host::path::Name::new(name.clone()).is_ok();
        let adapter = vibra_fs_scope::check_name(&name).is_ok();
        assert_eq!(host, accepted, "the host's profile on {literal}");
        assert_eq!(adapter, accepted, "the adapter's profile on {literal}");
        seen += 1;
    }
    assert!(seen > 80, "{seen} vectors");
}

// --- No remove and no rename -----------------------------------------------

/// The identifiers of a delete disposition, a delete access, a rename, a
/// removal, and the adapter's publish primitive, which the driver names
/// none of.
const MUTATIONS: &[&str] = &[
    "DELETE",
    "FILE_DELETE_ON_CLOSE",
    "FileDispositionInformation",
    "FileDispositionInformationEx",
    "FILE_DISPOSITION_INFORMATION",
    "FileRenameInformation",
    "FileRenameInformationEx",
    "FILE_RENAME_INFORMATION",
    "NtDeleteFile",
    "DeleteFileW",
    "RemoveDirectoryW",
    "MoveFileW",
    "MoveFileExW",
    "SetFileInformationByHandle",
    "rename",
    "remove_file",
    "remove_dir",
    "remove_dir_all",
    "rename_into",
    "create_for_publish",
    "create_directory",
    "preflight",
    "lock",
    "flush",
    "is_still",
    "RenameMode",
    "LockMode",
];

/// The identifiers of `source` outside comments and `#[cfg(test)]`
/// modules, with the line each is on.
fn identifiers(source: &str) -> Vec<(usize, String)> {
    let lines = source.lines().collect::<Vec<_>>();
    let mut found = Vec::new();
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        if line.trim_start().starts_with("#[cfg(test)]") {
            // Skip the attributes and the module's block, brace by brace.
            let mut depth = 0_i64;
            let mut opened = false;
            index += 1;
            while let Some(text) = lines.get(index) {
                depth += text.matches('{').count() as i64;
                depth -= text.matches('}').count() as i64;
                opened |= text.contains('{');
                index += 1;
                if opened && depth <= 0 {
                    break;
                }
            }
            continue;
        }
        let code = line.split("//").next().unwrap_or_default();
        for word in code
            .split(|character: char| !(character.is_alphanumeric() || character == '_'))
        {
            if !word.is_empty() {
                found.push((index + 1, word.to_owned()));
            }
        }
        index += 1;
    }
    found
}

/// Each line of `source` that names one of [`MUTATIONS`].
fn mutations(source: &str) -> Vec<String> {
    identifiers(source)
        .into_iter()
        .filter(|(_, word)| MUTATIONS.contains(&word.as_str()))
        .map(|(line, word)| format!("{line}: `{word}`"))
        .collect()
}

/// Row "no remove and no rename": the directory driver names no delete
/// disposition or delete access, no rename, no removal, and none of the
/// adapter's publish primitive (03 Actions: "Append, remove, and rename do not
/// exist yet"). The adapter itself has the publish primitive, which only the
/// workspace engine's publisher calls.
#[test]
fn no_remove_and_no_rename() {
    let driver = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("system")
        .join("fs.rs");
    let source = std::fs::read_to_string(&driver).expect("a readable source");
    let found = mutations(&source);
    assert!(
        found.is_empty(),
        "the driver can remove, rename, or publish:\n{}",
        found.join("\n")
    );
}

/// The scan of `no_remove_and_no_rename` finds each kind of mutation, and
/// skips comments, other identifiers, and test modules.
#[test]
fn the_mutation_scan_finds_each_form() {
    assert_eq!(
        mutations("let x = std::fs::remove_file(p);\n"),
        ["1: `remove_file`"]
    );
    assert_eq!(mutations("    std::fs::rename(a, b)?;\n"), ["1: `rename`"]);
    assert_eq!(
        mutations("access: FILE_WRITE_DATA | DELETE | SYNCHRONIZE,\n"),
        ["1: `DELETE`"]
    );
    assert_eq!(
        mutations("    FileDispositionInformation,\n"),
        ["1: `FileDispositionInformation`"]
    );
    assert_eq!(
        mutations("    staged.rename_into(&parent, leaf, mode)?;\n"),
        ["1: `rename_into`"]
    );
    assert!(mutations("share: FILE_SHARE_DELETE,\n").is_empty());
    assert!(mutations("// a created entry is never removed or renamed\n").is_empty());
    assert!(
        mutations(
            "#[cfg(test)]\nmod tests {\n    fn t() { std::fs::remove_file(p); }\n}\n"
        )
        .is_empty()
    );
    assert_eq!(
        mutations("#[cfg(test)]\nmod tests {\n}\nfn f() { remove_dir(p) }\n"),
        ["4: `remove_dir`"]
    );
}

// --- A driver where the adapter is -----------------------------------------

/// Row "a driver where the adapter is": the system driver offers the
/// directory driver exactly where `vibra_fs_scope::supported` says the
/// adapter exists; on any other platform it has none, so admission refuses a
/// target that binds one.
#[test]
fn a_driver_where_the_adapter_is() {
    use vibra_host::driver::Driver;
    use vibra_host::recipe::Provider;
    use vibra_host::system::{SystemDriver, SystemInputs};

    let driver = SystemDriver::new(SystemInputs::process(Vec::new()));
    assert_eq!(
        driver.identity(Provider::FsDirectory).is_some(),
        vibra_fs_scope::supported()
    );
}

// The filesystem helpers of `vibra-fs-scope`'s tests.
#[path = "../../../vibra-fs-scope/tests/it/windows.rs"]
mod windows;

pub(super) mod on_disk {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use vibra_host::broker::{Context, RootGrant};
    use vibra_host::driver::{
        Acquire, Action, Completion, Driver, DriverIdentity, Found, Gate, Refused,
        Reserved, Resolved, ResourceId,
    };
    use vibra_host::policy::{self, Policy};
    use vibra_host::recipe::{LeafName, Limits, Provider};
    use vibra_host::system::{Input, Output, SystemDriver, SystemInputs, Variables};
    use vibra_host::trace::GrantOrigin;
    use vibra_ir::authority::{
        GrantToken, HostArgument, HostContext, HostFsKind, HostOk, HostReply,
        HostRequest, NarrowRequest, Narrowed,
    };
    use vibra_ir::external::host::{HostInterface, HostOp};

    use super::windows::{
        Node, case_insensitive, case_sensitive, file_id, junction, not_run, short_name,
        snapshot, symlink_file,
    };
    use crate::support::{VOID, err, suffix, text};
    use crate::trace::header;

    // --- The sandbox -------------------------------------------------------

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    /// A fresh directory holding the root `r` and a sibling `outside`. It is
    /// removed on drop; removal does not follow links.
    pub(crate) struct Sandbox {
        base: PathBuf,
    }

    impl Sandbox {
        pub(crate) fn new(row: &str) -> Self {
            let base = std::env::temp_dir().join(format!(
                "vibra-host-fs-{row}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(base.join("r")).unwrap();
            fs::create_dir_all(base.join("outside")).unwrap();
            Self { base }
        }

        /// The held root `r`.
        pub(crate) fn r(&self) -> PathBuf {
            self.base.join("r")
        }

        /// The entry `names` below `r`.
        fn at(&self, names: &[&str]) -> PathBuf {
            names.iter().fold(self.r(), |path, name| path.join(name))
        }

        fn outside(&self) -> PathBuf {
            self.base.join("outside")
        }

        /// Every entry below `r`, with the bytes of each file.
        fn snapshot(&self) -> BTreeMap<PathBuf, Node> {
            snapshot(&self.r())
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    /// Whether the row can run here: the adapter exists. Prints its NOT RUN
    /// line otherwise.
    fn driver_here(row: &str) -> bool {
        if vibra_fs_scope::supported() {
            true
        } else {
            not_run(row, "no scoped directory adapter on this platform");
            false
        }
    }

    /// Whether the case alias rows can run in `r`; prints the row's NOT RUN
    /// line otherwise.
    fn case_alias(sandbox: &Sandbox, row: &str) -> bool {
        match case_insensitive(&sandbox.r()) {
            Ok(()) => true,
            Err(reason) => {
                not_run(row, &reason);
                false
            }
        }
    }

    /// Makes `path` unopenable for its data while the guard lives, so a
    /// typed denial cannot have opened it: on Windows by holding it open
    /// with no sharing, on Linux and macOS by clearing its mode, so an open
    /// for reading or writing answers `EACCES`.
    struct Locked {
        #[cfg(windows)]
        _held: fs::File,
        #[cfg(unix)]
        path: PathBuf,
    }

    #[cfg(windows)]
    fn lock(path: &Path) -> Locked {
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(path)
            .expect("the file can be locked");
        Locked { _held: held }
    }

    #[cfg(unix)]
    fn lock(path: &Path) -> Locked {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o000))
            .expect("the file can be locked");
        Locked {
            path: path.to_path_buf(),
        }
    }

    #[cfg(unix)]
    impl Drop for Locked {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o644));
        }
    }

    // --- The driver --------------------------------------------------------

    fn driver() -> SystemDriver {
        SystemDriver::new(SystemInputs {
            arguments: Vec::new(),
            stdin: Input::Absent,
            stdout: Output::Absent,
            stderr: Output::Absent,
            variables: Variables::Fixed(Vec::new()),
        })
    }

    fn acquire_at(driver: &mut dyn Driver, path: &Path) -> Acquire {
        driver.acquire(
            Provider::FsDirectory,
            &Resolved::Directory {
                path: path.to_str().expect("a Unicode path").to_owned(),
            },
        )
    }

    fn held(driver: &mut dyn Driver, path: &Path) -> ResourceId {
        match acquire_at(driver, path) {
            Acquire::Acquired(resource) => resource,
            other => panic!("the root is not acquired: {other:?}"),
        }
    }

    /// The system driver with a hook after the gate and a count of the
    /// calls that reach it.
    struct Hooked<'d> {
        driver: &'d mut SystemDriver,
        calls: usize,
        /// Runs after the gate admitted, before the driver goes on.
        after_admit: Option<Box<dyn FnMut()>>,
    }

    impl<'d> Hooked<'d> {
        fn new(driver: &'d mut SystemDriver) -> Self {
            Self {
                driver,
                calls: 0,
                after_admit: None,
            }
        }
    }

    struct AfterAdmit<'g, 'h> {
        gate: &'g mut dyn Gate,
        hook: Option<&'h mut Box<dyn FnMut()>>,
    }

    impl Gate for AfterAdmit<'_, '_> {
        fn admit(&mut self, found: &Found<'_>) -> Result<Reserved, Refused> {
            let answer = self.gate.admit(found);
            if answer.is_ok()
                && let Some(hook) = self.hook.as_mut()
            {
                hook();
            }
            answer
        }

        fn admit_error(&mut self, names: &[String]) -> Result<(), Refused> {
            self.gate.admit_error(names)
        }
    }

    impl Driver for Hooked<'_> {
        fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
            self.driver.identity(provider)
        }

        fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
            self.driver.acquire(provider, resource)
        }

        fn release(&mut self, resource: ResourceId) -> Result<(), String> {
            self.driver.release(resource)
        }

        fn call(
            &mut self,
            resource: ResourceId,
            action: &Action<'_>,
            gate: &mut dyn Gate,
        ) -> Completion {
            self.calls += 1;
            let mut gate = AfterAdmit {
                gate,
                hook: self.after_admit.as_mut(),
            };
            self.driver.call(resource, action, &mut gate)
        }
    }

    // --- Policies ----------------------------------------------------------

    const ANY: &str = "{kind = @anyName}";

    fn quoted(names: &[&str]) -> String {
        names
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A file rule of depth `@tree` below `prefix`.
    fn files(prefix: &[&str], actions: &str, names: &str) -> String {
        format!(
            "{{kind = @fileRule root = @notes prefix = [{}] depth = @tree actions = \
             [{actions}] names = {names}}}",
            quoted(prefix)
        )
    }

    /// A directory rule of depth `@tree` below `prefix`.
    fn directories(prefix: &[&str], actions: &str) -> String {
        format!(
            "{{kind = @directoryRule root = @notes prefix = [{}] depth = @tree actions = \
             [{actions}]}}",
            quoted(prefix)
        )
    }

    fn any_of(items: &[String]) -> String {
        format!("{{kind = @anyOf items = [{}]}}", items.join(" "))
    }

    fn policy(expression: &str) -> Policy {
        policy::decode(
            format!(
                "{{format = @scopePolicy.v1 family = @filesystem expression = \
                 {expression}}}"
            )
            .as_bytes(),
        )
        .expect("a policy")
    }

    fn input_bytes(bound: u64) -> Limits {
        Limits {
            input_bytes: Some(bound),
            ..Limits::default()
        }
    }

    // --- Calls -------------------------------------------------------------

    fn grant(
        cx: &mut Context<'_>,
        interface: HostInterface,
        resource: ResourceId,
        expression: &str,
        limits: Limits,
    ) -> GrantToken {
        cx.root_for_tests(RootGrant {
            interface,
            resource,
            origin: GrantOrigin::Binding {
                leaf: LeafName::new("@notes"),
            },
            policy: Some(policy(expression)),
            variables: None,
            limits,
        })
        .expect("a root grant")
    }

    /// Runs `body` on a context over `driver` with one root grant of
    /// `interface` and `expression` on `resource`.
    fn with_grant<R>(
        driver: &mut dyn Driver,
        resource: ResourceId,
        interface: HostInterface,
        expression: &str,
        limits: Limits,
        body: impl FnOnce(&mut Context<'_>, GrantToken) -> R,
    ) -> R {
        let mut cx = Context::new(driver, header());
        let token = grant(&mut cx, interface, resource, expression, limits);
        body(&mut cx, token)
    }

    /// Calls and commits: the reply, and whether an event was due.
    fn call(
        cx: &mut Context<'_>,
        op: HostOp,
        grant: GrantToken,
        arguments: &[HostArgument<'_>],
    ) -> (HostReply, bool) {
        let completion = cx
            .host(HostRequest {
                op,
                grant,
                arguments,
                invocation: 1,
                parent: None,
                origin: None,
                room: u64::MAX,
            })
            .expect("no fault");
        let due = completion.receipt.is_some();
        if let Some(receipt) = completion.receipt {
            cx.commit(receipt).expect("the pending receipt");
        }
        (completion.reply, due)
    }

    fn names(at: &[&str]) -> Vec<String> {
        at.iter().map(|name| (*name).to_owned()).collect()
    }

    fn on_path(
        cx: &mut Context<'_>,
        op: HostOp,
        grant: GrantToken,
        at: &[&str],
    ) -> (HostReply, bool) {
        let at = names(at);
        call(cx, op, grant, &[HostArgument::Path(&at)])
    }

    fn read_text(
        cx: &mut Context<'_>,
        grant: GrantToken,
        at: &[&str],
    ) -> (HostReply, bool) {
        on_path(cx, HostOp::FsReadText, grant, at)
    }

    fn write_text(
        cx: &mut Context<'_>,
        grant: GrantToken,
        at: &[&str],
        contents: &str,
    ) -> (HostReply, bool) {
        let at = names(at);
        call(
            cx,
            HostOp::FsWriteText,
            grant,
            &[HostArgument::Path(&at), HostArgument::Text(contents)],
        )
    }

    /// A completed `denied`, with its event.
    fn denied(op: HostOp) -> (HostReply, bool) {
        (err(op, "denied"), true)
    }

    // --- Reads -------------------------------------------------------------

    /// Row "read text".
    #[test]
    fn read_text_row() {
        if !driver_here("read_text_row") {
            return;
        }
        let sandbox = Sandbox::new("read-text");
        fs::write(sandbox.at(&["a.txt"]), "hello").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let events = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            Limits::default(),
            |cx, grant| {
                assert_eq!(read_text(cx, grant, &["a.txt"]), (text("hello"), true));
                cx.trace().events.len()
            },
        );
        assert_eq!(events, 1, "one event");
    }

    /// Row "each operation": read bytes, list, stat, write text of a new
    /// file, write bytes over an existing one; each `Ok`, and the directory
    /// holds the results.
    #[test]
    fn each_operation() {
        if !driver_here("each_operation") {
            return;
        }
        let sandbox = Sandbox::new("each");
        fs::write(sandbox.at(&["a.bin"]), [1_u8, 2, 3]).unwrap();
        fs::create_dir(sandbox.at(&["d"])).unwrap();
        fs::write(sandbox.at(&["old.txt"]), "old contents").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let mut cx = Context::new(&mut driver, header());
        let read = grant(
            &mut cx,
            HostInterface::DirReadBytes,
            root,
            &files(&[], "@read", ANY),
            Limits::default(),
        );
        assert_eq!(
            on_path(&mut cx, HostOp::FsReadFile, read, &["a.bin"]),
            (HostReply::Ok(HostOk::Bytes(vec![1, 2, 3])), true)
        );
        let list = grant(
            &mut cx,
            HostInterface::DirList,
            root,
            &directories(&[], "@list"),
            Limits::default(),
        );
        assert_eq!(
            on_path(&mut cx, HostOp::FsReadEntries, list, &[]),
            (
                HostReply::Ok(HostOk::Names(names(&["a.bin", "d", "old.txt"]))),
                true
            )
        );
        let stat = grant(
            &mut cx,
            HostInterface::DirStat,
            root,
            &any_of(&[files(&[], "@stat", ANY), directories(&[], "@stat")]),
            Limits::default(),
        );
        assert_eq!(
            on_path(&mut cx, HostOp::FsMetadataStat, stat, &["a.bin"]),
            (
                HostReply::Ok(HostOk::Metadata {
                    kind: HostFsKind::File,
                    size: 3
                }),
                true
            )
        );
        assert_eq!(
            on_path(&mut cx, HostOp::FsMetadataStat, stat, &["d"]),
            (
                HostReply::Ok(HostOk::Metadata {
                    kind: HostFsKind::Directory,
                    size: 0
                }),
                true
            )
        );
        let write = grant(
            &mut cx,
            HostInterface::DirWriteText,
            root,
            &files(&[], "@create @replace", ANY),
            Limits::default(),
        );
        assert_eq!(
            write_text(&mut cx, write, &["new.txt"], "new text"),
            (VOID, true)
        );
        let bytes = grant(
            &mut cx,
            HostInterface::DirWriteBytes,
            root,
            &files(&[], "@create @replace", ANY),
            Limits::default(),
        );
        let at = names(&["old.txt"]);
        assert_eq!(
            call(
                &mut cx,
                HostOp::FsWriteFile,
                bytes,
                &[HostArgument::Path(&at), HostArgument::Bytes(&[9, 8])],
            ),
            (VOID, true)
        );
        drop(cx);
        assert_eq!(fs::read(sandbox.at(&["new.txt"])).unwrap(), b"new text");
        assert_eq!(fs::read(sandbox.at(&["old.txt"])).unwrap(), [9, 8]);
        assert_eq!(fs::read(sandbox.at(&["a.bin"])).unwrap(), [1, 2, 3]);
    }

    /// Row `ATK-fs-alias-name`: the request's case alias passes the name
    /// test of step 3, the real name fails it at the gate; a completed
    /// `denied`, and the file is not read.
    #[test]
    fn atk_fs_alias_name() {
        if !driver_here("atk_fs_alias_name") {
            return;
        }
        let sandbox = Sandbox::new("alias-name");
        if !case_alias(&sandbox, "ATK-fs-alias-name") {
            return;
        }
        fs::write(sandbox.at(&["NOTES.TXT"]), "secret").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", &suffix(".txt")),
            Limits::default(),
            |cx, grant| read_text(cx, grant, &["notes.txt"]),
        );
        assert_eq!(reply, denied(HostOp::FsReadText));
        assert_eq!(driver.file_reads_for_tests(), 0, "the file is not read");
    }

    /// Row "alias that passes": a case alias whose real name passes the
    /// name test is read. The guide's input (`r/Notes.txt`, a read of
    /// `["NOTES.TXT"]`, `P(suffix ".txt")`) is `denied` in step 3, which
    /// checks the requested name against the name test (06 "Host calls",
    /// step 3) before the driver is asked; that is asserted first. The alias
    /// is then a request that passes step 3 and differs from the real name
    /// in case.
    #[test]
    fn alias_that_passes() {
        if !driver_here("alias_that_passes") {
            return;
        }
        let sandbox = Sandbox::new("alias-passes");
        if !case_alias(&sandbox, "alias that passes") {
            return;
        }
        fs::write(sandbox.at(&["Notes.txt"]), "first").unwrap();
        fs::write(sandbox.at(&["NOTES.md.txt"]), "second").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let mut hooked = Hooked::new(&mut driver);
        let (literal, alias) = with_grant(
            &mut hooked,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", &suffix(".txt")),
            Limits::default(),
            |cx, grant| {
                let literal = read_text(cx, grant, &["NOTES.TXT"]);
                let alias = read_text(cx, grant, &["notes.md.txt"]);
                (literal, alias)
            },
        );
        assert_eq!(literal, (err(HostOp::FsReadText, "denied"), false));
        assert_eq!(alias, (text("second"), true));
        assert_eq!(hooked.calls, 1, "only the alias reached the driver");
    }

    /// Row "short name": the 8.3 name passes the name test of step 3, the
    /// long name the filesystem reports fails it.
    #[test]
    fn short_name_row() {
        if !driver_here("short_name_row") {
            return;
        }
        let sandbox = Sandbox::new("short-name");
        let long = sandbox.at(&["longfilename.text"]);
        fs::write(&long, "secret").unwrap();
        let short = match short_name(&long) {
            Ok(short) => short,
            Err(reason) => return not_run("short name", &reason),
        };
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", &suffix(".TEX")),
            Limits::default(),
            |cx, grant| read_text(cx, grant, &[short.as_str()]),
        );
        assert_eq!(reply, denied(HostOp::FsReadText));
        assert_eq!(driver.file_reads_for_tests(), 0);
    }

    // --- Existence below a directory the policy does not permit -------------

    /// The requests of the existence rows below the directory `dir`: each
    /// operation on an entry that exists (`x.txt`, the directory `d`) and on
    /// one that does not (`y.txt`, `e`, and `y.txt` below the missing `no`).
    /// The policy permits every action below `[dir]`, the name the program
    /// writes. Returns each request and its reply.
    fn below(
        driver: &mut dyn Driver,
        root: ResourceId,
        dir: &str,
    ) -> Vec<(String, (HostReply, bool))> {
        let expression = any_of(&[
            files(&[dir], "@read @stat @create @replace", ANY),
            directories(&[dir], "@list @stat"),
        ]);
        let mut cx = Context::new(driver, header());
        let grant_of = |cx: &mut Context<'_>, interface| {
            grant(cx, interface, root, &expression, Limits::default())
        };
        let read = grant_of(&mut cx, HostInterface::DirReadText);
        let list = grant_of(&mut cx, HostInterface::DirList);
        let stat = grant_of(&mut cx, HostInterface::DirStat);
        let write = grant_of(&mut cx, HostInterface::DirWriteText);
        let mut replies = Vec::new();
        for (leaf, exists) in [
            (&["x.txt"][..], true),
            (&["y.txt"], false),
            (&["no", "y.txt"], false),
        ] {
            let at = [&[dir][..], leaf].concat();
            let state = if exists { "existing" } else { "missing" };
            let mut note = |what: &str, reply| {
                replies
                    .push((format!("{what} of the {state} {}", at.join("/")), reply));
            };
            note("read", read_text(&mut cx, read, &at));
            note("stat", on_path(&mut cx, HostOp::FsMetadataStat, stat, &at));
            note("write", write_text(&mut cx, write, &at, "changed"));
        }
        for (leaf, exists) in [("d", true), ("e", false)] {
            let at = [dir, leaf];
            let state = if exists { "existing" } else { "missing" };
            let reply = on_path(&mut cx, HostOp::FsReadEntries, list, &at);
            replies.push((format!("list of the {state} {}", at.join("/")), reply));
        }
        replies
    }

    /// The directory `real` below `r`, holding the file `x.txt` and the
    /// directory `d`.
    fn existence_tree(sandbox: &Sandbox, real: &str) {
        fs::create_dir(sandbox.at(&[real])).unwrap();
        fs::write(sandbox.at(&[real, "x.txt"]), "secret").unwrap();
        fs::create_dir(sandbox.at(&[real, "d"])).unwrap();
    }

    /// Asserts that every request of [`below`] is a completed `denied`, and
    /// that nothing changed or was read.
    fn all_denied(sandbox: &Sandbox, driver: &mut SystemDriver, dir: &str, row: &str) {
        let before = sandbox.snapshot();
        let root = held(driver, &sandbox.r());
        let leaks = below(driver, root, dir)
            .into_iter()
            .filter_map(|(what, reply)| {
                let op = match what.split(' ').next() {
                    Some("read") => HostOp::FsReadText,
                    Some("stat") => HostOp::FsMetadataStat,
                    Some("write") => HostOp::FsWriteText,
                    _ => HostOp::FsReadEntries,
                };
                (reply != denied(op)).then(|| format!("{what}: {reply:?}"))
            })
            .collect::<Vec<_>>();
        assert!(leaks.is_empty(), "{row}: not denied:\n{}", leaks.join("\n"));
        assert_eq!(driver.file_reads_for_tests(), 0, "{row}: nothing read");
        assert_eq!(sandbox.snapshot(), before, "{row}: unchanged");
    }

    /// F3 of the drivers review, probe 19, the case alias: the policy names
    /// `pub` and the real directory is `PUB`. An entry below it, existing or
    /// missing, is a completed `denied`; the answer does not tell whether it
    /// exists.
    #[test]
    fn atk_fs_existence_below_a_case_alias() {
        if !driver_here("atk_fs_existence_below_a_case_alias") {
            return;
        }
        let sandbox = Sandbox::new("existence-case");
        if !case_alias(&sandbox, "existence below a case alias") {
            return;
        }
        existence_tree(&sandbox, "PUB");
        let mut driver = driver();
        all_denied(&sandbox, &mut driver, "pub", "case alias");
    }

    /// F3, probe 19, the short name: the policy names the 8.3 name of the
    /// directory `secretdirectory`.
    #[test]
    fn atk_fs_existence_below_a_short_name() {
        if !driver_here("atk_fs_existence_below_a_short_name") {
            return;
        }
        let sandbox = Sandbox::new("existence-short");
        existence_tree(&sandbox, "secretdirectory");
        let short = match short_name(&sandbox.at(&["secretdirectory"])) {
            Ok(short) => short,
            Err(reason) => return not_run("existence below a short name", &reason),
        };
        let mut driver = driver();
        all_denied(&sandbox, &mut driver, &short, "short name");
    }

    /// F3, the control: below a directory the policy permits by its real
    /// name, a missing entry is still `notFound`, a completed call.
    #[test]
    fn a_missing_entry_below_a_permitted_directory_is_not_found() {
        if !driver_here("a_missing_entry_below_a_permitted_directory_is_not_found") {
            return;
        }
        let sandbox = Sandbox::new("existence-permitted");
        existence_tree(&sandbox, "pub");
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let replies = below(&mut driver, root, "pub");
        for (what, reply) in &replies {
            if what.contains("existing") {
                assert!(reply.1, "{what}: completed");
                assert!(matches!(reply.0, HostReply::Ok(_)), "{what}: {reply:?}");
                continue;
            }
            let op = match what.split(' ').next() {
                Some("read") => HostOp::FsReadText,
                Some("stat") => HostOp::FsMetadataStat,
                Some("list") => HostOp::FsReadEntries,
                _ => HostOp::FsWriteText,
            };
            let expected = if op == HostOp::FsWriteText && what.ends_with("pub/y.txt") {
                (VOID, true)
            } else {
                (err(op, "notFound"), true)
            };
            assert_eq!(*reply, expected, "{what}");
        }
    }

    /// Row "symlink leaf": the link is opened as the link and refused; the
    /// outside file is held with no sharing, so nothing opened its data.
    #[test]
    fn symlink_leaf() {
        if !driver_here("symlink_leaf") {
            return;
        }
        let sandbox = Sandbox::new("symlink-leaf");
        let secret = sandbox.outside().join("secret.txt");
        fs::write(&secret, "outside secret").unwrap();
        if let Err(reason) = symlink_file(&sandbox.at(&["l.txt"]), &secret) {
            return not_run("symlink leaf", &reason);
        }
        let _lock = lock(&secret);
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            Limits::default(),
            |cx, grant| read_text(cx, grant, &["l.txt"]),
        );
        assert_eq!(reply, denied(HostOp::FsReadText));
        assert_eq!(driver.file_reads_for_tests(), 0);
    }

    /// Row "junction component": a junction on the way is refused; the
    /// outside file is held with no sharing, so it was not opened.
    #[test]
    fn junction_component() {
        if !driver_here("junction_component") {
            return;
        }
        let sandbox = Sandbox::new("junction");
        let target = sandbox.outside().join("a.txt");
        fs::write(&target, "outside").unwrap();
        if let Err(reason) = junction(&sandbox.at(&["j"]), &sandbox.outside()) {
            return not_run("junction component", &reason);
        }
        let _lock = lock(&target);
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            Limits::default(),
            |cx, grant| read_text(cx, grant, &["j", "a.txt"]),
        );
        assert_eq!(reply, denied(HostOp::FsReadText));
        assert_eq!(driver.file_reads_for_tests(), 0);
    }

    // --- Hard links and replacement ----------------------------------------

    /// `r/a.txt`, a second name of `outside/a.txt`.
    fn hard_linked(sandbox: &Sandbox) {
        let original = sandbox.outside().join("a.txt");
        fs::write(&original, "shared").unwrap();
        fs::hard_link(&original, sandbox.at(&["a.txt"])).unwrap();
    }

    /// Row `ATK-fs-hard-link-replace`: the gate refuses the replace from
    /// the link count of the opened file; both names keep their content.
    #[test]
    fn atk_fs_hard_link_replace() {
        if !driver_here("atk_fs_hard_link_replace") {
            return;
        }
        let sandbox = Sandbox::new("hard-link-replace");
        hard_linked(&sandbox);
        let before = sandbox.snapshot();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirWriteText,
            &files(&[], "@replace", ANY),
            Limits::default(),
            |cx, grant| write_text(cx, grant, &["a.txt"], "changed"),
        );
        assert_eq!(reply, denied(HostOp::FsWriteText));
        assert_eq!(sandbox.snapshot(), before, "r unchanged");
        let outside = sandbox.outside().join("a.txt");
        assert_eq!(fs::read(&outside).unwrap(), b"shared");
        assert_eq!(fs::metadata(&outside).unwrap().len(), 6);
        assert_eq!(fs::metadata(sandbox.at(&["a.txt"])).unwrap().len(), 6);
    }

    /// Row "hard link read": reading a file with a second name is allowed.
    #[test]
    fn hard_link_read() {
        if !driver_here("hard_link_read") {
            return;
        }
        let sandbox = Sandbox::new("hard-link-read");
        hard_linked(&sandbox);
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            Limits::default(),
            |cx, grant| read_text(cx, grant, &["a.txt"]),
        );
        assert_eq!(reply, (text("shared"), true));
    }

    /// Row "replace in place": the file keeps its identity.
    #[test]
    fn replace_in_place() {
        if !driver_here("replace_in_place") {
            return;
        }
        let sandbox = Sandbox::new("replace-in-place");
        let file = sandbox.at(&["a.txt"]);
        fs::write(&file, "a longer old text").unwrap();
        let before = match file_id(&file) {
            Ok(id) => id,
            Err(reason) => return not_run("replace in place", &reason),
        };
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirWriteText,
            &files(&[], "@replace", ANY),
            Limits::default(),
            |cx, grant| write_text(cx, grant, &["a.txt"], "new"),
        );
        assert_eq!(reply, (VOID, true));
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(file_id(&file), Ok(before), "the file identity is kept");
    }

    // --- Creation ------------------------------------------------------------

    /// Runs one write of `contents` to `at` through a grant of
    /// `expression`; the reply, and whether `r` is unchanged.
    fn write_in(
        sandbox: &Sandbox,
        expression: &str,
        at: &[&str],
        contents: &str,
    ) -> ((HostReply, bool), bool) {
        let before = sandbox.snapshot();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirWriteText,
            expression,
            Limits::default(),
            |cx, grant| write_text(cx, grant, at, contents),
        );
        (reply, sandbox.snapshot() == before)
    }

    /// Row "create exclusive": a create-only grant finds an existing file,
    /// which the gate is shown as a replace and refuses.
    #[test]
    fn create_exclusive() {
        if !driver_here("create_exclusive") {
            return;
        }
        let sandbox = Sandbox::new("create-exclusive");
        fs::write(sandbox.at(&["a.txt"]), "keep").unwrap();
        let (reply, unchanged) =
            write_in(&sandbox, &files(&[], "@create", ANY), &["a.txt"], "new");
        assert_eq!(reply, denied(HostOp::FsWriteText));
        assert!(unchanged, "r unchanged");
    }

    /// Row "create over an alias": the existing entry under another case is
    /// found and not replaced.
    #[test]
    fn create_over_an_alias() {
        if !driver_here("create_over_an_alias") {
            return;
        }
        let sandbox = Sandbox::new("create-over-alias");
        if !case_alias(&sandbox, "create over an alias") {
            return;
        }
        fs::write(sandbox.at(&["A.TXT"]), "keep").unwrap();
        let (reply, unchanged) =
            write_in(&sandbox, &files(&[], "@create", ANY), &["a.txt"], "new");
        assert_eq!(reply, denied(HostOp::FsWriteText));
        assert!(unchanged, "r unchanged");
    }

    /// Row "create in the checked parent".
    #[test]
    fn create_in_the_checked_parent() {
        if !driver_here("create_in_the_checked_parent") {
            return;
        }
        let sandbox = Sandbox::new("create-in-parent");
        fs::create_dir(sandbox.at(&["out"])).unwrap();
        let mut expected = sandbox.snapshot();
        expected.insert(sandbox.at(&["out", "n.txt"]), Node::File(b"text".to_vec()));
        let (reply, _) = write_in(
            &sandbox,
            &files(&["out"], "@create", ANY),
            &["out", "n.txt"],
            "text",
        );
        assert_eq!(reply, (VOID, true));
        assert_eq!(sandbox.snapshot(), expected, "r holds nothing else new");
    }

    /// Row `ATK-fs-create-denied-on-real-parent`: the request's parent
    /// `OUT` passes the policy of step 3; the gate is shown the real names
    /// of the held parent, `out`, and refuses before anything is created.
    #[test]
    fn atk_fs_create_denied_on_real_parent() {
        if !driver_here("atk_fs_create_denied_on_real_parent") {
            return;
        }
        let sandbox = Sandbox::new("create-real-parent");
        if !case_alias(&sandbox, "ATK-fs-create-denied-on-real-parent") {
            return;
        }
        fs::create_dir(sandbox.at(&["out"])).unwrap();
        let (reply, unchanged) = write_in(
            &sandbox,
            &files(&["OUT"], "@create", ANY),
            &["OUT", "n.txt"],
            "text",
        );
        assert_eq!(reply, denied(HostOp::FsWriteText));
        assert!(unchanged, "r unchanged");
        assert_eq!(fs::read_dir(sandbox.at(&["out"])).unwrap().count(), 0);
    }

    /// Row "create below a short-name parent".
    #[test]
    fn create_below_a_short_name_parent() {
        if !driver_here("create_below_a_short_name_parent") {
            return;
        }
        let sandbox = Sandbox::new("create-short-parent");
        let long = sandbox.at(&["longdirectoryname"]);
        fs::create_dir(&long).unwrap();
        let short = match short_name(&long) {
            Ok(short) => short,
            Err(reason) => return not_run("create below a short-name parent", &reason),
        };
        let (reply, unchanged) = write_in(
            &sandbox,
            &files(&[short.as_str()], "@create", ANY),
            &[short.as_str(), "n.txt"],
            "text",
        );
        assert_eq!(reply, denied(HostOp::FsWriteText));
        assert!(unchanged, "r unchanged");
    }

    /// Row "create loses a race": the entry appears after the gate admitted
    /// the create and before the adapter creates; the create is a completed
    /// `denied` and the entry keeps the hook's bytes.
    #[test]
    fn create_loses_a_race() {
        if !driver_here("create_loses_a_race") {
            return;
        }
        let sandbox = Sandbox::new("create-race");
        let target = sandbox.at(&["n.txt"]);
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let mut hooked = Hooked::new(&mut driver);
        let racer = target.clone();
        hooked.after_admit = Some(Box::new(move || {
            fs::write(&racer, "the hook's bytes").unwrap();
        }));
        let reply = with_grant(
            &mut hooked,
            root,
            HostInterface::DirWriteText,
            &files(&[], "@create", ANY),
            Limits::default(),
            |cx, grant| write_text(cx, grant, &["n.txt"], "the program's bytes"),
        );
        assert_eq!(reply, denied(HostOp::FsWriteText));
        assert_eq!(fs::read(&target).unwrap(), b"the hook's bytes");
    }

    /// Row "replace only, new file".
    #[test]
    fn replace_only_new_file() {
        if !driver_here("replace_only_new_file") {
            return;
        }
        let sandbox = Sandbox::new("replace-only");
        let (reply, unchanged) =
            write_in(&sandbox, &files(&[], "@replace", ANY), &["new.txt"], "new");
        assert_eq!(reply, denied(HostOp::FsWriteText));
        assert!(unchanged, "r unchanged");
    }

    /// Row "denied leaves no trace on disk": refused in step 3, before the
    /// adapter: no call reaches the driver and no event is due.
    #[test]
    fn denied_leaves_no_trace_on_disk() {
        if !driver_here("denied_leaves_no_trace_on_disk") {
            return;
        }
        let sandbox = Sandbox::new("denied-no-trace");
        let before = sandbox.snapshot();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let mut hooked = Hooked::new(&mut driver);
        let reply = with_grant(
            &mut hooked,
            root,
            HostInterface::DirWriteText,
            &files(&[], "@create @replace", &suffix(".txt")),
            Limits::default(),
            |cx, grant| write_text(cx, grant, &["a.bin"], "x"),
        );
        assert_eq!(reply, (err(HostOp::FsWriteText, "denied"), false));
        assert_eq!(hooked.calls, 0, "refused before the adapter");
        assert_eq!(sandbox.snapshot(), before, "r unchanged");
    }

    /// Row "no parent creation".
    #[test]
    fn no_parent_creation() {
        if !driver_here("no_parent_creation") {
            return;
        }
        let sandbox = Sandbox::new("no-parent");
        let (reply, unchanged) = write_in(
            &sandbox,
            &files(&[], "@create @replace", ANY),
            &["no", "a.txt"],
            "x",
        );
        assert_eq!(reply, (err(HostOp::FsWriteText, "notFound"), true));
        assert!(unchanged, "r unchanged");
        assert!(!sandbox.at(&["no"]).exists());
    }

    /// Names every component of `RelativePath` allows and the filesystem
    /// cannot interpret, a read's and a write's: a name longer than any
    /// component a volume stores, and on Windows the wildcard characters.
    fn uninterpretable() -> Vec<(String, String)> {
        let long = format!("{}.txt", "a".repeat(300));
        #[allow(unused_mut, reason = "Windows adds its own names")]
        let mut names = vec![(long.clone(), long)];
        #[cfg(windows)]
        names.push(("a*b.txt".to_owned(), "a?b.txt".to_owned()));
        names
    }

    /// A name every component of `RelativePath` allows and the filesystem
    /// cannot interpret is `invalidPath` (06 Error types: "a path the native
    /// adapter cannot interpret"), for a read and for a write.
    #[test]
    fn a_name_the_filesystem_cannot_interpret() {
        if !driver_here("a_name_the_filesystem_cannot_interpret") {
            return;
        }
        let sandbox = Sandbox::new("invalid-path");
        let before = sandbox.snapshot();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let mut cx = Context::new(&mut driver, header());
        let read = grant(
            &mut cx,
            HostInterface::DirReadText,
            root,
            &files(&[], "@read", ANY),
            Limits::default(),
        );
        let write = grant(
            &mut cx,
            HostInterface::DirWriteText,
            root,
            &files(&[], "@create @replace", ANY),
            Limits::default(),
        );
        for (read_name, write_name) in uninterpretable() {
            assert_eq!(
                read_text(&mut cx, read, &[read_name.as_str()]),
                (err(HostOp::FsReadText, "invalidPath"), true),
                "{read_name}"
            );
            assert_eq!(
                write_text(&mut cx, write, &[write_name.as_str()], "x"),
                (err(HostOp::FsWriteText, "invalidPath"), true),
                "{write_name}"
            );
        }
        drop(cx);
        assert_eq!(sandbox.snapshot(), before, "r unchanged");
    }

    // --- Listing, stat, and read errors --------------------------------------

    /// Row "list needs a directory rule".
    #[test]
    fn list_needs_a_directory_rule() {
        if !driver_here("list_needs_a_directory_rule") {
            return;
        }
        let sandbox = Sandbox::new("list-file-rule");
        fs::write(sandbox.at(&["a.txt"]), "x").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirList,
            &files(&[], "@read", ANY),
            Limits::default(),
            |cx, grant| on_path(cx, HostOp::FsReadEntries, grant, &[]),
        );
        assert_eq!(reply.0, err(HostOp::FsReadEntries, "denied"));
    }

    fn listed(sandbox: &Sandbox, at: &[&str]) -> (HostReply, bool) {
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        with_grant(
            &mut driver,
            root,
            HostInterface::DirList,
            &directories(&[], "@list"),
            Limits::default(),
            |cx, grant| on_path(cx, HostOp::FsReadEntries, grant, at),
        )
    }

    /// Row "list sorted": by Unicode scalar, so an uppercase name sorts
    /// before every lowercase one. `b`, `A`, and `a` together need a
    /// case-sensitive directory; `b`, `A`, and `c` are listed on any volume.
    #[test]
    fn list_sorted() {
        if !driver_here("list_sorted") {
            return;
        }
        let sandbox = Sandbox::new("list-sorted");
        fs::create_dir(sandbox.at(&["any"])).unwrap();
        for name in ["b", "A", "c"] {
            fs::write(sandbox.at(&["any", name]), name).unwrap();
        }
        assert_eq!(
            listed(&sandbox, &["any"]),
            (HostReply::Ok(HostOk::Names(names(&["A", "b", "c"]))), true)
        );
        let sensitive = sandbox.at(&["sensitive"]);
        fs::create_dir(&sensitive).unwrap();
        if let Err(reason) = case_sensitive(&sensitive) {
            return not_run("list sorted (b, A, a)", &reason);
        }
        for name in ["b", "A", "a"] {
            fs::write(sensitive.join(name), name).unwrap();
        }
        if fs::read_dir(&sensitive).unwrap().count() != 3 {
            return not_run(
                "list sorted (b, A, a)",
                "the directory is not case-sensitive",
            );
        }
        assert_eq!(
            listed(&sandbox, &["sensitive"]),
            (HostReply::Ok(HostOk::Names(names(&["A", "a", "b"]))), true)
        );
    }

    /// Row "stat a link": the link is not followed, and refused.
    #[test]
    fn stat_a_link() {
        if !driver_here("stat_a_link") {
            return;
        }
        let sandbox = Sandbox::new("stat-link");
        let secret = sandbox.outside().join("secret.txt");
        fs::write(&secret, "outside secret").unwrap();
        if let Err(reason) = symlink_file(&sandbox.at(&["l.txt"]), &secret) {
            return not_run("stat a link", &reason);
        }
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirStat,
            &any_of(&[files(&[], "@stat", ANY), directories(&[], "@stat")]),
            Limits::default(),
            |cx, grant| on_path(cx, HostOp::FsMetadataStat, grant, &["l.txt"]),
        );
        assert_eq!(reply, denied(HostOp::FsMetadataStat));
    }

    fn read_one(sandbox: &Sandbox, at: &[&str], limits: Limits) -> (HostReply, bool) {
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            limits,
            |cx, grant| read_text(cx, grant, at),
        )
    }

    /// Row "read a directory".
    #[test]
    fn read_a_directory() {
        if !driver_here("read_a_directory") {
            return;
        }
        let sandbox = Sandbox::new("read-directory");
        fs::create_dir(sandbox.at(&["d"])).unwrap();
        assert_eq!(
            read_one(&sandbox, &["d"], Limits::default()),
            (err(HostOp::FsReadText, "notAFile"), true)
        );
    }

    /// Row "invalid text".
    #[test]
    fn invalid_text() {
        if !driver_here("invalid_text") {
            return;
        }
        let sandbox = Sandbox::new("invalid-text");
        fs::write(sandbox.at(&["a.txt"]), [255_u8]).unwrap();
        assert_eq!(
            read_one(&sandbox, &["a.txt"], Limits::default()),
            (err(HostOp::FsReadText, "invalidText"), true)
        );
    }

    /// Row "read over the limit" (Q29): the gate refuses the size before any
    /// content is read; no event, and the call holds no invocation.
    #[test]
    fn read_over_the_limit() {
        if !driver_here("read_over_the_limit") {
            return;
        }
        let sandbox = Sandbox::new("read-over-limit");
        fs::write(sandbox.at(&["a.txt"]), "12345").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let (reply, invocations) = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            input_bytes(4),
            |cx, grant| {
                let reply = read_text(cx, grant, &["a.txt"]);
                let used = cx.counters_for_tests(grant).expect("counters");
                (reply, used.invocations().used())
            },
        );
        assert_eq!(reply, (err(HostOp::FsReadText, "limitExceeded"), false));
        assert_eq!(invocations, 0, "no invocation is held");
        assert_eq!(driver.file_reads_for_tests(), 0, "no read call");
    }

    // --- The root and `sub` --------------------------------------------------

    /// Row "`sub` walks from the root": the child names `d` below the root;
    /// after `d` is renamed and a new `d` made, the next read opens the new
    /// one.
    #[test]
    fn sub_walks_from_the_root() {
        if !driver_here("sub_walks_from_the_root") {
            return;
        }
        let sandbox = Sandbox::new("sub-walks");
        fs::create_dir(sandbox.at(&["d"])).unwrap();
        fs::write(sandbox.at(&["d", "a.txt"]), "first").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        let (first, second) = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            Limits::default(),
            |cx, grant| {
                let prefix = names(&["d"]);
                let child = match cx
                    .narrow(NarrowRequest::Sub {
                        grant,
                        prefix: &prefix,
                    })
                    .expect("a valid sub")
                {
                    Narrowed::Grant(child) => child,
                    Narrowed::Refused(refusal) => panic!("refused: {refusal:?}"),
                };
                let first = read_text(cx, child, &["a.txt"]);
                fs::rename(sandbox.at(&["d"]), sandbox.at(&["e"])).unwrap();
                fs::create_dir(sandbox.at(&["d"])).unwrap();
                fs::write(sandbox.at(&["d", "a.txt"]), "second").unwrap();
                (first, read_text(cx, child, &["a.txt"]))
            },
        );
        assert_eq!(first, (text("first"), true));
        assert_eq!(second, (text("second"), true));
    }

    /// Row "root renamed": the grant follows the directory it opened, not
    /// its path.
    #[test]
    fn root_renamed() {
        if !driver_here("root_renamed") {
            return;
        }
        let sandbox = Sandbox::new("root-renamed");
        fs::write(sandbox.at(&["a.txt"]), "the opened directory").unwrap();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        fs::rename(sandbox.r(), sandbox.base.join("renamed")).unwrap();
        fs::create_dir(sandbox.r()).unwrap();
        fs::write(sandbox.at(&["a.txt"]), "a new directory at the old path").unwrap();
        let reply = with_grant(
            &mut driver,
            root,
            HostInterface::DirReadText,
            &files(&[], "@read", ANY),
            Limits::default(),
            |cx, grant| read_text(cx, grant, &["a.txt"]),
        );
        assert_eq!(reply, (text("the opened directory"), true));
    }

    /// Row `ATK-fs-no-normalized-name` (Q29): with the adapter's name query
    /// failing, a read and a create are `unsupported` before acting: nothing
    /// read, `r` unchanged, no event.
    #[test]
    fn atk_fs_no_normalized_name() {
        if !driver_here("atk_fs_no_normalized_name") {
            return;
        }
        let sandbox = Sandbox::new("no-normalized-name");
        fs::write(sandbox.at(&["a.txt"]), "x").unwrap();
        let before = sandbox.snapshot();
        let mut driver = driver();
        let root = held(&mut driver, &sandbox.r());
        driver.fail_name_queries_for_tests();
        let (read, write, events) = {
            let mut cx = Context::new(&mut driver, header());
            let reader = grant(
                &mut cx,
                HostInterface::DirReadText,
                root,
                &files(&[], "@read", ANY),
                Limits::default(),
            );
            let writer = grant(
                &mut cx,
                HostInterface::DirWriteText,
                root,
                &files(&[], "@create @replace", ANY),
                Limits::default(),
            );
            let read = read_text(&mut cx, reader, &["a.txt"]);
            let write = write_text(&mut cx, writer, &["new.txt"], "y");
            (read, write, cx.trace().events.len())
        };
        assert_eq!(read, (err(HostOp::FsReadText, "unsupported"), false));
        assert_eq!(write, (err(HostOp::FsWriteText, "unsupported"), false));
        assert_eq!(events, 0, "no event");
        assert_eq!(driver.file_reads_for_tests(), 0, "nothing read");
        assert_eq!(sandbox.snapshot(), before, "r unchanged");
    }

    // --- Acquisition ---------------------------------------------------------

    /// Row "acquisition refusals": a path that names nothing, and one that
    /// names a file.
    #[test]
    fn acquisition_refusals() {
        if !driver_here("acquisition_refusals") {
            return;
        }
        let sandbox = Sandbox::new("acquire-refused");
        fs::write(sandbox.at(&["a.txt"]), "x").unwrap();
        let mut driver = driver();
        assert_eq!(
            acquire_at(&mut driver, &sandbox.at(&["missing"])),
            Acquire::Refused
        );
        assert_eq!(
            acquire_at(&mut driver, &sandbox.at(&["a.txt"])),
            Acquire::Refused
        );
    }

    /// Row "acquisition failure": a volume that does not report normalized
    /// names cannot enforce the leaf's policy.
    #[test]
    fn acquisition_failure() {
        if !driver_here("acquisition_failure") {
            return;
        }
        let sandbox = Sandbox::new("acquire-failed");
        let mut driver = driver();
        driver.fail_name_queries_for_tests();
        assert!(matches!(
            acquire_at(&mut driver, &sandbox.r()),
            Acquire::Failed(_)
        ));
    }

    /// A root that is itself a junction is no directory the driver can
    /// hold: a failure, not a refusal (04 lists no such refusal).
    #[test]
    fn a_root_that_is_a_junction_fails() {
        if !driver_here("a_root_that_is_a_junction_fails") {
            return;
        }
        let sandbox = Sandbox::new("acquire-junction");
        let link = sandbox.base.join("j");
        if let Err(reason) = junction(&link, &sandbox.outside()) {
            return not_run("a root that is a junction", &reason);
        }
        let mut driver = driver();
        assert!(matches!(acquire_at(&mut driver, &link), Acquire::Failed(_)));
    }

    /// Whether this process holds the directory `path` open: on Windows an
    /// open with no sharing fails while any other handle is open on it.
    #[cfg(windows)]
    pub(crate) fn held_open(path: &Path) -> bool {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS, which opening a directory needs.
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .custom_flags(0x0200_0000)
            .open(path)
            .is_err()
    }

    /// Whether this process holds the directory `path` open: one of its
    /// descriptors names it, read from `/proc/self/fd` on Linux and from
    /// `lsof` on macOS.
    #[cfg(unix)]
    pub(crate) fn held_open(path: &Path) -> bool {
        let wanted = fs::canonicalize(path).unwrap();
        if let Ok(descriptors) = fs::read_dir("/proc/self/fd") {
            return descriptors
                .filter_map(Result::ok)
                .filter_map(|entry| fs::read_link(entry.path()).ok())
                .any(|target| target == wanted);
        }
        let output = super::windows::output_of(
            std::process::Command::new("lsof").args([
                "-Fn",
                "-p",
                &std::process::id().to_string(),
            ]),
            None,
        )
        .expect("lsof lists the open files");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.strip_prefix('n') == Some(&*wanted.to_string_lossy()))
    }

    /// The identity of the directory driver, and its release: the root is
    /// held while acquired, and its handle is closed by `release`.
    #[test]
    fn identity_and_release() {
        if !driver_here("identity_and_release") {
            return;
        }
        let sandbox = Sandbox::new("release");
        let mut driver = driver();
        assert_eq!(
            driver.identity(Provider::FsDirectory),
            Some(DriverIdentity {
                provider: "@host.fs.directory".to_owned(),
                version: "0.0.2".to_owned(),
            })
        );
        let root = held(&mut driver, &sandbox.r());
        assert!(held_open(&sandbox.r()), "the acquired root is held open");
        assert_eq!(driver.release(root), Ok(()), "the close is reported");
        assert!(
            !held_open(&sandbox.r()),
            "no handle holds the released root"
        );
    }
}
