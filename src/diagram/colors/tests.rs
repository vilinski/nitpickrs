use super::*;

#[test]
fn the_check_accepts_hex_functions_and_names() {
    for good in [
        "#abc",
        "#abcd",
        "#a1b2c3",
        "#A1B2C3D4",
        "rgb(1,2,3)",
        "rgba(1, 2, 3, .5)",
        "rgb(1 2 3 / 50%)",
        "hsl(120, 50%, 40%)",
        "HSLA(120 50% 40% / .3)",
        "red",
        "RebeccaPurple",
        " teal ",
    ] {
        assert_eq!(color(good), Some(good.trim()), "{good}");
    }
}

#[test]
fn the_check_drops_each_other_value() {
    let long = format!("rgb({})", "1,".repeat(40));
    for bad in [
        "",
        "#ab",
        "#abcde",
        "#ggg",
        "url(http://x/y)",
        "red;x",
        "\"><script>",
        "var(--dg-ln)",
        "javascript:x",
        "notacolor",
        "rgb(1,2,3",
        "rgb()",
        "rgb(a,b,c)",
        "rgb(1,2,3) red",
        "calc(1)",
        "currentcolor",
        long.as_str(),
    ] {
        assert_eq!(color(bad), None, "{bad}");
    }
}

#[test]
fn a_comma_in_brackets_does_not_split_a_declaration() {
    let a = declarations("fill:rgb(1,2,3), stroke : #0f0 ,color:white,stroke-width:4px");
    assert_eq!(a.fill.as_deref(), Some("rgb(1,2,3)"));
    assert_eq!(a.stroke.as_deref(), Some("#0f0"));
    assert_eq!(a.text.as_deref(), Some("white"));
}

#[test]
fn a_failed_value_keeps_the_scheme() {
    let a = declarations("fill:url(#x),stroke:#0f0");
    assert_eq!(a.fill, None);
    assert_eq!(a.stroke.as_deref(), Some("#0f0"));
}

#[test]
fn classes_come_first_and_style_wins() {
    let source = "flowchart LR\n  classDef a fill:#111,stroke:#222\n  classDef b stroke:#333;\n  \
                  style X color:#444 %% note\n  style X,Y fill:#555\n";
    let classes = HashMap::from([
        ("X".to_owned(), vec!["a".to_owned(), "b".to_owned()]),
        ("Z".to_owned(), vec!["none".to_owned()]),
    ]);
    let all = authors(source, &classes);
    let x = &all["X"];
    assert_eq!(x.fill.as_deref(), Some("#555"));
    assert_eq!(x.stroke.as_deref(), Some("#333"));
    assert_eq!(x.text.as_deref(), Some("#444"));
    assert_eq!(all["Y"].fill.as_deref(), Some("#555"));
    assert!(!all.contains_key("Z"));
}

#[test]
fn the_shape_selects_the_scheme() {
    let f = DiagramKind::Flowchart;
    assert_eq!(scheme(f, NodeShape::Rectangle, 0), Scheme::Blue);
    assert_eq!(scheme(f, NodeShape::Cylinder, 0), Scheme::Green);
    assert_eq!(scheme(f, NodeShape::Diamond, 0), Scheme::Amber);
    assert_eq!(scheme(f, NodeShape::Stadium, 0), Scheme::Violet);
    assert_eq!(scheme(f, NodeShape::Hexagon, 0), Scheme::Blue);
    assert_eq!(
        scheme(DiagramKind::State, NodeShape::Cylinder, 3),
        Scheme::Blue
    );
    let s = DiagramKind::Sequence;
    let order: Vec<Scheme> = (0..6).map(|i| scheme(s, NodeShape::ActorBox, i)).collect();
    assert_eq!(
        order,
        [
            Scheme::Blue,
            Scheme::Green,
            Scheme::Amber,
            Scheme::Violet,
            Scheme::Pink,
            Scheme::Blue
        ]
    );
}

#[test]
fn apply_sets_each_color_on_its_own() {
    let group = "<g><rect fill=\"var(--dg-nf)\" stroke=\"var(--dg-ns)\"/>\
                 <ellipse fill=\"none\" stroke=\"var(--dg-ns)\"/><text fill=\"var(--dg-tx)\">A</text></g>";
    let paint = Paint {
        scheme: Scheme::Green,
        author: Author {
            stroke: Some("#47474b".to_owned()),
            ..Author::default()
        },
    };
    assert_eq!(
        paint.apply(group),
        "<g><rect fill=\"var(--dg-gf)\" stroke=\"#47474b\"/>\
         <ellipse fill=\"none\" stroke=\"#47474b\"/><text fill=\"var(--dg-tx)\">A</text></g>"
    );
}
