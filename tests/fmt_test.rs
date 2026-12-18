// Migrated from aria2 FmtTest.cc

use aria2_rs::fmt::fmt;

#[test]
fn test_fmt() {
    let major = 1;
    let minor = 0;
    let release = 7;
    let result = fmt(
        "aria2-{}.{}.{}-{}",
        &[&major, &minor, &release, &"beta"],
    );
    assert_eq!(result, "aria2-1.0.7-beta");
}