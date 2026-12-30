//! One expectation per request. Only the fixtures named in Fixture may
//! select a single driver. See M2 evidence 16 for uninjectable OS faults.
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use vibra_host::broker::Context;
use vibra_host::driver::{Acquire, Driver, Resolved};
use vibra_host::recipe::{Limits, PROVIDERS, Provider};
use vibra_host::system::{Input, Output, SystemDriver, SystemInputs, Variables};
use vibra_host::trace::{Event, GrantOrigin, Phase, argument_bytes, result_bytes};
use vibra_host::world::{HostWorld, WORLD_FORMAT, WorldDriver};
use vibra_ir::authority::{
    GrantToken, HostArgument, HostContext, HostFault, HostFsKind, HostOk, HostReply,
    HostRequest,
};
use vibra_ir::external::host::HostOp;

use crate::broker::{files, invocations, limit, read, restrict, sub, unit};
use crate::fs::on_disk::{Sandbox, held_open};
use crate::support::{VOID, bytes, entity, err, granted, names, suffix, text};
use crate::system::{Behaviour, Sink, Source, not_unicode, resolved};
use crate::trace::header;
use crate::world::{decoded, directory, files_rule, root_grant, run, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fixture {
    Standard,
    BadInput,
    ReadOnly,
    // System only. Virtual names have no native length bound, virtual
    // strings are Unicode and virtual streams cannot fail. The virtual
    // tree has neither hard links nor OS permissions.
    HardLink,
    Unwritable,
    LongName,
    NonUnicode,
    ReadFailure,
    BrokenPipe,
    PartialWrite,
    // World only. The process clock cannot be set to the last tick.
    LastTick,
}

struct Row<'a> {
    op: HostOp,
    args: Vec<HostArgument<'a>>,
    fixture: Fixture,
    limits: Limits,
    reply: HostReply,
    event: bool,
}

impl<'a> Row<'a> {
    fn new(op: HostOp, args: Vec<HostArgument<'a>>, reply: HostReply) -> Self {
        Self {
            op,
            args,
            fixture: Fixture::Standard,
            limits: Limits::default(),
            reply,
            event: true,
        }
    }

    fn with(mut self, fixture: Fixture) -> Self {
        self.fixture = fixture;
        self
    }

    fn refused(mut self) -> Self {
        self.event = false;
        self
    }

    fn provider(&self) -> Provider {
        PROVIDERS
            .iter()
            .find(|p| p.grant_types.contains(&self.op.interface()))
            .unwrap()
            .provider
    }
}

#[test]
fn driver_vectors() {
    use HostArgument::{Bytes, Count, Path, Text};
    use HostOp::*;
    let file = names(&["a.txt"]);
    let raw = names(&["raw.bin"]);
    let missing = names(&["missing"]);
    let absent_parent = names(&["missing", "a"]);
    let below_file = names(&["a.txt", "b"]);
    let long = ["a".repeat(300)];
    let mut rows = vec![
        Row::new(IoStdinBytes, vec![Count(2)], bytes(b"x\n")),
        Row::new(IoStdinText, vec![Count(8)], text("x\ny")),
        Row::new(IoStdoutText, vec![Text("é\n")], VOID),
        Row::new(IoStdoutBytes, vec![Bytes(&[0, 255])], VOID),
        Row::new(IoStderrText, vec![Text("é\n")], VOID),
        Row::new(IoStderrBytes, vec![Bytes(&[0, 255])], VOID),
        Row::new(FsReadFile, vec![Path(&raw)], bytes(&[0, 255])),
        Row::new(FsReadText, vec![Path(&file)], text("hello")),
        Row::new(
            FsReadEntries,
            vec![Path(&[])],
            HostReply::Ok(HostOk::Names(names(&["a.txt", "raw.bin"]))),
        ),
        Row::new(
            FsMetadataStat,
            vec![Path(&file)],
            HostReply::Ok(HostOk::Metadata {
                kind: HostFsKind::File,
                size: 5,
            }),
        ),
        Row::new(FsWriteFile, vec![Path(&missing), Bytes(&[0, 255])], VOID),
        Row::new(FsWriteText, vec![Path(&file), Text("é\n")], VOID),
        Row::new(EnvReadVar, vec![Text("HOME")], text("/home/vibra")),
        Row::new(
            EnvReadArgs,
            vec![],
            HostReply::Ok(HostOk::Names(names(&["/notes"]))),
        ),
        Row::new(
            TimeNowWall,
            vec![],
            HostReply::Ok(HostOk::I64(1_700_000_000_000_000_000)),
        ),
        Row::new(TimeNowMonotonic, vec![], HostReply::Ok(HostOk::U64(0))),
        Row::new(RandomGenerateBytes, vec![Count(3)], bytes(&[149, 110, 235])),
    ];
    for op in HostOp::ALL {
        assert_eq!(
            rows.iter().filter(|r| r.op == op).count(),
            1,
            "{op:?} success"
        );
    }
    for provider in PROVIDERS {
        assert!(
            rows.iter().any(|r| r.provider() == provider.provider),
            "{provider:?}"
        );
    }

    // Every operation also runs with an exhausted invocation budget.
    for i in 0..rows.len() {
        let op = rows[i].op;
        let mut limited =
            Row::new(op, rows[i].args.clone(), err(op, "limitExceeded")).refused();
        limited.limits.invocations = Some(0);
        rows.push(limited);
        match op {
            IoStdoutBytes | IoStdoutText | IoStderrBytes | IoStderrText => {
                for (fixture, case) in [
                    (Fixture::BrokenPipe, "closed"),
                    (Fixture::PartialWrite, "other"),
                ] {
                    rows.push(
                        Row::new(op, rows[i].args.clone(), err(op, case)).with(fixture),
                    );
                }
            }
            IoStdinBytes | IoStdinText => rows.push(
                Row::new(op, vec![Count(8)], err(op, "other"))
                    .with(Fixture::ReadFailure),
            ),
            EnvReadVar | EnvReadArgs => rows.push(
                Row::new(op, rows[i].args.clone(), err(op, "notUnicode"))
                    .with(Fixture::NonUnicode),
            ),
            FsReadFile | FsReadText | FsMetadataStat | FsReadEntries | FsWriteText
            | FsWriteFile => {
                let writing = matches!(op, FsWriteText | FsWriteFile);
                let failure = |at, case| {
                    let mut args = rows[i].args.clone();
                    args[0] = Path(at);
                    Row::new(op, args, err(op, case))
                };
                let absent = failure(
                    if writing { &absent_parent } else { &missing },
                    "notFound",
                );
                let below = failure(&below_file, "notADirectory");
                let invalid = failure(&long, "invalidPath").with(Fixture::LongName);
                let wrong = match op {
                    FsMetadataStat => None,
                    FsReadEntries => Some(failure(&file, "notADirectory")),
                    _ => Some(failure(&[], "notAFile")),
                };

                if writing {
                    let linked = failure(&file, "denied").with(Fixture::HardLink);
                    let unwritable =
                        failure(&file, "permissionDenied").with(Fixture::Unwritable);
                    rows.extend([linked, unwritable]);
                }
                rows.extend([absent, below, invalid]);
                rows.extend(wrong);
            }
            TimeNowWall | TimeNowMonotonic | RandomGenerateBytes => {}
        }
    }
    rows.extend([
        Row::new(IoStdinText, vec![Count(8)], err(IoStdinText, "invalidText"))
            .with(Fixture::BadInput),
        Row::new(IoStdinText, vec![Count(3)], err(IoStdinText, "unsupported"))
            .refused(),
        Row::new(
            EnvReadVar,
            vec![Text("ABSENT")],
            err(EnvReadVar, "notPresent"),
        ),
        Row::new(FsReadText, vec![Path(&raw)], err(FsReadText, "invalidText")),
        Row::new(
            FsWriteText,
            vec![Path(&file), Text("x")],
            err(FsWriteText, "denied"),
        )
        .with(Fixture::ReadOnly)
        .refused(),
        Row::new(
            TimeNowMonotonic,
            vec![],
            HostReply::Ok(HostOk::U64(u64::MAX)),
        )
        .with(Fixture::LastTick),
    ]);
    assert!(rows.iter().all(|row| {
        PROVIDERS
            .iter()
            .filter(|p| p.grant_types.contains(&row.op.interface()))
            .count()
            == 1
    }));
    for (index, row) in rows.iter().enumerate() {
        let label =
            format!("row {index} {:?} {:?} {:?}", row.op, row.fixture, row.args);
        let world = match row.fixture {
            Fixture::BadInput => decoded(
                "{format = @hostWorld.v2 stdin = {kind = @bytes values = [255u8]}}",
            ),
            Fixture::LastTick => decoded(
                "{format = @hostWorld.v2 clock = {monotonic = 18446744073709551615u64 step = 1u64}}",
            ),
            _ => w(),
        };
        match row.fixture {
            Fixture::Standard
            | Fixture::ReadOnly
            | Fixture::BadInput
            | Fixture::LastTick => {
                let mut driver = WorldDriver::new(&world);
                exercise(row, &mut driver, None, &format!("{label} world"));
                let output = driver.output();
                check_output(
                    row,
                    output.stdout,
                    output.stderr,
                    &format!("{label} world"),
                );
            }
            Fixture::HardLink
            | Fixture::Unwritable
            | Fixture::LongName
            | Fixture::NonUnicode
            | Fixture::ReadFailure
            | Fixture::BrokenPipe
            | Fixture::PartialWrite => {}
        }
        if row.fixture != Fixture::LastTick {
            on_system(row, &world, &format!("{label} system"));
        }
    }
}

fn on_system(row: &Row<'_>, world: &HostWorld, label: &str) {
    let tree = Sandbox::new("vectors");
    let root = tree.r();
    for (path, data) in world.filesystem().files() {
        fs::write(root.join(&path[1]), data).unwrap();
    }
    let target = root.join("a.txt");
    if row.fixture == Fixture::HardLink {
        fs::hard_link(&target, tree.r().with_file_name("alias")).unwrap();
    }
    let original = if row.fixture == Fixture::Unwritable {
        let permissions = target.metadata().unwrap().permissions();
        let mut locked = permissions.clone();
        locked.set_readonly(true);
        fs::set_permissions(&target, locked).unwrap();
        match fs::OpenOptions::new().write(true).open(&target) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {}
            Ok(_) => {
                fs::set_permissions(&target, permissions).unwrap();
                eprintln!("NOT RUN {label} process can write read-only files");
                return;
            }
            Err(e) => panic!("{label} preparing permissions: {e}"),
        }
        Some(permissions)
    } else {
        None
    };
    let source = if row.fixture == Fixture::ReadFailure {
        Source::failing()
    } else {
        Source::file(world.stdin())
    };
    let behaviour = match row.fixture {
        Fixture::BrokenPipe => Behaviour::Broken,
        Fixture::PartialWrite => Behaviour::Partial(1),
        _ => Behaviour::Accept,
    };
    let stdout = Sink::scripted(&[behaviour]);
    let stderr = Sink::scripted(&[behaviour]);
    let mut inputs = SystemInputs {
        stdin: Input::Replaced(Box::new(source)),
        stdout: Output::Replaced(Box::new(stdout.clone())),
        stderr: Output::Replaced(Box::new(stderr.clone())),
        arguments: world.args().iter().map(Into::into).collect(),
        variables: Variables::Fixed(
            world
                .env()
                .iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        ),
    };
    if row.fixture == Fixture::NonUnicode {
        inputs.arguments = vec![not_unicode()];
        inputs.variables = Variables::Fixed(vec![("HOME".into(), not_unicode())]);
    }
    let mut driver = SystemDriver::new(inputs);
    exercise(row, &mut driver, Some(root.to_str().unwrap()), label);
    if let Some(permissions) = original {
        fs::set_permissions(&target, permissions).unwrap();
    }
    check_output(row, &stdout.held(), &stderr.held(), label);
    if row.provider() == Provider::FsDirectory {
        let changed = row.reply == VOID;
        let expected = if changed && row.op == HostOp::FsWriteText {
            "é\n"
        } else {
            "hello"
        };
        assert_eq!(
            fs::read(root.join("a.txt")).unwrap(),
            expected.as_bytes(),
            "{label} replacement"
        );
        if changed && row.op == HostOp::FsWriteFile {
            assert_eq!(
                fs::read(root.join("missing")).unwrap(),
                [0, 255],
                "{label} creation"
            );
        } else {
            assert!(
                !root.join("missing").try_exists().unwrap(),
                "{label} unexpected creation"
            );
        }
    }
}

fn check_output(row: &Row<'_>, stdout: &[u8], stderr: &[u8], label: &str) {
    let payload: &[u8] = match row.args.first() {
        Some(HostArgument::Text(s)) => s.as_bytes(),
        Some(HostArgument::Bytes(b)) => b,
        _ => &[],
    };
    let sent = if row.reply == VOID {
        payload
    } else if row.fixture == Fixture::PartialWrite {
        &payload[..1]
    } else {
        &[]
    };
    let expected = match row.provider() {
        Provider::IoStdout => (sent, &[][..]),
        Provider::IoStderr => (&[][..], sent),
        _ => (&[][..], &[][..]),
    };
    assert_eq!((stdout, stderr), expected, "{label} stdout/stderr");
}

fn wall() -> i128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as i128
}

fn exercise(row: &Row<'_>, driver: &mut dyn Driver, root: Option<&str>, label: &str) {
    let provider = row.provider();
    let resource = if provider == Provider::FsDirectory {
        Resolved::Directory {
            path: root.unwrap_or("/notes").to_owned(),
        }
    } else {
        resolved(provider)
    };
    let Acquire::Acquired(id) = driver.acquire(provider, &resource) else {
        panic!("{label} acquire")
    };
    let mut cx = Context::new(driver, header());
    let policy = (row.fixture == Fixture::ReadOnly)
        .then(|| files_rule("@read", crate::support::ANY_NAME));
    let grant = root_grant(&mut cx, row.op.interface(), id, policy, None, row.limits);
    let mut previous = None;
    let twice =
        row.op == HostOp::TimeNowMonotonic && matches!(row.reply, HostReply::Ok(_));
    for index in 0..=usize::from(twice) {
        let start = wall();
        let result = cx
            .host(HostRequest {
                op: row.op,
                grant,
                arguments: &row.args,
                invocation: index as u64 + 2,
                parent: Some(1),
                origin: None,
                room: u64::MAX,
            })
            .unwrap_or_else(|fault| panic!("{label} fault {fault:?}"));
        let expected = match (root, &row.reply, &result.reply) {
            (
                Some(_),
                HostReply::Ok(HostOk::I64(_)),
                HostReply::Ok(HostOk::I64(value)),
            ) => {
                assert!(
                    (start..=wall()).contains(&i128::from(*value)),
                    "{label} wall nanoseconds {value}"
                );
                result.reply.clone()
            }
            (
                Some(_),
                HostReply::Ok(HostOk::U64(_)),
                HostReply::Ok(HostOk::U64(value)),
            ) => {
                assert!(
                    previous.is_none_or(|last| *value >= last),
                    "{label} monotonic"
                );
                previous = Some(*value);
                result.reply.clone()
            }
            (
                Some(_),
                HostReply::Ok(HostOk::Bytes(expected)),
                HostReply::Ok(HostOk::Bytes(actual)),
            ) if row.op == HostOp::RandomGenerateBytes => {
                assert_eq!(actual.len(), expected.len(), "{label} random length");
                result.reply.clone()
            }
            (None, _, _) if index == 1 && row.fixture == Fixture::LastTick => {
                err(row.op, "unavailable")
            }
            (None, _, _) if index == 1 => HostReply::Ok(HostOk::U64(1000)),
            _ => row.reply.clone(),
        };
        assert_eq!(result.reply, expected, "{label} reply {index}");
        assert_eq!(result.receipt.is_some(), row.event, "{label} receipt");
        assert_eq!(cx.trace().events.len(), index, "{label} before commit");
        if let Some(receipt) = result.receipt {
            cx.commit(receipt).unwrap();
        }
        assert_eq!(
            cx.trace().events.len(),
            index + usize::from(row.event),
            "{label} event count"
        );
        if row.event {
            let Event::Host(event) = &cx.trace().events[index] else {
                panic!("{label} event kind")
            };
            let library = header().library;
            assert_eq!(event.invocation, index as u64 + 2, "{label} invocation");
            assert_eq!(event.parent, Some(1), "{label} parent");
            assert_eq!(event.phase, Phase::Entry, "{label} phase");
            assert_eq!(event.origin, None, "{label} origin");
            assert_eq!(event.op, row.op, "{label} op");
            assert_eq!(
                event.driver.provider,
                if root.is_some() {
                    provider.atom()
                } else {
                    WORLD_FORMAT
                },
                "{label} provider"
            );
            assert_eq!(event.driver.version, "0.0.2", "{label} version");
            assert_eq!(
                event.grant.issued_by,
                GrantOrigin::TestWorld,
                "{label} issuedBy"
            );
            assert_eq!(event.grant.root, 1, "{label} root");
            assert_eq!(event.grant.policy, "", "{label} policy");
            assert_eq!(
                event.grant.rights,
                entity(row.op.interface()),
                "{label} rights"
            );
            assert_eq!(event.grant.limits, None, "{label} limits");
            assert_eq!(
                event.args,
                row.args
                    .iter()
                    .map(|a| argument_bytes(a, &library))
                    .collect::<Vec<_>>(),
                "{label} args"
            );
            assert_eq!(
                event.result,
                result_bytes(row.op, &expected, &library).unwrap(),
                "{label} result"
            );
        }
    }
    if row.op == HostOp::IoStdinText && row.reply == err(row.op, "unsupported") {
        assert_eq!(
            run(&mut cx, row.op, grant, &[HostArgument::Count(8)]),
            Ok((text("x\ny"), true)),
            "{label} clean retry"
        );
    }
    // A successful write must be visible through a new grant over the
    // same resource, including when the filesystem lives only in memory.
    if row.reply == VOID && provider == Provider::FsDirectory {
        let [path, payload] = row.args.as_slice() else {
            panic!("{label} write arguments")
        };
        let expected = match payload {
            HostArgument::Bytes(b) => bytes(b),
            HostArgument::Text(t) => bytes(t.as_bytes()),
            _ => panic!("{label} write payload"),
        };
        let op = HostOp::FsReadFile;
        let reader =
            root_grant(&mut cx, op.interface(), id, None, None, Limits::default());
        assert_eq!(
            run(&mut cx, op, reader, &[*path]),
            Ok((expected, true)),
            "{label} read back"
        );
    }
}

fn reader(cx: &mut Context<'_>, id: vibra_host::driver::ResourceId) -> GrantToken {
    root_grant(
        cx,
        HostOp::FsReadText.interface(),
        id,
        Some(files_rule("@read", &suffix(".txt"))),
        None,
        Limits {
            invocations: Some(2),
            ..Limits::default()
        },
    )
}

#[test]
fn system_grants() {
    let tree = Sandbox::new("grants");
    let root = tree.r();
    fs::create_dir(root.join("d")).unwrap();
    fs::write(root.join("d/a.txt"), "inside").unwrap();
    fs::write(root.join("d/a.bin"), "other").unwrap();
    fs::write(root.join("a.txt"), "outside").unwrap();
    let mut driver = SystemDriver::new(SystemInputs::process(vec![]));
    let id = directory(&mut driver, root.to_str().unwrap());
    let mut cx = Context::new(&mut driver, header());
    let parent = reader(&mut cx, id);
    let mut second = SystemDriver::new(SystemInputs::process(vec![]));
    let other = directory(&mut second, root.to_str().unwrap());
    let mut there = Context::new(&mut second, header());
    let foreign = reader(&mut there, other);
    let forged = GrantToken::new(parent.context(), 99, parent.generation());
    for invalid in [foreign, forged] {
        assert!(matches!(
            read(&mut cx, invalid, &["a.txt"]),
            Err(HostFault::InvalidHostValue(_))
        ));
    }
    assert!(cx.trace().events.is_empty());
    assert_eq!(
        read(&mut cx, parent, &["a.txt"]),
        Ok((text("outside"), true))
    );
    let child = granted(sub(&mut cx, parent, &["d"]));
    let broad = granted(restrict(
        &mut cx,
        child,
        &files(&[], &["read"], unit("anyName")),
    ));
    let sibling = limit(&mut cx, child, invocations(Some(99)));
    assert_eq!(
        read(&mut cx, broad, &["a.bin"]),
        Ok((err(HostOp::FsReadText, "denied"), false))
    );
    assert_eq!(read(&mut cx, broad, &["a.txt"]), Ok((text("inside"), true)));
    for exhausted in [sibling, parent] {
        assert_eq!(
            read(&mut cx, exhausted, &["a.txt"]),
            Ok((err(HostOp::FsReadText, "limitExceeded"), false))
        );
    }
    cx.release_for_tests(id).unwrap();
    for stale in [parent, child, broad, sibling] {
        assert!(matches!(
            read(&mut cx, stale, &["a.txt"]),
            Err(HostFault::InvalidHostValue(_))
        ));
    }
    assert_eq!(cx.trace().events.len(), 2);
}

#[test]
fn system_handles() {
    let tree = Sandbox::new("handles");
    let root = tree.r();
    fs::create_dir_all(root.join("d/e")).unwrap();
    fs::write(root.join("d/e/a"), "ok").unwrap();
    let mut driver = SystemDriver::new(SystemInputs::process(vec![]));
    let id = directory(&mut driver, root.to_str().unwrap());
    let mut cx = Context::new(&mut driver, header());
    let grant = root_grant(
        &mut cx,
        HostOp::FsReadText.interface(),
        id,
        None,
        None,
        Limits::default(),
    );
    let check = || {
        assert!(held_open(&root));
        assert!(!held_open(&root.join("d")));
        assert!(!held_open(&root.join("d/e")));
    };
    assert_eq!(
        read(&mut cx, grant, &["d", "e", "a"]),
        Ok((text("ok"), true))
    );
    check();
    assert_eq!(
        read(&mut cx, grant, &["d", "missing", "a"]),
        Ok((err(HostOp::FsReadText, "notFound"), true))
    );
    check();
    assert_eq!(
        read(&mut cx, grant, &["d", "e", "a"]),
        Ok((text("ok"), true))
    );
    cx.release_for_tests(id).unwrap();
    assert!(!held_open(&root));
}
