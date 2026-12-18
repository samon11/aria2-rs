// Migrated from aria2 MetalinkProcessorTest.cc
//
// Exercises the metalink parsing pipeline (metalink::parse_file /
// metalink::parse_binary_stream backed by the XML parser state machine and
// MetalinkParserController).
//
// Test data files (metalink4.xml, test.xml, metalink3-dirtraversal.xml)
// live in aria2-src/test/ and are referenced through test_dir().

use aria2_rs::metalink::{parse_binary_stream, parse_file, MetalinkResource, ResourceType};

fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

/// The PGP signature body of the first entry in test.xml, stored verbatim
/// (including the PGP armor and the trailing tab).
const PGP_BODY: &str = "\n-----BEGIN PGP SIGNATURE-----\nVersion: GnuPG v1.4.9 (GNU/Linux)\n\n\
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff\n\
ffffffffffffffffffffffff\n\
fffff\n\
-----END PGP SIGNATURE-----\n\t";

fn to_hex(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    // CPPUNIT_TEST(testParseFileV4);
    #[test]
    fn test_parse_file_v4() {
        let m = parse_file(&test_dir("metalink4.xml")).unwrap();
        assert_eq!(1, m.get_entries().len());
        let e = &m.get_entries()[0];
        assert_eq!("example.ext", e.get_path());
        assert_eq!(786430i64, e.get_length());
        assert_eq!(-1, e.max_connections);
        let checksum = e.checksum.as_ref().unwrap();
        assert_eq!("sha-1", checksum.get_hash_type());
        assert_eq!(
            "0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33",
            to_hex(checksum.get_digest())
        );
        let chunk = e.chunk_checksum.as_ref().unwrap();
        // sha-256 is preferred when supported, otherwise sha-1:
        assert_eq!("sha-256", chunk.get_hash_type());
        assert_eq!(262144, chunk.get_piece_length());
        assert_eq!(3, chunk.count_piece_hash());
        assert_eq!(
            "0245178074fd042e19b7c3885b360fc21064b30e73f5626c7e3b005d048069c5",
            to_hex(chunk.get_piece_hash(0).unwrap())
        );
        assert_eq!(
            "487ba2299be7f759d7c7bf6a4ac3a32cee81f1bb9332fc485947e32918864fb2",
            to_hex(chunk.get_piece_hash(1).unwrap())
        );
        assert_eq!(
            "37290d74ac4d186e3a8e5785d259d2ec04fac91ae28092e7620ec8bc99e830aa",
            to_hex(chunk.get_piece_hash(2).unwrap())
        );
        let sig = e.get_signature().unwrap();
        assert_eq!("application/pgp-signature", sig.get_type());
        assert_eq!("a signature", sig.get_body());

        assert_eq!(2, e.resources.len());
        let r = &e.resources[0];
        assert_eq!("ftp://ftp.example.com/example.ext", r.url);
        assert_eq!("de", r.location);
        assert_eq!(1, r.priority);
        assert_eq!("ftp", MetalinkResource::get_type_string(r));
        assert_eq!(-1, r.max_connections);
        // With ENABLE_BITTORRENT: one metaurl
        assert_eq!(1, e.metaurls.len());
        assert_eq!(
            "http://example.com/example.ext.torrent",
            e.metaurls[0].url
        );
        assert_eq!(2, e.metaurls[0].priority);
        assert_eq!("torrent", e.metaurls[0].mediatype);
    }

    // CPPUNIT_TEST(testParseFileV4_attrs);
    #[test]
    fn test_parse_file_v4_attrs() {
        // Exercises attribute validation on v4 (metalink4) documents via
        // parse_binary_stream.
        let parse = |s: &str| parse_binary_stream(s.as_bytes());

        // Testing file@name
        let tmpl = |name: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"{}\">\
                 <url>http://example.org</url>\
                 </file>\
                 </metalink>",
                name
            )
        };
        let m = parse(&tmpl("foo")).unwrap();
        assert_eq!(1, m.get_entries().len());

        // empty name
        assert!(parse(&tmpl("")).is_err());

        // dir traversing
        assert!(parse(&tmpl("../doughnuts")).is_err());

        // Testing url@priority
        let tmpl = |priority: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url priority=\"{}\">http://example.org</url>\
                 </file>\
                 </metalink>",
                priority
            )
        };
        assert!(parse(&tmpl("0")).is_err());
        assert_eq!(1, parse(&tmpl("1")).unwrap().get_entries().len());
        assert_eq!(1, parse(&tmpl("100")).unwrap().get_entries().len());
        assert_eq!(1, parse(&tmpl("999999")).unwrap().get_entries().len());
        assert!(parse(&tmpl("1000000")).is_err());
        assert!(parse(&tmpl("A")).is_err());

        // Testing metaurl@priority: same bounds as url@priority
        let tmpl = |priority: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <metaurl priority=\"{}\" mediatype=\"torrent\">http://example.org</metaurl>\
                 </file>\
                 </metalink>",
                priority
            )
        };
        assert!(parse(&tmpl("0")).is_err());
        assert_eq!(1, parse(&tmpl("1")).unwrap().get_entries().len());
        assert_eq!(1, parse(&tmpl("100")).unwrap().get_entries().len());
        assert_eq!(1, parse(&tmpl("999999")).unwrap().get_entries().len());
        assert!(parse(&tmpl("1000000")).is_err());
        assert!(parse(&tmpl("A")).is_err());

        // Testing metaurl@mediatype
        // no mediatype
        let s = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <metaurl>http://example.org</metaurl>\
                 </file>\
                 </metalink>";
        assert!(parse(s).is_err());

        let tmpl = |mediatype: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <metaurl mediatype=\"{}\">http://example.org</metaurl>\
                 </file>\
                 </metalink>",
                mediatype
            )
        };
        assert_eq!(1, parse(&tmpl("torrent")).unwrap().get_entries().len());
        // empty mediatype
        assert!(parse(&tmpl("")).is_err());

        // Testing metaurl@name
        let tmpl = |name: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <metaurl mediatype=\"torrent\" name=\"{}\">http://example.org</metaurl>\
                 </file>\
                 </metalink>",
                name
            )
        };
        assert_eq!(1, parse(&tmpl("foo")).unwrap().get_entries().len());
        // dir traversing
        assert!(parse(&tmpl("../doughnuts")).is_err());
        // empty name
        assert!(parse(&tmpl("")).is_err());

        // Testing pieces@length
        // No pieces@length
        let s = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <pieces type=\"sha-1\">\
                 <hash>0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33</hash>\
                 </pieces>\
                 </file>\
                 </metalink>";
        assert!(parse(s).is_err());

        let tmpl = |length: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <pieces length=\"{}\" type=\"sha-1\">\
                 <hash>0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33</hash>\
                 </pieces>\
                 </file>\
                 </metalink>",
                length
            )
        };
        assert!(parse(&tmpl("262144")).is_ok());
        // empty
        assert!(parse(&tmpl("")).is_err());
        // not a number
        assert!(parse(&tmpl("A")).is_err());

        // Testing pieces@type
        // No pieces@type
        let s = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <pieces length=\"262144\">\
                 <hash>0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33</hash>\
                 </pieces>\
                 </file>\
                 </metalink>";
        assert!(parse(s).is_err());

        let tmpl = |hash_type: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <pieces length=\"262144\" type=\"{}\">\
                 <hash>0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33</hash>\
                 </pieces>\
                 </file>\
                 </metalink>",
                hash_type
            )
        };
        assert!(parse(&tmpl("sha-1")).is_ok());
        // empty
        assert!(parse(&tmpl("")).is_err());

        // Testing hash@type
        // No hash@type
        let s = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <hash>0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33</hash>\
                 </file>\
                 </metalink>";
        assert!(parse(s).is_err());

        let tmpl = |hash_type: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <hash type=\"{}\">0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33</hash>\
                 </file>\
                 </metalink>",
                hash_type
            )
        };
        assert!(parse(&tmpl("sha-1")).is_ok());
        // empty
        assert!(parse(&tmpl("")).is_err());

        // Testing signature@mediatype
        // No signature@mediatype
        let s = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <signature>sig</signature>\
                 </file>\
                 </metalink>";
        assert!(parse(s).is_err());

        let tmpl = |mediatype: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"example.ext\">\
                 <url>http://example.org</url>\
                 <signature mediatype=\"{}\">sig</signature>\
                 </file>\
                 </metalink>",
                mediatype
            )
        };
        assert!(parse(&tmpl("application/pgp-signature")).is_ok());
        // empty
        assert!(parse(&tmpl("")).is_err());
    }

    // CPPUNIT_TEST(testParseFile);
    #[test]
    fn test_parse_file() {
        let metalinker = parse_file(&test_dir("test.xml")).unwrap();
        assert_eq!(5, metalinker.get_entries().len());
        let entries = metalinker.get_entries();

        // entry 1: aria2-0.5.2.tar.bz2
        let e1 = &entries[0];
        assert_eq!("aria2-0.5.2.tar.bz2", e1.get_path());
        assert_eq!(0i64, e1.get_length());
        assert_eq!("0.5.2", e1.version);
        assert_eq!("en-US", e1.languages[0]);
        assert_eq!("Linux-x86", e1.oses[0]);
        assert_eq!(1, e1.max_connections);
        let cs = e1.checksum.as_ref().unwrap();
        assert_eq!("sha-1", cs.get_hash_type());
        assert_eq!(
            "a96cf3f0266b91d87d5124cf94326422800b627d",
            to_hex(cs.get_digest())
        );
        let sig = e1.get_signature().unwrap();
        assert_eq!("pgp", sig.get_type());
        assert_eq!("aria2-0.5.2.tar.bz2.sig", sig.get_file());
        // Note that we don't strip anything
        assert_eq!(PGP_BODY, sig.get_body());

        let r1 = &e1.resources[0];
        assert_eq!(ResourceType::Ftp, r1.rtype);
        assert_eq!("jp", r1.location);
        assert_eq!(1, r1.priority);
        assert_eq!("ftp://ftphost/aria2-0.5.2.tar.bz2", r1.url);
        assert_eq!(1, r1.max_connections);
        let r2 = &e1.resources[1];
        assert_eq!(ResourceType::Http, r2.rtype);
        assert_eq!("us", r2.location);
        assert_eq!(1, r2.priority);
        assert_eq!("http://httphost/aria2-0.5.2.tar.bz2", r2.url);
        assert_eq!(-1, r2.max_connections);

        // entry 2: aria2-0.5.1.tar.bz2
        let e2 = &entries[1];
        assert_eq!("aria2-0.5.1.tar.bz2", e2.get_path());
        assert_eq!(345689i64, e2.get_length());
        assert_eq!("0.5.1", e2.version);
        assert_eq!("ja-JP", e2.languages[0]);
        assert_eq!("Linux-m68k", e2.oses[0]);
        assert_eq!(-1, e2.max_connections);
        let cs2 = e2.checksum.as_ref().unwrap();
        assert_eq!("4c255b0ed130f5ea880f0aa061c3da0487e251cc", to_hex(cs2.get_digest()));
        let cc = e2.chunk_checksum.as_ref().unwrap();
        assert_eq!(2, cc.count_piece_hash());
        assert_eq!(262144, cc.get_piece_length());
        assert_eq!(
            "179463a88d79cbf0b1923991708aead914f26142",
            to_hex(cc.get_piece_hash(0).unwrap())
        );
        assert_eq!(
            "fecf8bc9a1647505fe16746f94e97a477597dbf3",
            to_hex(cc.get_piece_hash(1).unwrap())
        );
        assert_eq!("sha-1", cs2.get_hash_type());
        // See that signature is null
        assert!(e2.get_signature().is_none());

        // entry 3: no verification hash provided
        let e3 = &entries[2];
        assert_eq!("NoVerificationHash", e3.get_path());
        assert!(e3.checksum.is_none());
        assert!(e3.chunk_checksum.is_none());

        // entry 4: unsupported verification hash type included
        let e4 = &entries[3];
        assert_eq!("UnsupportedVerificationHashTypeIncluded", e4.get_path());
        let cs4 = e4.checksum.as_ref().unwrap();
        assert_eq!("sha-1", cs4.get_hash_type());
        assert_eq!(
            "4c255b0ed130f5ea880f0aa061c3da0487e251cc",
            to_hex(cs4.get_digest())
        );
        let cc4 = e4.chunk_checksum.as_ref().unwrap();
        assert_eq!("sha-1", cc4.get_hash_type());
    }

    // CPPUNIT_TEST(testParseFile_dirtraversal);
    #[test]
    fn test_parse_file_dirtraversal() {
        let metalinker = parse_file(&test_dir("metalink3-dirtraversal.xml")).unwrap();
        assert_eq!(1, metalinker.get_entries().len());
        let e = &metalinker.get_entries()[0];
        assert_eq!("aria2-0.5.3.tar.bz2", e.get_path());
        let sig = e.get_signature().unwrap();
        assert_eq!("", sig.get_file());
    }

    // CPPUNIT_TEST(testParseBinaryStream);
    #[test]
    fn test_parse_binary_stream() {
        let data = std::fs::read(test_dir("test.xml")).unwrap();
        let m = parse_binary_stream(&data).unwrap();
        let e1 = &m.get_entries()[0];
        assert_eq!("aria2-0.5.2.tar.bz2", e1.get_path());
    }

    // CPPUNIT_TEST(testMalformedXML);
    #[test]
    fn test_malformed_xml() {
        let data = b"<metalink version=\"3.0\" \
                    xmlns=\"http://www.metalinker.org/\"><files></file></metalink>";
        // Mismatched closing tag -> error must be raised.
        assert!(parse_binary_stream(data).is_err());
    }

    // CPPUNIT_TEST(testMalformedXML2);
    #[test]
    fn test_malformed_xml2() {
        let data = b"<metalink version=\"3.0\" \
                    xmlns=\"http://www.metalinker.org/\"><files></files>";
        // Unterminated document -> error must be raised.
        assert!(parse_binary_stream(data).is_err());
    }

    // CPPUNIT_TEST(testBadSizeV4);
    #[test]
    fn test_bad_size_v4() {
        let make = |size: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <metalink xmlns=\"urn:ietf:params:xml:ns:metalink\">\
                 <file name=\"foo\">\
                 <size>{}</size>\
                 <url>http://example.org</url>\
                 </file>\
                 </metalink>",
                size
            )
        };
        // max i64 is accepted
        assert!(parse_binary_stream(make("9223372036854775807").as_bytes()).is_ok());
        // negative size rejected
        assert!(parse_binary_stream(make("-1").as_bytes()).is_err());
    }

    // CPPUNIT_TEST(testBadSize);
    #[test]
    fn test_bad_size() {
        // v3 document with <size>abc</size>: bad size falls back to 0.
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2-0.5.2.tar.bz2\">\
                       <size>abc</size>\
                       <version>0.5.2</version>\
                       <language>en-US</language>\
                       <os>Linux-x86</os>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        assert_eq!("aria2-0.5.2.tar.bz2", e.get_path());
        assert_eq!(0i64, e.get_length());
        assert_eq!("0.5.2", e.version);
        assert_eq!("en-US", e.languages[0]);
        assert_eq!("Linux-x86", e.oses[0]);
    }

    // CPPUNIT_TEST(testBadMaxConn);
    #[test]
    fn test_bad_max_conn() {
        // v3 document with <resources maxconnections="abc"/>:
        // invalid maxconnections ignored.
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2-0.5.2.tar.bz2\">\
                       <size>43743838</size>\
                       <version>0.5.2</version>\
                       <language>en-US</language>\
                       <os>Linux-x86</os>\
                       <resources maxconnections=\"abc\"/>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        assert_eq!(43743838i64, e.get_length());
    }

    // CPPUNIT_TEST(testNoName);
    #[test]
    fn test_no_name() {
        // v3 document with one nameless <file> followed by one named <file>:
        // the nameless file is skipped.
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file>\
                       <size>1024</size>\
                       <version>0.0.1</version>\
                       <language>GB</language>\
                       <os>Linux-x64</os>\
                     </file>\
                     <file name=\"aria2-0.5.2.tar.bz2\">\
                       <size>43743838</size>\
                       <version>0.5.2</version>\
                       <language>en-US</language>\
                       <os>Linux-x86</os>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        assert_eq!(1, m.get_entries().len());
        let e = &m.get_entries()[0];
        assert_eq!("aria2-0.5.2.tar.bz2", e.get_path());
    }

    // CPPUNIT_TEST(testBadURLPrefs);
    #[test]
    fn test_bad_url_prefs() {
        // v3 url with preference="xyz" (invalid) and maxconnections="1":
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2-0.5.2.tar.bz2\">\
                       <size>43743838</size>\
                       <version>0.5.2</version>\
                       <language>en-US</language>\
                       <os>Linux-x86</os>\
                       <resources>\
                         <url type=\"ftp\" maxconnections=\"1\" preference=\"xyz\" \
                              location=\"jp\">ftp://mirror/</url>\
                       </resources>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        let r = &e.resources[0];
        assert_eq!(ResourceType::Ftp, r.rtype);
        assert_eq!(ResourceType::get_lowest_priority(), r.priority);
        assert_eq!(1, r.max_connections);
        assert_eq!("jp", r.location);
    }

    // CPPUNIT_TEST(testBadURLMaxConn);
    #[test]
    fn test_bad_url_max_conn() {
        // v3 url with maxconnections="xyz" (invalid) and preference="100":
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2-0.5.2.tar.bz2\">\
                       <size>43743838</size>\
                       <version>0.5.2</version>\
                       <language>en-US</language>\
                       <os>Linux-x86</os>\
                       <resources>\
                         <url maxconnections=\"xyz\" type=\"ftp\" \
                              preference=\"100\" \
                              location=\"jp\">ftp://mirror/</url>\
                       </resources>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        let r = &e.resources[0];
        assert_eq!(ResourceType::Ftp, r.rtype);
        assert_eq!(1, r.priority);
        assert_eq!(-1, r.max_connections);
        assert_eq!("jp", r.location);
    }

    // CPPUNIT_TEST(testUnsupportedType);
    #[test]
    fn test_unsupported_type() {
        // v3 resources: ftp, magnet, http
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2-0.5.2.tar.bz2\">\
                       <size>43743838</size>\
                       <version>0.5.2</version>\
                       <language>en-US</language>\
                       <os>Linux-x86</os>\
                       <resources>\
                         <url type=\"ftp\">ftp://mirror/</url>\
                         <url type=\"magnet\">magnet:xt=XYZ</url>\
                         <url type=\"http\">http://mirror/</url>\
                       </resources>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        assert_eq!(3, e.resources.len());
        assert_eq!(ResourceType::Ftp, e.resources[0].rtype);
        assert_eq!(ResourceType::NotSupported, e.resources[1].rtype);
        assert_eq!(ResourceType::Http, e.resources[2].rtype);
    }

    // CPPUNIT_TEST(testMultiplePieces);
    #[test]
    fn test_multiple_pieces() {
        // v3 verification with pieces sha1(1024) then md5(512):
        // aria2 prefers sha1.
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2.tar.bz2\">\
                       <verification>\
                         <pieces length=\"1024\" type=\"sha1\">\
                         </pieces>\
                         <pieces length=\"512\" type=\"md5\">\
                         </pieces>\
                       </verification>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        let c = e.chunk_checksum.as_ref().unwrap();
        assert_eq!("sha-1", c.get_hash_type());
        assert_eq!(1024, c.get_piece_length());
    }

    // CPPUNIT_TEST(testBadPieceNo);
    #[test]
    fn test_bad_piece_no() {
        // pieces sha1(512) with a hash whose piece="xyz" is invalid:
        // the first block is dropped and parsing falls through to the
        // sha1(1024) block.
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2.tar.bz2\">\
                       <verification>\
                         <pieces length=\"512\" type=\"sha1\">\
                           <hash piece=\"0\">44213f9f4d59b557314fadcd233232eebcac8012</hash>\
                           <hash piece=\"xyz\">44213f9f4d59b557314fadcd233232eebcac8012</hash>\
                         </pieces>\
                         <pieces length=\"1024\" type=\"sha1\">\
                           <hash piece=\"0\">44213f9f4d59b557314fadcd233232eebcac8012</hash>\
                         </pieces>\
                       </verification>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        let c = e.chunk_checksum.as_ref().unwrap();
        assert_eq!(1024, c.get_piece_length());
        assert_eq!("sha-1", c.get_hash_type());
    }

    // CPPUNIT_TEST(testBadPieceLength);
    #[test]
    fn test_bad_piece_length() {
        // pieces with length="xyz" (invalid) then length="1024":
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2.tar.bz2\">\
                       <verification>\
                         <pieces length=\"xyz\" type=\"sha1\">\
                           <hash piece=\"0\">44213f9f4d59b557314fadcd233232eebcac8012</hash>\
                         </pieces>\
                         <pieces length=\"1024\" type=\"sha1\">\
                           <hash piece=\"0\">44213f9f4d59b557314fadcd233232eebcac8012</hash>\
                         </pieces>\
                       </verification>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        assert_eq!(1, m.get_entries().len());
        let c = m.get_entries()[0].chunk_checksum.as_ref().unwrap();
        assert_eq!(1024, c.get_piece_length());
        assert_eq!("sha-1", c.get_hash_type());
    }

    // CPPUNIT_TEST(testUnsupportedType_piece);
    #[test]
    fn test_unsupported_type_piece() {
        // pieces type="ARIA2" (unsupported) then type="sha1":
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"aria2.tar.bz2\">\
                       <verification>\
                         <pieces length=\"512\" type=\"ARIA2\">\
                           <hash piece=\"0\">44213f9f4d59b557314fadcd233232eebcac8012</hash>\
                         </pieces>\
                         <pieces length=\"1024\" type=\"sha1\">\
                           <hash piece=\"0\">44213f9f4d59b557314fadcd233232eebcac8012</hash>\
                         </pieces>\
                       </verification>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let c = m.get_entries()[0].chunk_checksum.as_ref().unwrap();
        assert_eq!(1024, c.get_piece_length());
        assert_eq!("sha-1", c.get_hash_type());
    }

    // CPPUNIT_TEST(testLargeFileSize);
    #[test]
    fn test_large_file_size() {
        // v3 file dvd.iso with <size>9223372036854775807</size>:
        let data = b"<metalink version=\"3.0\" xmlns=\"http://www.metalinker.org/\">\
                     <files>\
                     <file name=\"dvd.iso\">\
                       <size>9223372036854775807</size>\
                       <resources>\
                         <url type=\"http\">ftp://mirror/</url>\
                       </resources>\
                     </file>\
                     </files>\
                     </metalink>";
        let m = parse_binary_stream(data).unwrap();
        let e = &m.get_entries()[0];
        assert_eq!(i64::MAX, e.get_length());
    }

    // CPPUNIT_TEST(testXmlPrefixV3);
    #[test]
    fn test_xml_prefix_v3() {
        // v3 document using an "m:" namespace prefix on every element:
        let data = b"<m:metalink version=\"3.0\" xmlns:m=\"http://www.metalinker.org/\">\
                     <m:files>\
                     <m:file name=\"dvd.iso\">\
                       <m:size>9223372036854775807</m:size>\
                       <m:resources>\
                         <m:url type=\"http\">ftp://mirror/</m:url>\
                       </m:resources>\
                     </m:file>\
                     </m:files>\
                     </m:metalink>";
        let m = parse_binary_stream(data).unwrap();
        assert_eq!(1, m.get_entries().len());
        let e = &m.get_entries()[0];
        assert_eq!(i64::MAX, e.get_length());
    }
}