//! Test-world reductions shared by the executors (05 Limits).
use crate::Value;
use crate::authority::{HostArgument, HostOk, HostReply, Issued};
use crate::external::host::{HostOp, TestWorldOp};

/// The reduction budget of one test item under `m1Default` (05 Limits).
pub const TEST_REDUCTIONS: u64 = 100_000_000;

/// What the limit profile charges an operation of the test world for the
/// call, in reductions (`docs/spec/05-tooling.md`, "Limits"). The data the
/// operation moves is charged one more reduction per byte: the value it
/// delivers to a resource or returns from one. What names the resource, a
/// path or a variable's name, is not moved, and an operation that returns a
/// typed error is charged the call alone.
pub const CALL_CHARGE: u64 = 1_024;

/// The bytes of a length, saturated.
fn byte_count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

/// Bytes delivered by a successful write, excluding the resource name.
pub fn write_bytes(op: HostOp, arguments: &[HostArgument<'_>]) -> u64 {
    match op {
        HostOp::FsWriteFile
        | HostOp::FsWriteText
        | HostOp::IoStdoutText
        | HostOp::IoStdoutBytes
        | HostOp::IoStderrText
        | HostOp::IoStderrBytes => arguments
            .iter()
            .map(|argument| match argument {
                HostArgument::Text(text) => byte_count(text.len()),
                HostArgument::Bytes(bytes) => byte_count(bytes.len()),
                HostArgument::Path(_) | HostArgument::Count(_) => 0,
            })
            .fold(0, u64::saturating_add),
        _ => 0,
    }
}

/// What the reply of a host call is charged: one reduction per byte of the
/// data it returns from a resource, the contents of a read file, the bytes
/// read from a stream, a variable's value, the names of a directory's
/// entries, the program's arguments, or generated random bytes. A typed
/// error, a file's metadata, and a clock's reading move no data.
pub fn reply_charge(op: HostOp, reply: &HostReply) -> u64 {
    let moves = matches!(
        op,
        HostOp::FsReadFile
            | HostOp::FsReadText
            | HostOp::FsReadEntries
            | HostOp::IoStdinText
            | HostOp::IoStdinBytes
            | HostOp::EnvReadVar
            | HostOp::EnvReadArgs
            | HostOp::RandomGenerateBytes
    );
    match reply {
        HostReply::Ok(HostOk::Text(text)) if moves => byte_count(text.len()),
        HostReply::Ok(HostOk::Bytes(bytes)) if moves => byte_count(bytes.len()),
        HostReply::Ok(HostOk::Names(names)) if moves => names
            .iter()
            .map(|name| byte_count(name.len()))
            .fold(0, u64::saturating_add),
        _ => 0,
    }
}

/// The bytes of `value` when it is a `Str`.
fn str_bytes(value: &Value) -> u64 {
    match value {
        Value::Str(text) => byte_count(text.len()),
        _ => 0,
    }
}

/// The bytes of the `Str` values of `entries`, a dictionary's entries; the
/// keys, which name a file or a variable, are not counted.
fn value_bytes(entries: &[(Value, Value)]) -> u64 {
    entries
        .iter()
        .map(|(_, value)| str_bytes(value))
        .fold(0, u64::saturating_add)
}

/// What a member of `TestWorld` is charged before it runs: the call, and
/// one reduction per byte of the values it is given to install, the
/// contents of the files of `directory`, the standard input of `streams`,
/// and the variables' values and the arguments of `environment`; a path or
/// a variable's name is not counted. `arguments` are its labelled arguments
/// in slot order.
pub fn world_charge(op: TestWorldOp, arguments: &[Value]) -> u64 {
    CALL_CHARGE.saturating_add(match (op, arguments) {
        (TestWorldOp::Directory, [Value::Dict(entries), ..]) => value_bytes(entries),
        // The variables' values and the arguments, in whichever slot order.
        (TestWorldOp::Environment, installed) => installed
            .iter()
            .map(|value| match value {
                Value::Dict(entries) => value_bytes(entries),
                Value::List(values) => {
                    values.iter().map(str_bytes).fold(0, u64::saturating_add)
                }
                _ => 0,
            })
            .fold(0, u64::saturating_add),
        (TestWorldOp::Streams, [Value::Str(stdin)]) => byte_count(stdin.len()),
        _ => 0,
    })
}

/// What a member of `TestWorld` is charged for what it issues: one
/// reduction per byte `output` reads from the world's streams.
pub fn issued_charge(issued: &Issued) -> u64 {
    match issued {
        Issued::Output { stdout, stderr } => {
            byte_count(stdout.len()).saturating_add(byte_count(stderr.len()))
        }
        Issued::Grant(_) | Issued::Bundle(_) => 0,
    }
}

/// The amounts the limit profile charges an operation of the test world:
/// 1,024 reductions for the call and one per byte of the data it moves
/// (`docs/spec/05-tooling.md`, "Limits"). Each expectation is written from
/// that sentence.
#[cfg(test)]
mod tests {
    use crate::Value;
    use crate::authority::{GrantToken, HostArgument, HostOk, HostReply, Issued};
    use crate::external::host::{HostOp, TestWorldOp};

    use super::{CALL_CHARGE, issued_charge, reply_charge, world_charge, write_bytes};

    #[test]
    fn a_write_is_charged_the_call_and_each_byte_written() {
        let path = ["notes".to_owned(), "a.txt".to_owned()];
        let text = [HostArgument::Path(&path), HostArgument::Text("hello")];
        assert_eq!(CALL_CHARGE + write_bytes(HostOp::FsWriteText, &text), 1_029);
        let bytes = [HostArgument::Path(&path), HostArgument::Bytes(&[1, 2, 3])];
        assert_eq!(
            CALL_CHARGE + write_bytes(HostOp::FsWriteFile, &bytes),
            1_027
        );
        let empty = [HostArgument::Path(&path), HostArgument::Text("")];
        assert_eq!(
            CALL_CHARGE + write_bytes(HostOp::FsWriteText, &empty),
            1_024
        );
        assert_eq!(
            CALL_CHARGE
                + write_bytes(HostOp::IoStdoutText, &[HostArgument::Text("ab")]),
            1_026
        );
        assert_eq!(
            CALL_CHARGE
                + write_bytes(HostOp::IoStderrBytes, &[HostArgument::Bytes(&[0; 7])]),
            1_031
        );
    }

    #[test]
    fn a_read_is_charged_the_call_and_each_byte_read() {
        let path = ["a.txt".to_owned()];
        let at = [HostArgument::Path(&path)];
        assert_eq!(CALL_CHARGE + write_bytes(HostOp::FsReadText, &at), 1_024);
        let text = HostReply::Ok(HostOk::Text("four".to_owned()));
        assert_eq!(reply_charge(HostOp::FsReadText, &text), 4);
        assert_eq!(reply_charge(HostOp::IoStdinText, &text), 4);
        assert_eq!(reply_charge(HostOp::EnvReadVar, &text), 4);
        let bytes = HostReply::Ok(HostOk::Bytes(vec![0; 9]));
        assert_eq!(reply_charge(HostOp::FsReadFile, &bytes), 9);
        assert_eq!(reply_charge(HostOp::IoStdinBytes, &bytes), 9);
        // A variable's name is no data the call moves; its value is.
        assert_eq!(
            CALL_CHARGE
                + write_bytes(HostOp::EnvReadVar, &[HostArgument::Text("HOME")]),
            1_024
        );
        // A write's reply moves nothing.
        assert_eq!(
            reply_charge(HostOp::FsWriteText, &HostReply::Ok(HostOk::Void)),
            0
        );
    }

    /// R2 of step 22: the data an operation moves is the value it delivers
    /// to a resource or returns from one; what names the resource is not
    /// moved; a typed error is the call alone.
    #[test]
    fn the_data_returned_is_charged_and_the_names_of_resources_are_not() {
        let names =
            HostReply::Ok(HostOk::Names(vec!["a.txt".to_owned(), "bc".to_owned()]));
        assert_eq!(reply_charge(HostOp::FsReadEntries, &names), 7);
        assert_eq!(reply_charge(HostOp::EnvReadArgs, &names), 7);
        let random = HostReply::Ok(HostOk::Bytes(vec![0; 16]));
        assert_eq!(reply_charge(HostOp::RandomGenerateBytes, &random), 16);
        let path = ["dir".to_owned(), "x".to_owned()];
        assert_eq!(
            CALL_CHARGE
                + write_bytes(HostOp::FsReadEntries, &[HostArgument::Path(&path)]),
            1_024
        );
        assert_eq!(
            CALL_CHARGE
                + write_bytes(HostOp::RandomGenerateBytes, &[HostArgument::Count(16)]),
            1_024
        );
        let stat = HostReply::Ok(HostOk::Metadata {
            kind: crate::authority::HostFsKind::File,
            size: 99,
        });
        assert_eq!(reply_charge(HostOp::FsMetadataStat, &stat), 0);
        assert_eq!(
            reply_charge(HostOp::TimeNowWall, &HostReply::Ok(HostOk::I64(5))),
            0
        );
        let error = crate::authority::HostErrorCase::new(
            crate::external::host::HostErrorType::Fs,
            "notFound",
        )
        .map(HostReply::Err);
        assert_eq!(
            error.map(|reply| reply_charge(HostOp::FsReadText, &reply)),
            Some(0)
        );
    }

    #[test]
    fn a_member_of_the_world_is_charged_the_call_and_the_data_it_places() {
        let files = Value::Dict(vec![
            (Value::Str("a".to_owned()), Value::Str("xyz".to_owned())),
            (Value::Str("b".to_owned()), Value::Str("hi".to_owned())),
        ]);
        assert_eq!(world_charge(TestWorldOp::Directory, &[files]), 1_029);
        assert_eq!(
            world_charge(TestWorldOp::Streams, &[Value::Str("in".to_owned())]),
            1_026
        );
        assert_eq!(world_charge(TestWorldOp::Clocks, &[]), 1_024);
        // R3: the variables' values and the arguments are installed; the
        // variables' names are not.
        let variables = Value::Dict(vec![(
            Value::Str("HOME".to_owned()),
            Value::Str("/h".to_owned()),
        )]);
        let arguments = Value::List(vec![
            Value::Str("one".to_owned()),
            Value::Str("ab".to_owned()),
        ]);
        assert_eq!(
            world_charge(TestWorldOp::Environment, &[arguments, variables]),
            1_024 + 2 + 5
        );
        assert_eq!(
            issued_charge(&Issued::Output {
                stdout: b"out".to_vec(),
                stderr: b"e".to_vec(),
            }),
            4
        );
        assert_eq!(issued_charge(&Issued::Grant(GrantToken::new(1, 2, 0))), 0);
    }
}
