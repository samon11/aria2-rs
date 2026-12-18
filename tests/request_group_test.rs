//! Integration tests for RequestGroup module (migrated from RequestGroupTest.cc)

use aria2_rs::request_group::{RequestGroup, ErrorCode, HaltReason};
use aria2_rs::download_context::DownloadContext;
use aria2_rs::option::Options;
use std::rc::Rc;
use std::cell::RefCell;

#[test]
fn test_get_first_file_path() {
    let option = Options::new();
    let mut ctx = DownloadContext::new(1024, 1024);
    ctx.set_file_entries(vec![
        aria2_rs::download_context::FileEntry::new("/tmp/myfile", 1024, 0)
    ]);
    
    let mut group = RequestGroup::new(1, option);
    group.set_download_context(Rc::new(RefCell::new(ctx)));
    
    assert_eq!(group.get_first_file_path(), "/tmp/myfile");
    
    group.mark_in_memory_download();

    // C++ File::getBasename strips the directory part.
    assert_eq!(group.get_first_file_path(), "[MEMORY]myfile");
}

#[test]
fn test_try_auto_file_renaming() {
    let mut option = Options::new();
    let mut ctx = DownloadContext::with_params(1024, 1024, "/tmp/myfile");
    ctx.set_file_entries(vec![
        aria2_rs::download_context::FileEntry::new("/tmp/myfile", 1024, 0)
    ]);
    
    let mut group = RequestGroup::new(1, option.clone());
    group.set_download_context(Rc::new(RefCell::new(ctx)));
    
    option.put("auto-file-renaming", "false");
    
    let result = group.try_auto_file_renaming();
    match result {
        Err(ErrorCode::FILE_ALREADY_EXISTS) => {}
        _ => panic!("Expected FILE_ALREADY_EXISTS error"),
    }
    
    option.put("auto-file-renaming", "true");
    // Rust's Options clone is a deep copy (C++ shares the Option via
    // shared_ptr), so recreate the group to observe the updated option.
    let old_ctx = group.download_context.take().unwrap();
    let mut group = RequestGroup::new(1, option.clone());
    group.set_download_context(old_ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), "/tmp/myfile.1");
    
    let ctx = group.download_context.take().unwrap();
    ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path("/tmp/myfile.txt");
    group.set_download_context(ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), "/tmp/myfile.1.txt");
    
    let ctx = group.download_context.take().unwrap();
    ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path("/tmp.txt/myfile");
    group.set_download_context(ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), "/tmp.txt/myfile.1");
    
    let ctx = group.download_context.take().unwrap();
    ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path("/tmp.txt/myfile.txt");
    group.set_download_context(ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), "/tmp.txt/myfile.1.txt");
    
    let ctx = group.download_context.take().unwrap();
    ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path(".bashrc");
    group.set_download_context(ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), ".bashrc.1");
    
    let ctx = group.download_context.take().unwrap();
    ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path(".bashrc.txt");
    group.set_download_context(ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), ".bashrc.1.txt");
    
    let ctx = group.download_context.take().unwrap();
    ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path("/tmp.txt/.bashrc");
    group.set_download_context(ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), "/tmp.txt/.bashrc.1");
    
    let ctx = group.download_context.take().unwrap();
    ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path("/tmp.txt/.bashrc.txt");
    group.set_download_context(ctx);
    group.try_auto_file_renaming().unwrap();
    assert_eq!(group.get_first_file_path(), "/tmp.txt/.bashrc.1.txt");
}

#[test]
fn test_create_download_result() {
    let option = Options::new();
    let piece_length = 1024;
    let total_length = 1024 * 1024;
    let mut ctx = DownloadContext::with_params(piece_length, total_length as u64, "/tmp/myfile");
    ctx.set_file_entries(vec![
        aria2_rs::download_context::FileEntry::new("/tmp/myfile", total_length as u64, 0)
    ]);
    
    let mut group = RequestGroup::new(1, option);
    group.set_download_context(Rc::new(RefCell::new(ctx)));
    group.init_piece_storage();
    
    {
        let result = group.create_download_result();
        
        assert_eq!(result.file_entries[0].get_path(), "/tmp/myfile");
        assert_eq!(result.file_entries.last().unwrap().get_last_offset(), total_length as i64);
        assert_eq!(result.session_download_length, 0);
        assert_eq!(result.session_time, 0);
        assert_eq!(result.result, ErrorCode::UnknownError);
        
        group.set_halt_requested(true, HaltReason::UserRequest);
        let result = group.create_download_result();
        assert_eq!(result.result, ErrorCode::REMOVED);
        
        group.set_halt_requested(true, HaltReason::ShutdownSignal);
        let result = group.create_download_result();
        assert_eq!(result.result, ErrorCode::IN_PROGRESS);
    }
    
    {
        group.set_last_error_code(ErrorCode::RESOURCE_NOT_FOUND);
        let result = group.create_download_result();
        assert_eq!(result.result, ErrorCode::RESOURCE_NOT_FOUND);
    }
    
    {
        if let Some(piece_storage) = group.get_piece_storage() {
            piece_storage.mark_all_pieces_done();
        }
        let result = group.create_download_result();
        assert_eq!(result.result, ErrorCode::FINISHED);
    }
}