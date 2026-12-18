// Migrated from aria2 test/DefaultBtProgressInfoFileTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::default_bt_progress_info_file::{
    BtProgressPieceStorage, DefaultBtProgressInfoFile, PieceData,
};
use aria2_rs::bittorrent::helper::TorrentAttribute;
use aria2_rs::bt_runtime::BtRuntime;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::option::Options;

const TEST_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../aria2-src/test"
);

fn fixture_path(file_name: &str) -> String {
    format!("{}/{}", TEST_DIR, file_name)
}

fn output_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("aria2-rs-bt-progress-info-file-tests");
    std::fs::create_dir_all(&dir).expect("failed to create test output directory");
    dir
}

fn test_info_hash() -> Vec<u8> {
    vec![
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc,
        0xdd, 0xee, 0xff, 0x00, 0xff, 0xff, 0xff, 0xff,
    ]
}

fn saved_bitfield() -> Vec<u8> {
    let mut bitfield = vec![0xff; 10];
    bitfield[9] = 0xfe;
    bitfield
}

#[derive(Default)]
struct TestPieceStorage {
    bitfield: Vec<u8>,
    pieces: Vec<PieceData>,
}

impl TestPieceStorage {
    fn new(bitfield: Vec<u8>, pieces: Vec<PieceData>) -> Self {
        Self { bitfield, pieces }
    }
}

impl BtProgressPieceStorage for TestPieceStorage {
    fn get_bitfield(&self) -> Vec<u8> {
        self.bitfield.clone()
    }

    fn get_bitfield_length(&self) -> usize {
        self.bitfield.len()
    }

    fn set_bitfield(&mut self, bitfield: &[u8]) -> Result<(), String> {
        self.bitfield = bitfield.to_vec();
        Ok(())
    }

    fn count_in_flight_piece(&self) -> usize {
        self.pieces.len()
    }

    fn get_in_flight_pieces(&self) -> Vec<PieceData> {
        self.pieces.clone()
    }

    fn add_in_flight_pieces(&mut self, pieces: Vec<PieceData>) -> Result<(), String> {
        self.pieces.extend(pieces);
        Ok(())
    }
}

struct ByteReader<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> ByteReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    fn array(&mut self, len: usize) -> &'a [u8] {
        let end = self.offset + len;
        assert!(end <= self.data.len(), "unexpected end of control file");
        let result = &self.data[self.offset..end];
        self.offset = end;
        result
    }

    fn u32(&mut self) -> u32 {
        u32::from_be_bytes(self.array(4).try_into().unwrap())
    }

    fn u64(&mut self) -> u64 {
        u64::from_be_bytes(self.array(8).try_into().unwrap())
    }
}

fn initialize_bt_dctx(piece_length: u64, total_length: u64, base_path: &str) -> DownloadContext {
    let mut dctx = DownloadContext::with_params(piece_length, total_length, base_path);
    let mut attrs = TorrentAttribute::default();
    attrs.info_hash = test_info_hash();
    dctx.set_torrent_attrs(attrs);
    dctx
}

#[test]
fn test_save() {
    let out_dir = output_dir();
    let base_path = out_dir.join("save-temp-bt").to_string_lossy().replace('\\', "/");
    let mut dctx = initialize_bt_dctx(1024, 81920, &base_path);
    dctx.get_net_stat_mut().update_upload(768);
    let mut bt_runtime = BtRuntime::new();
    bt_runtime.set_upload_length_at_startup(256);

    let mut piece_storage = TestPieceStorage::new(
        saved_bitfield(),
        vec![
            PieceData::new(1, 1024, vec![0x00]),
            PieceData::new(2, 512, vec![0x00]),
        ],
    );
    let info_file = DefaultBtProgressInfoFile::new(
        Rc::new(RefCell::new(dctx)),
        Some(Options::new()),
    );
    assert_eq!(info_file.get_filename(), format!("{}.aria2", base_path));
    info_file
        .save(&mut piece_storage, Some(&bt_runtime))
        .expect("failed to save control file");

    let data = std::fs::read(info_file.get_filename()).expect("failed to read saved file");
    let mut reader = ByteReader::new(&data);
    assert_eq!(reader.array(2), b"\x00\x01");
    assert_eq!(reader.array(4), b"\x00\x00\x00\x01");
    assert_eq!(reader.u32(), 20);
    assert_eq!(reader.array(20), test_info_hash().as_slice());
    assert_eq!(reader.u32(), 1024);
    assert_eq!(reader.u64(), 81920);
    assert_eq!(reader.u64(), 1024);
    assert_eq!(reader.u32(), 10);
    assert_eq!(reader.array(10), b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xfe");
    assert_eq!(reader.u32(), 2);
    assert_eq!(reader.u32(), 1);
    assert_eq!(reader.u32(), 1024);
    assert_eq!(reader.u32(), 1);
    assert_eq!(reader.array(1), &[0x00]);
    assert_eq!(reader.u32(), 2);
    assert_eq!(reader.u32(), 512);
}

#[test]
fn test_load() {
    let dctx = initialize_bt_dctx(1024, 81920, &fixture_path("load-v0001"));
    let mut bt_runtime = BtRuntime::new();
    let mut piece_storage = TestPieceStorage::default();
    let info_file = DefaultBtProgressInfoFile::new(
        Rc::new(RefCell::new(dctx)),
        Some(Options::new()),
    );
    assert_eq!(info_file.get_filename(), format!("{}.aria2", fixture_path("load-v0001")));
    info_file
        .load(&mut piece_storage, Some(&mut bt_runtime))
        .expect("failed to load control file");

    assert_eq!(piece_storage.bitfield, saved_bitfield());
    assert_eq!(bt_runtime.get_upload_length_at_startup(), 1024);
    assert_eq!(piece_storage.pieces.len(), 2);
    assert_eq!(piece_storage.pieces[0].get_index(), 1);
    assert_eq!(piece_storage.pieces[0].get_length(), 1024);
    assert_eq!(piece_storage.pieces[0].get_bitfield_length(), 1);
    assert_eq!(piece_storage.pieces[0].get_bitfield(), &[0x00]);
    assert_eq!(piece_storage.pieces[1].get_index(), 2);
    assert_eq!(piece_storage.pieces[1].get_length(), 512);
}

#[test]
fn test_load_compat() {
    let dctx = initialize_bt_dctx(1024, 81920, &fixture_path("load"));
    let mut bt_runtime = BtRuntime::new();
    let mut piece_storage = TestPieceStorage::default();
    let info_file = DefaultBtProgressInfoFile::new(
        Rc::new(RefCell::new(dctx)),
        Some(Options::new()),
    );
    assert_eq!(info_file.get_filename(), format!("{}.aria2", fixture_path("load")));
    info_file
        .load(&mut piece_storage, Some(&mut bt_runtime))
        .expect("failed to load compatible control file");

    assert_eq!(piece_storage.bitfield, saved_bitfield());
    assert_eq!(bt_runtime.get_upload_length_at_startup(), 1024);
    assert_eq!(piece_storage.pieces.len(), 2);
    assert_eq!(piece_storage.pieces[0].get_index(), 1);
    assert_eq!(piece_storage.pieces[0].get_length(), 1024);
    assert_eq!(piece_storage.pieces[0].get_bitfield(), &[0x00]);
    assert_eq!(piece_storage.pieces[1].get_index(), 2);
    assert_eq!(piece_storage.pieces[1].get_length(), 512);
}

#[test]
fn test_save_non_bt() {
    let out_dir = output_dir();
    let base_path = out_dir.join("save-temp-non-bt").to_string_lossy().replace('\\', "/");
    let dctx = DownloadContext::with_params(1024, 81920, &base_path);
    let mut piece_storage = TestPieceStorage::new(
        saved_bitfield(),
        vec![
            PieceData::new(1, 1024, vec![0x00]),
            PieceData::new(2, 512, vec![0x00]),
        ],
    );
    let info_file = DefaultBtProgressInfoFile::new(
        Rc::new(RefCell::new(dctx)),
        Some(Options::new()),
    );
    assert_eq!(info_file.get_filename(), format!("{}.aria2", base_path));
    info_file.save(&mut piece_storage, None).expect("failed to save");

    let data = std::fs::read(info_file.get_filename()).expect("failed to read saved file");
    let mut reader = ByteReader::new(&data);
    assert_eq!(reader.array(2), b"\x00\x01");
    assert_eq!(reader.array(4), b"\x00\x00\x00\x00");
    assert_eq!(reader.u32(), 0);
    assert_eq!(reader.u32(), 1024);
    assert_eq!(reader.u64(), 81920);
    assert_eq!(reader.u64(), 0);
    assert_eq!(reader.u32(), 10);
    assert_eq!(reader.array(10), b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xfe");
    assert_eq!(reader.u32(), 2);
    assert_eq!(reader.u32(), 1);
    assert_eq!(reader.u32(), 1024);
    assert_eq!(reader.u32(), 1);
    assert_eq!(reader.array(1), &[0x00]);
    assert_eq!(reader.u32(), 2);
    assert_eq!(reader.u32(), 512);
}

#[test]
fn test_load_non_bt() {
    let dctx = DownloadContext::with_params(1024, 81920, &fixture_path("load-nonBt-v0001"));
    let mut piece_storage = TestPieceStorage::default();
    let info_file = DefaultBtProgressInfoFile::new(
        Rc::new(RefCell::new(dctx)),
        Some(Options::new()),
    );
    assert_eq!(
        info_file.get_filename(),
        format!("{}.aria2", fixture_path("load-nonBt-v0001"))
    );
    info_file.load(&mut piece_storage, None).expect("failed to load");

    assert_eq!(piece_storage.bitfield, saved_bitfield());
    assert_eq!(piece_storage.pieces.len(), 2);
    assert_eq!(piece_storage.pieces[0].get_index(), 1);
    assert_eq!(piece_storage.pieces[0].get_length(), 1024);
    assert_eq!(piece_storage.pieces[0].get_bitfield(), &[0x00]);
    assert_eq!(piece_storage.pieces[1].get_index(), 2);
    assert_eq!(piece_storage.pieces[1].get_length(), 512);
}

#[test]
fn test_load_non_bt_compat() {
    let dctx = DownloadContext::with_params(1024, 81920, &fixture_path("load-nonBt"));
    let mut piece_storage = TestPieceStorage::default();
    let info_file = DefaultBtProgressInfoFile::new(
        Rc::new(RefCell::new(dctx)),
        Some(Options::new()),
    );
    assert_eq!(
        info_file.get_filename(),
        format!("{}.aria2", fixture_path("load-nonBt"))
    );
    info_file.load(&mut piece_storage, None).expect("failed to load");

    assert_eq!(piece_storage.bitfield, saved_bitfield());
    assert_eq!(piece_storage.pieces.len(), 2);
    assert_eq!(piece_storage.pieces[0].get_index(), 1);
    assert_eq!(piece_storage.pieces[0].get_length(), 1024);
    assert_eq!(piece_storage.pieces[0].get_bitfield(), &[0x00]);
    assert_eq!(piece_storage.pieces[1].get_index(), 2);
    assert_eq!(piece_storage.pieces[1].get_length(), 512);
}

#[test]
fn test_load_non_bt_piece_length_shorter() {
    let mut option = Options::new();
    option.put("allow-piece-length-change", "true");
    let dctx = DownloadContext::with_params(512, 81920, &fixture_path("load-nonBt-v0001"));
    let mut piece_storage = TestPieceStorage::default();
    let info_file = DefaultBtProgressInfoFile::new(
        Rc::new(RefCell::new(dctx)),
        Some(option),
    );
    info_file.load(&mut piece_storage, None).expect("failed to load");

    let mut expected_bitfield = vec![0xff; 20];
    expected_bitfield[19] = 0xfc;
    assert_eq!(piece_storage.bitfield, expected_bitfield);
    assert_eq!(piece_storage.count_in_flight_piece(), 0);
}

#[test]
fn test_update_filename() {
    let dctx = DownloadContext::with_params(1024, 81920, &fixture_path("file1"));
    let dctx_rc = Rc::new(RefCell::new(dctx));
    let mut info_file = DefaultBtProgressInfoFile::new(
        Rc::clone(&dctx_rc),
        None,
    );
    assert_eq!(info_file.get_filename(), format!("{}.aria2", fixture_path("file1")));

    dctx_rc
        .borrow_mut()
        .get_first_file_entry_mut()
        .unwrap()
        .set_path(&fixture_path("file1.1"));
    assert_eq!(info_file.get_filename(), format!("{}.aria2", fixture_path("file1")));
    info_file.update_filename();
    assert_eq!(info_file.get_filename(), format!("{}.aria2", fixture_path("file1.1")));
}