// Migrated from aria2-src/test/PeerSessionResourceTest.cc

use aria2_rs::bittorrent::peer_session_resource::{
    ExtensionMessageRegistry, PeerSessionResource,
};

const CHUNK_LENGTH: usize = 1024; // 1_k
const TOTAL_LENGTH: usize = 1024 * 1024; // 1_m

fn setup() -> PeerSessionResource {
    PeerSessionResource::new(CHUNK_LENGTH, TOTAL_LENGTH)
}

#[test]
fn test_peer_allowed_index_set_contains() {
    let mut res = setup();

    res.add_peer_allowed_index(567);
    res.add_peer_allowed_index(789);

    assert!(res.peer_allowed_index_set_contains(567));
    assert!(res.peer_allowed_index_set_contains(789));
    assert!(!res.peer_allowed_index_set_contains(123));
}

#[test]
fn test_am_allowed_index_set_contains() {
    let mut res = setup();

    res.add_am_allowed_index(567);
    res.add_am_allowed_index(789);

    assert!(res.am_allowed_index_set_contains(567));
    assert!(res.am_allowed_index_set_contains(789));
    assert!(!res.am_allowed_index_set_contains(123));
}

#[test]
fn test_has_all_pieces() {
    let mut res = setup();

    assert!(!res.has_all_pieces());
    res.mark_seeder();
    assert!(res.has_all_pieces());
}

#[test]
fn test_has_piece() {
    let mut res = setup();

    assert!(!res.has_piece(300));
    res.update_bitfield(300, 1);
    assert!(res.has_piece(300));
    res.update_bitfield(300, 0);
    assert!(!res.has_piece(300));
}

#[test]
fn test_update_upload_length() {
    let mut res = setup();

    assert_eq!(res.upload_length(), 0);
    res.update_upload_length(100);
    res.update_upload_length(200);
    assert_eq!(res.upload_length(), 300);
}

#[test]
fn test_update_download_length() {
    let mut res = setup();

    assert_eq!(res.download_length(), 0);
    res.update_download(100);
    res.update_download(200);
    assert_eq!(res.download_length(), 300);
}

#[test]
fn test_extended_message_enabled() {
    let mut res = setup();

    assert!(!res.extended_messaging_enabled());
    res.set_extended_messaging_enabled(true);
    assert!(res.extended_messaging_enabled());
    res.set_extended_messaging_enabled(false);
    assert!(!res.extended_messaging_enabled());
}

#[test]
fn test_get_extension_message_id() {
    let mut res = setup();

    res.add_extension(ExtensionMessageRegistry::UtPex, 9);
    assert_eq!(
        res.get_extension_message_id(ExtensionMessageRegistry::UtPex),
        9
    );
    assert_eq!(
        res.get_extension_message_id(ExtensionMessageRegistry::UtMetadata),
        0
    );

    assert_eq!(res.get_extension_name(9), Some("ut_pex"));
    assert_eq!(res.get_extension_name(10), None);
}

#[test]
fn test_fast_extension_enabled() {
    let mut res = setup();

    assert!(!res.fast_extension_enabled());
    res.set_fast_extension_enabled(true);
    assert!(res.fast_extension_enabled());
    res.set_fast_extension_enabled(false);
    assert!(!res.fast_extension_enabled());
}

#[test]
fn test_snubbing() {
    let mut res = setup();

    assert!(!res.snubbing());
    res.set_snubbing(true);
    assert!(res.snubbing());
    res.set_snubbing(false);
    assert!(!res.snubbing());
}

#[test]
fn test_am_choking() {
    let mut res = setup();

    assert!(res.am_choking());
    res.set_am_choking(false);
    assert!(!res.am_choking());
    res.set_am_choking(true);
    assert!(res.am_choking());
}

#[test]
fn test_am_interested() {
    let mut res = setup();

    assert!(!res.am_interested());
    res.set_am_interested(true);
    assert!(res.am_interested());
    res.set_am_interested(false);
    assert!(!res.am_interested());
}

#[test]
fn test_peer_choking() {
    let mut res = setup();

    assert!(res.peer_choking());
    res.set_peer_choking(false);
    assert!(!res.peer_choking());
    res.set_peer_choking(true);
    assert!(res.peer_choking());
}

#[test]
fn test_peer_interested() {
    let mut res = setup();

    assert!(!res.peer_interested());
    res.set_peer_interested(true);
    assert!(res.peer_interested());
    res.set_peer_interested(false);
    assert!(!res.peer_interested());
}

#[test]
fn test_choking_required() {
    let mut res = setup();

    assert!(res.choking_required());
    res.set_choking_required(false);
    assert!(!res.choking_required());
    res.set_choking_required(true);
    assert!(res.choking_required());
}

#[test]
fn test_opt_unchoking() {
    let mut res = setup();

    assert!(!res.opt_unchoking());
    res.set_opt_unchoking(true);
    assert!(res.opt_unchoking());
    res.set_opt_unchoking(false);
    assert!(!res.opt_unchoking());
}

#[test]
fn test_should_be_choking() {
    let mut res = setup();

    assert!(res.should_be_choking());
    res.set_choking_required(false);
    assert!(!res.should_be_choking());
    res.set_choking_required(true);
    res.set_opt_unchoking(true);
    assert!(!res.should_be_choking());
}

#[test]
fn test_count_outstanding_request() {
    // Mirrors PeerSessionResourceTest::testCountOutstandingRequest:
    // installs a MockBtMessageDispatcher and expects 0 outstanding uploads.
    use std::cell::RefCell;
    use std::rc::Rc;

    use aria2_rs::bittorrent::default_bt_message_dispatcher::RequestSlot;
    use aria2_rs::bittorrent::message::{BtMessageDispatcher, QueuedBtMessage};

    /// Mirrors test/MockBtMessageDispatcher.h: every operation is a no-op
    /// and countOutstandingRequest / countOutstandingUpload return 0.
    struct MockBtMessageDispatcher;

    impl BtMessageDispatcher for MockBtMessageDispatcher {
        fn add_message_to_queue(&mut self, _message: Box<dyn QueuedBtMessage>) {}
        fn do_choked_action(&mut self) {}
        fn do_cancel_sending_piece_action(
            &mut self,
            _index: usize,
            _begin: i32,
            _length: i32,
        ) {
        }
        fn get_outstanding_request(
            &self,
            _index: usize,
            _begin: i32,
            _length: i32,
        ) -> Option<Rc<RefCell<RequestSlot>>> {
            None
        }
        fn remove_outstanding_request(&mut self, _slot: &Rc<RefCell<RequestSlot>>) {}
        fn count_outstanding_upload(&self) -> usize {
            0
        }
    }

    let mut res = setup();
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockBtMessageDispatcher));
    res.set_bt_message_dispatcher(dispatcher);

    assert_eq!(res.count_outstanding_upload(), 0);
}