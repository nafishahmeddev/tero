//! A label shortens before its tail: "(2)" and "+1" are never cut.
use tero_ui::components::typography::{Type, ellipsize_before, measure};
use tero_ui::fonts;

#[test]
fn a_long_label_shortens_and_keeps_its_tail_whole() {
    fonts::install();
    let width = 100.0;
    let cut = ellipsize_before(
        "deploy@build-runner-eu-central-1.internal",
        "(12)",
        Type::BODY,
        width,
    );
    assert!(cut.ends_with("… (12)"), "{cut}");
    assert!(cut.starts_with("deploy"), "{cut}");
    assert!(
        measure(&cut, Type::BODY) <= width + 1.0,
        "{cut} is too wide"
    );
}

#[test]
fn a_label_that_fits_reads_whole_and_no_tail_adds_nothing() {
    fonts::install();
    assert_eq!(
        ellipsize_before("bastion", "+1", Type::BODY, 300.0),
        "bastion +1"
    );
    assert_eq!(
        ellipsize_before("bastion", "", Type::BODY, 300.0),
        "bastion"
    );
}
