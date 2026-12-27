use super::*;

#[test]
fn options_are_read_and_refused_where_vanilla_refuses_them() {
    let read = parse("@e[type=item, distance=..5,limit=2,name=\"a, b\"]").map(|s| {
        let what = (s.in_one_world(), s.many(), s.includes_entities());
        (s.limit, s.checks.len(), what)
    });
    assert_eq!(read, Ok((Some(2), 2, (true, true, true))));
    for bad in [
        "@q",
        "@a[type=item]",
        "@s[limit=1]",
        "@a[distance=-1]",
        "@a[nbt={}]",
        "@a[x=1",
        "@e[distance=..1,distance=..9]",
        "@a[name=a,name=b]",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn scores_are_whole_ranges_in_braces() {
    let read = parse("@a[scores={kills=1..,deaths=0},limit=1]");
    let checks = read.map(|s| s.checks);
    let ranges = vec![
        (
            "kills".to_owned(),
            Range {
                min: Some(1.0),
                max: None,
            },
        ),
        (
            "deaths".to_owned(),
            Range {
                min: Some(0.0),
                max: Some(0.0),
            },
        ),
    ];
    let wanted = Check {
        not: false,
        filter: Filter::Scores(ranges),
    };
    assert_eq!(checks, Ok(vec![wanted]));
    for bad in [
        "@a[scores=1]",
        "@a[scores={a=1.5}]",
        "@a[scores=!{a=1}]",
        "@a[scores={a}]",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_range_of_angles_goes_over_the_back() {
    let back = Range::parse("170..-170");
    assert!(back.is_some_and(|r| r.holds_angle(180.0) && !r.holds_angle(0.0)));
}
