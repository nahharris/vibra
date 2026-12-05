//! The `syntax` member of a query: the structural record of a position
//! (M3 step 10; `docs/spec/05-tooling.md`, "Structural position and
//! semantic envelope"; Q32, Q33).

use vibra_workspace::query::{
    Include, Member, MemberStatus, QueryOptions, QueryRefusal, QueryResult, query,
};

use crate::slot::{MATH, captured, tree};

fn syntax() -> QueryOptions {
    QueryOptions {
        include: vec![Include::Syntax],
        expand: Vec::new(),
    }
}

fn answer(capture: &vibra_workspace::WorkspaceCapture, subject: &str) -> QueryResult {
    query(capture, subject, &syntax())
        .unwrap_or_else(|refusal| panic!("{subject}: {refusal:?}"))
}

fn member(result: &QueryResult) -> &Member {
    match result.metadata.as_slice() {
        [(Include::Syntax, member)] => member,
        other => panic!("{other:?}"),
    }
}

/// The record of a position, rendered once: every field in the chapter's
/// order, the span a `SpanDocument`, and the member exact.
#[test]
fn a_position_answers_its_structural_record() {
    let directory = tree("structural-record", &[]);
    let capture = captured(&directory);
    let offset = MATH.find("x x)").expect("the argument");
    let result = answer(&capture, &format!("src/app/math.vib:{offset}"));
    assert_eq!(member(&result).status, MemberStatus::Exact);
    let rendered = result.payload().to_string();
    let expected = format!(
        "\"syntax\":{{\"schemaVersion\":2,\"offset\":{offset},\"sourceId\":\"src/app/math.vib\",\
         \"span\":{{\"sourceId\":\"src/app/math.vib\",\"start\":{offset},\"end\":{},\
         \"startPosition\":{{\"line\":4,\"column\":18}},\"endPosition\":{{\"line\":4,\"column\":19}}}},\
         \"mode\":\"source\",\"syntaxKind\":\"@identifier\",\"category\":\"expression\",\
         \"status\":\"exact\",\"permittedForms\":null,\"permittedLabels\":null}}",
        offset + 1
    );
    assert!(rendered.contains(&expected), "{rendered}");
    // The compact node is the record's node.
    assert_eq!(
        result.node_id,
        Some(format!("src/app/math.vib#{offset}-{}", offset + 1))
    );
}

/// A subject that is no position has no structural record.
#[test]
fn a_subject_that_is_no_position_has_no_record() {
    let directory = tree("structural-entity", &[]);
    let capture = captured(&directory);
    for subject in ["@app.math.double", "@app.math", "@workspace"] {
        let result = answer(&capture, subject);
        assert_eq!(member(&result), &Member::unavailable(), "{subject}");
    }
}

/// A recovered structure makes the member recovered; a data document is
/// read in `data` mode.
#[test]
fn recovery_and_data_mode() {
    let broken = "fn f returns r: I32 do return 1i32 endfn\n}\n";
    let directory = tree("structural-recovered", &[("src/app/broken.vib", broken)]);
    let capture = captured(&directory);
    let brace = broken.find('}').expect("the brace");
    let result = answer(&capture, &format!("src/app/broken.vib:{brace}"));
    assert_eq!(member(&result).status, MemberStatus::Recovered);
    let rendered = result.payload().to_string();
    assert!(
        rendered.contains("\"category\":\"recovery\",\"status\":\"recovered\""),
        "{rendered}"
    );
    let result = answer(&capture, "project.vibon:30");
    let rendered = result.payload().to_string();
    assert!(
        rendered.contains("\"mode\":\"data\"")
            && rendered.contains("\"category\":\"dataField\""),
        "{rendered}"
    );
}

/// An offset past the end or inside a character is invalid input.
#[test]
fn an_offset_outside_the_source_or_inside_a_character_is_refused() {
    let text = "let s: Str be \"é\" endlet\n";
    let directory = tree("structural-refused", &[("src/app/accent.vib", text)]);
    let capture = captured(&directory);
    let inside = text.find('é').expect("the scalar") + 1;
    for offset in [inside, text.len() + 1] {
        let subject = format!("src/app/accent.vib:{offset}");
        assert!(
            matches!(
                query(&capture, &subject, &syntax()),
                Err(QueryRefusal::InvalidInput(_))
            ),
            "{subject}"
        );
    }
    let end = answer(&capture, &format!("src/app/accent.vib:{}", text.len()));
    assert!(
        end.payload()
            .to_string()
            .contains("\"syntaxKind\":\"@whitespace\"")
    );
}
