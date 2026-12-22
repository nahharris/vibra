//! The numbers of the boundary between generated code and the runtime, beside
//! the version they belong to.

use vibra_nexus_bridge as bridge;

/// Every number an object holds that the runtime reads, as this version of the
/// boundary writes it. The table is literal: an object built with the numbers
/// of one table and an archive built with those of another disagree without an
/// error, so the two must not have one version.
const NUMBERS: &[(&str, u32)] = &[
    ("ABI_VERSION", 27),
    // The statuses.
    ("STATUS_CONTINUE", 0),
    ("STATUS_DONE", 1),
    ("STATUS_TRAP", 2),
    ("STATUS_EXHAUSTED", 3),
    ("STATUS_WAIT", 4),
    ("STATUS_PROCEED", 5),
    ("STATUS_FAILED", 6),
    ("STATUS_REDUCTIONS", 7),
    // The traps.
    ("@runtime.invalidCheckedProgram", 1),
    ("@runtime.invalidHostValue", 2),
    // The kinds of a constant.
    ("CONSTANT_STR", 0),
    ("CONSTANT_BYTES", 1),
    ("CONSTANT_ATOM", 2),
    // The classes of a scalar.
    ("CLASS_I32", 0),
    ("CLASS_I64", 1),
    ("CLASS_F32", 2),
    ("CLASS_F64", 3),
    // The kinds of an object.
    ("KIND_TUPLE", 0),
    ("KIND_LIST", 1),
    ("KIND_RECORD", 2),
    ("KIND_VARIANT", 3),
    ("KIND_WRAPPER", 4),
    ("KIND_INTERFACE", 5),
    // The operations of `nexus_op`, and the parts of the code of one at an
    // integer type.
    ("OP_I64_ADD", 0),
    ("OP_I64_SUB", 1),
    ("OP_I64_EQ", 2),
    ("OP_I64_LT_S", 3),
    ("OP_INT_ADD", 4),
    ("OP_INT_SUB", 5),
    ("OP_INT_MUL", 6),
    ("OP_INT_DIV", 7),
    ("OP_INT_REM", 8),
    ("OP_INT_SHIFT_LEFT", 9),
    ("OP_INT_SHIFT_RIGHT", 10),
    ("OP_INT_EQUAL", 11),
    ("OP_INT_LESS", 12),
    ("OP_INT_TYPE_SHIFT", 8),
    ("INT_TYPE_I8", 0),
    ("INT_TYPE_I16", 1),
    ("INT_TYPE_I32", 2),
    ("INT_TYPE_I64", 3),
    ("INT_TYPE_U8", 4),
    ("INT_TYPE_U16", 5),
    ("INT_TYPE_U32", 6),
    ("INT_TYPE_U64", 7),
    // The rows of `nexus_intrinsic`, by position.
    ("fs.validNames", 0),
    ("u8.equal", 1),
    ("assert.true", 2),
    ("assert.false", 3),
    ("assert.equal", 4),
    // The plain integer rows, added at 10.
    ("i8.add", 5),
    ("i8.sub", 6),
    ("i8.mul", 7),
    ("i8.neg", 8),
    ("i8.shiftLeft", 9),
    ("i8.shiftRight", 10),
    ("i8.equal", 11),
    ("i8.compare", 12),
    ("i16.add", 13),
    ("i16.sub", 14),
    ("i16.mul", 15),
    ("i16.neg", 16),
    ("i16.shiftLeft", 17),
    ("i16.shiftRight", 18),
    ("i16.equal", 19),
    ("i16.compare", 20),
    ("i32.add", 21),
    ("i32.sub", 22),
    ("i32.mul", 23),
    ("i32.neg", 24),
    ("i32.shiftLeft", 25),
    ("i32.shiftRight", 26),
    ("i32.equal", 27),
    ("i32.compare", 28),
    ("i64.add", 29),
    ("i64.sub", 30),
    ("i64.mul", 31),
    ("i64.neg", 32),
    ("i64.shiftLeft", 33),
    ("i64.shiftRight", 34),
    ("i64.equal", 35),
    ("i64.compare", 36),
    ("u8.add", 37),
    ("u8.sub", 38),
    ("u8.mul", 39),
    ("u8.shiftLeft", 40),
    ("u8.shiftRight", 41),
    ("u8.compare", 42),
    ("u16.add", 43),
    ("u16.sub", 44),
    ("u16.mul", 45),
    ("u16.shiftLeft", 46),
    ("u16.shiftRight", 47),
    ("u16.equal", 48),
    ("u16.compare", 49),
    ("u32.add", 50),
    ("u32.sub", 51),
    ("u32.mul", 52),
    ("u32.shiftLeft", 53),
    ("u32.shiftRight", 54),
    ("u32.equal", 55),
    ("u32.compare", 56),
    ("u64.add", 57),
    ("u64.sub", 58),
    ("u64.mul", 59),
    ("u64.shiftLeft", 60),
    ("u64.shiftRight", 61),
    ("u64.equal", 62),
    ("u64.compare", 63),
    ("i8.addChecked", 64),
    ("i8.subChecked", 65),
    ("i8.mulChecked", 66),
    ("i8.divChecked", 67),
    ("i8.remChecked", 68),
    ("i8.negChecked", 69),
    ("i8.shiftLeftChecked", 70),
    ("i8.shiftRightChecked", 71),
    ("i16.addChecked", 72),
    ("i16.subChecked", 73),
    ("i16.mulChecked", 74),
    ("i16.divChecked", 75),
    ("i16.remChecked", 76),
    ("i16.negChecked", 77),
    ("i16.shiftLeftChecked", 78),
    ("i16.shiftRightChecked", 79),
    ("i32.addChecked", 80),
    ("i32.subChecked", 81),
    ("i32.mulChecked", 82),
    ("i32.divChecked", 83),
    ("i32.remChecked", 84),
    ("i32.negChecked", 85),
    ("i32.shiftLeftChecked", 86),
    ("i32.shiftRightChecked", 87),
    ("i64.addChecked", 88),
    ("i64.subChecked", 89),
    ("i64.mulChecked", 90),
    ("i64.divChecked", 91),
    ("i64.remChecked", 92),
    ("i64.negChecked", 93),
    ("i64.shiftLeftChecked", 94),
    ("i64.shiftRightChecked", 95),
    ("u8.addChecked", 96),
    ("u8.subChecked", 97),
    ("u8.mulChecked", 98),
    ("u8.divChecked", 99),
    ("u8.remChecked", 100),
    ("u8.shiftLeftChecked", 101),
    ("u8.shiftRightChecked", 102),
    ("u16.addChecked", 103),
    ("u16.subChecked", 104),
    ("u16.mulChecked", 105),
    ("u16.divChecked", 106),
    ("u16.remChecked", 107),
    ("u16.shiftLeftChecked", 108),
    ("u16.shiftRightChecked", 109),
    ("u32.addChecked", 110),
    ("u32.subChecked", 111),
    ("u32.mulChecked", 112),
    ("u32.divChecked", 113),
    ("u32.remChecked", 114),
    ("u32.shiftLeftChecked", 115),
    ("u32.shiftRightChecked", 116),
    ("u64.addChecked", 117),
    ("u64.subChecked", 118),
    ("u64.mulChecked", 119),
    ("u64.divChecked", 120),
    ("u64.remChecked", 121),
    ("u64.shiftLeftChecked", 122),
    ("u64.shiftRightChecked", 123),
    // The list rows, added at 13.
    ("list.length", 124),
    ("list.append", 125),
    ("list.concat", 126),
    ("list.slice", 127),
    // The integer conversions, added at 14.
    ("i8.toI16", 128),
    ("i8.toI32", 129),
    ("i8.toI64", 130),
    ("i8.toU8", 131),
    ("i8.toU16", 132),
    ("i8.toU32", 133),
    ("i8.toU64", 134),
    ("i16.toI8", 135),
    ("i16.toI32", 136),
    ("i16.toI64", 137),
    ("i16.toU8", 138),
    ("i16.toU16", 139),
    ("i16.toU32", 140),
    ("i16.toU64", 141),
    ("i32.toI8", 142),
    ("i32.toI16", 143),
    ("i32.toI64", 144),
    ("i32.toU8", 145),
    ("i32.toU16", 146),
    ("i32.toU32", 147),
    ("i32.toU64", 148),
    ("i64.toI8", 149),
    ("i64.toI16", 150),
    ("i64.toI32", 151),
    ("i64.toU8", 152),
    ("i64.toU16", 153),
    ("i64.toU32", 154),
    ("i64.toU64", 155),
    ("u8.toI8", 156),
    ("u8.toI16", 157),
    ("u8.toI32", 158),
    ("u8.toI64", 159),
    ("u8.toU16", 160),
    ("u8.toU32", 161),
    ("u8.toU64", 162),
    ("u16.toI8", 163),
    ("u16.toI16", 164),
    ("u16.toI32", 165),
    ("u16.toI64", 166),
    ("u16.toU8", 167),
    ("u16.toU32", 168),
    ("u16.toU64", 169),
    ("u32.toI8", 170),
    ("u32.toI16", 171),
    ("u32.toI32", 172),
    ("u32.toI64", 173),
    ("u32.toU8", 174),
    ("u32.toU16", 175),
    ("u32.toU64", 176),
    ("u64.toI8", 177),
    ("u64.toI16", 178),
    ("u64.toI32", 179),
    ("u64.toI64", 180),
    ("u64.toU8", 181),
    ("u64.toU16", 182),
    ("u64.toU32", 183),
    ("str.equal", 184),
    // The float rows, added at 17.
    ("f32.add", 185),
    ("f32.sub", 186),
    ("f32.mul", 187),
    ("f32.div", 188),
    ("f32.neg", 189),
    ("f32.equal", 190),
    ("f32.compareTotal", 191),
    ("f64.add", 192),
    ("f64.sub", 193),
    ("f64.mul", 194),
    ("f64.div", 195),
    ("f64.neg", 196),
    ("f64.equal", 197),
    ("f64.compareTotal", 198),
    // The byte rows, added at 18.
    ("bytes.concat", 199),
    ("bytes.equal", 200),
    ("bytes.fromList", 201),
    ("bytes.length", 202),
    ("bytes.slice", 203),
    ("bytes.toList", 204),
    // The dictionary row, added at 21.
    ("dict.entries", 205),
    // The character and text rows, added at 23.
    ("char.toU32", 206),
    ("char.fromU32", 207),
    ("i8.toStr", 208),
    ("i8.parse", 209),
    ("i16.toStr", 210),
    ("i16.parse", 211),
    ("i32.toStr", 212),
    ("i32.parse", 213),
    ("i64.toStr", 214),
    ("i64.parse", 215),
    ("u8.toStr", 216),
    ("u8.parse", 217),
    ("u16.toStr", 218),
    ("u16.parse", 219),
    ("u32.toStr", 220),
    ("u32.parse", 221),
    ("u64.toStr", 222),
    ("u64.parse", 223),
    ("f32.toStr", 224),
    ("f32.parse", 225),
    ("f64.toStr", 226),
    ("f64.parse", 227),
    ("grant.limit", 228),
    ("grant.restrict", 229),
    ("grant.sub", 230),
    // The text rows, added at 25.
    ("str.concat", 231),
    ("str.length", 232),
    ("str.slice", 233),
    ("str.toChars", 234),
    ("str.fromChars", 235),
    ("str.toUtf8", 236),
    ("str.fromUtf8", 237),
    // The steps of `Iter`, added at 26.
    ("list.next", 238),
    ("dict.next", 239),
    // The operations of `nexus_host`, by position.
    ("io.stdinText", 0),
    ("io.stdinBytes", 1),
    ("io.stdoutText", 2),
    ("io.stdoutBytes", 3),
    ("io.stderrText", 4),
    ("io.stderrBytes", 5),
    ("fs.readFile", 6),
    ("fs.readText", 7),
    ("fs.readEntries", 8),
    ("fs.writeFile", 9),
    ("fs.writeText", 10),
    ("env.readVar", 11),
    ("env.readArgs", 12),
    ("random.generateBytes", 13),
    ("time.nowWall", 14),
    ("time.nowMonotonic", 15),
    ("fs.metadataStat", 16),
    // Separate harness-only nexus_world table, zero binds the test root.
    ("testWorld.directory", 1),
    ("testWorld.streams", 2),
    ("testWorld.environment", 3),
    ("testWorld.clocks", 4),
    ("testWorld.random", 5),
    ("testWorld.output", 6),
];

/// The named constants of the bridge, each with the name it has there.
macro_rules! named {
    ($($name:ident)*) => { [$((stringify!($name), bridge::$name)),*] };
}

/// The numbers of the sources, in the order of [`NUMBERS`].
fn numbers() -> Vec<(String, u32)> {
    let constants = |found: &[(&str, u32)]| {
        found
            .iter()
            .map(|(name, number)| ((*name).to_owned(), *number))
            .collect::<Vec<_>>()
    };
    let positions = |symbols: Vec<String>| symbols.into_iter().zip(0..);
    let mut numbers = constants(&named!(
        ABI_VERSION STATUS_CONTINUE STATUS_DONE STATUS_TRAP STATUS_EXHAUSTED
        STATUS_WAIT STATUS_PROCEED STATUS_FAILED STATUS_REDUCTIONS
    ));
    numbers.extend(
        vibra_ir::Trap::ALL
            .map(|trap| (trap.atom().to_owned(), bridge::trap_number(trap))),
    );
    numbers.extend(constants(&named!(
        CONSTANT_STR CONSTANT_BYTES CONSTANT_ATOM
        CLASS_I32 CLASS_I64 CLASS_F32 CLASS_F64
        KIND_TUPLE KIND_LIST KIND_RECORD KIND_VARIANT KIND_WRAPPER KIND_INTERFACE
        OP_I64_ADD OP_I64_SUB OP_I64_EQ OP_I64_LT_S
        OP_INT_ADD OP_INT_SUB OP_INT_MUL OP_INT_DIV OP_INT_REM
        OP_INT_SHIFT_LEFT OP_INT_SHIFT_RIGHT OP_INT_EQUAL OP_INT_LESS
        OP_INT_TYPE_SHIFT
        INT_TYPE_I8 INT_TYPE_I16 INT_TYPE_I32 INT_TYPE_I64
        INT_TYPE_U8 INT_TYPE_U16 INT_TYPE_U32 INT_TYPE_U64
    )));
    let rows = bridge::INTRINSICS.iter().map(|row| row.symbol());
    numbers.extend(positions(rows.collect()));
    let operations = bridge::HOST_OPERATIONS.iter().map(|op| op.symbol());
    numbers.extend(positions(operations.map(str::to_owned).collect()));
    numbers.extend(
        vibra_ir::external::host::TestWorldOp::ALL
            .into_iter()
            .map(|op| (op.symbol().to_owned(), op as u32 + 1)),
    );
    numbers
}

/// The version of the boundary "changes with any change to a transfer, a
/// layout, or a status code, and a program built for another version is
/// refused". A number that changes under the same version makes an object of
/// the old numbers run on an archive of the new ones and report another ending.
#[test]
fn a_number_of_the_boundary_belongs_to_its_version() {
    let found = numbers();
    let stated = NUMBERS
        .iter()
        .map(|(name, number)| ((*name).to_owned(), *number))
        .collect::<Vec<_>>();
    assert_eq!(
        found, stated,
        "a number of the boundary changed: raise `vibra_nexus::ABI_VERSION`, and \
         then state the new version and the new number in this table"
    );
}
