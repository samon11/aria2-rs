// Migrated from aria2 ParamedStringTest.cc

use aria2_rs::paramed_string::expand;

#[test]
fn test_expand() {
    // Brace expansion: {01,02,03} x {001,002}
    let res = expand("alpha:{01,02,03}:bravo:{001,002}").unwrap();
    assert_eq!(res.len(), 6);
    assert_eq!(res[0], "alpha:01:bravo:001");
    assert_eq!(res[1], "alpha:01:bravo:002");
    assert_eq!(res[2], "alpha:02:bravo:001");
    assert_eq!(res[3], "alpha:02:bravo:002");
    assert_eq!(res[4], "alpha:03:bravo:001");
    assert_eq!(res[5], "alpha:03:bravo:002");

    // Simple range
    let res = expand("alpha:[1-3]:bravo").unwrap();
    assert_eq!(res.len(), 3);
    assert_eq!(res[0], "alpha:1:bravo");
    assert_eq!(res[1], "alpha:2:bravo");
    assert_eq!(res[2], "alpha:3:bravo");

    // Range with step
    let res = expand("alpha:[5-12:3]:bravo").unwrap();
    assert_eq!(res.len(), 3);
    assert_eq!(res[0], "alpha:5:bravo");
    assert_eq!(res[1], "alpha:8:bravo");
    assert_eq!(res[2], "alpha:11:bravo");

    // Range with leading zeros (step)
    let res = expand("alpha:[05-12:3]:bravo").unwrap();
    assert_eq!(res.len(), 3);
    assert_eq!(res[0], "alpha:05:bravo");
    assert_eq!(res[1], "alpha:08:bravo");
    assert_eq!(res[2], "alpha:11:bravo");

    // Reverse range (99-00) produces empty
    let res = expand("alpha:[99-00]:bravo").unwrap();
    assert_eq!(res.len(), 1);
    assert_eq!(res[0], "alpha::bravo");

    // Same start and end
    let res = expand("alpha:[65535-65535:65535]:bravo").unwrap();
    assert_eq!(res.len(), 1);
    assert_eq!(res[0], "alpha:65535:bravo");

    // Invalid loop range: [1-]
    assert!(expand("alpha:[1-]:bravo").is_err());

    // Invalid loop range: [-1]
    assert!(expand("alpha:[-1]:bravo").is_err());

    // Invalid loop range: [1-3a]
    assert!(expand("alpha:[1-3a]:bravo").is_err());

    // Missing loop step: [1-2:]
    assert!(expand("alpha:[1-2:]:bravo").is_err());

    // Range overflow: [0-65536]
    assert!(expand("alpha:[0-65536]:bravo").is_err());

    // Step overflow: [0-1:65536]
    assert!(expand("alpha:[0-1:65536]:bravo").is_err());

    // Lowercase character range
    let res = expand("alpha:[c-e]:bravo").unwrap();
    assert_eq!(res.len(), 3);
    assert_eq!(res[0], "alpha:c:bravo");
    assert_eq!(res[1], "alpha:d:bravo");
    assert_eq!(res[2], "alpha:e:bravo");

    // Uppercase character range
    let res = expand("alpha:[C-E]:bravo").unwrap();
    assert_eq!(res.len(), 3);
    assert_eq!(res[0], "alpha:C:bravo");
    assert_eq!(res[1], "alpha:D:bravo");
    assert_eq!(res[2], "alpha:E:bravo");

    // Character range with step
    let res = expand("alpha:[v-z:2]:bravo").unwrap();
    assert_eq!(res.len(), 3);
    assert_eq!(res[0], "alpha:v:bravo");
    assert_eq!(res[1], "alpha:x:bravo");
    assert_eq!(res[2], "alpha:z:bravo");

    // Multi-char range: aa to ba
    let res = expand("alpha:[aa-ba]:bravo").unwrap();
    assert_eq!(res.len(), 27);
    assert_eq!(res[0], "alpha:aa:bravo");
    assert_eq!(res[25], "alpha:az:bravo");
    assert_eq!(res[26], "alpha:ba:bravo");

    // Multi-char range: a to ba
    let res = expand("alpha:[a-ba]:bravo").unwrap();
    assert_eq!(res.len(), 27);
    assert_eq!(res[0], "alpha:a:bravo");
    assert_eq!(res[25], "alpha:z:bravo");
    assert_eq!(res[26], "alpha:ba:bravo");

    // Reverse multi-char range (z-a) produces empty
    let res = expand("alpha:[z-a]:bravo").unwrap();
    assert_eq!(res.len(), 1);
    assert_eq!(res[0], "alpha::bravo");

    // Multi-char range: dsyo to dsyp
    let res = expand("alpha:[dsyo-dsyp]:bravo").unwrap();
    assert_eq!(res.len(), 2);
    assert_eq!(res[0], "alpha:dsyo:bravo");
    assert_eq!(res[1], "alpha:dsyp:bravo");

    // Range overflow: dsyo to dsyq (going backwards on last char)
    assert!(expand("alpha:[dsyo-dsyq]:bravo").is_err());

    // Invalid mixed case range: a-Z
    assert!(expand("alpha:[a-Z]:bravo").is_err());

    // Combination of {} and []
    let res = expand("http://{jp,us}.mirror/image_cd[000-001].iso").unwrap();
    assert_eq!(res.len(), 4);
    assert_eq!(res[0], "http://jp.mirror/image_cd000.iso");
    assert_eq!(res[1], "http://jp.mirror/image_cd001.iso");
    assert_eq!(res[2], "http://us.mirror/image_cd000.iso");
    assert_eq!(res[3], "http://us.mirror/image_cd001.iso");
}