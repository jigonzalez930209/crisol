use super::*;

#[test]
fn style_goes_before_the_first_closing_svg() {
    let out = insert_style("<svg><svg></svg></svg>", "x");
    assert_eq!(out, "<svg><svg><style>x</style></svg></svg>");
}
