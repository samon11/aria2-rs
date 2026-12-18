//! Resolution of dependent downloads that reference torrent metadata.
//!
//! Migrated from aria2 `BtDependency.h` / `BtDependency.cc`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::download_context::{DownloadContext, FileEntry};
use crate::request_group::RequestGroup;
use crate::bittorrent::helper;

/// Resolves a dependant download against a dependee that downloaded torrent
/// metadata.
pub struct BtDependency<'a> {
    dependant: &'a mut RequestGroup,
    dependee: Option<&'a RequestGroup>,
}

impl<'a> BtDependency<'a> {
    /// Creates a resolver. A `None` dependee means there is nothing to
    /// resolve.
    pub fn new(dependant: &'a mut RequestGroup, dependee: Option<&'a RequestGroup>) -> Self {
        Self {
            dependant,
            dependee,
        }
    }

    /// Resolves the dependency.
    ///
    /// Returns `true` when the dependant may proceed (with or without
    /// BitTorrent attributes), and `false` when the dependee is still
    /// running.
    pub fn resolve(&mut self) -> bool {
        let Some(dependee) = self.dependee else {
            return true;
        };
        if dependee.get_num_command() != 0 {
            return false;
        }
        if !dependee.download_finished() {
            // The dependee failed. Continue without BitTorrent attributes.
            return true;
        }

        let content = match downloaded_content(dependee) {
            Ok(content) => content,
            Err(_) => return true,
        };

        let option = self.dependant.get_option().clone();
        let mut context = DownloadContext::new(0, 0);
        let dependee_has_bt = dependee
            .download_context
            .as_ref()
            .map(|dctx| dctx.borrow().has_torrent_attrs())
            .unwrap_or(false);

        let load_result = if dependee_has_bt {
            let attrs = dependee
                .download_context
                .as_ref()
                .unwrap()
                .borrow()
                .get_torrent_attrs()
                .cloned()
                .unwrap_or_default();
            let metadata = String::from_utf8_lossy(&content);
            let torrent = helper::metadata2_torrent(&metadata, &attrs);
            helper::load_from_memory(torrent.as_bytes(), &mut context, &option, None)
        } else {
            helper::load_from_memory(&content, &mut context, &option, None).and_then(|()| {
                if let Some(attrs) = context.get_torrent_attrs_mut() {
                    helper::adjust_announce_uri(attrs, &option);
                }
                Ok(())
            })
        };
        if load_result.is_err() {
            return true;
        }

        if apply_file_entries(&mut context, self.dependant).is_err() {
            return true;
        }

        self.dependant
            .set_download_context(Rc::new(RefCell::new(context)));
        true
    }
}

fn downloaded_content(dependee: &RequestGroup) -> Result<Vec<u8>, String> {
    if let Some(content) = dependee.get_in_memory_content() {
        return Ok(content);
    }
    let path = dependee.get_first_file_path();
    std::fs::read(&path).map_err(|e| format!("Failed to read torrent file {}: {}", path, e))
}

fn apply_file_entries(context: &mut DownloadContext, dependant: &RequestGroup) -> Result<(), String> {
    let dependant_entries = dependant
        .download_context
        .as_ref()
        .map(|dctx| dctx.borrow().get_file_entries().to_vec())
        .unwrap_or_default();

    {
        let context_entries = context.get_file_entries_mut();
        for entry in context_entries.iter_mut() {
            entry.set_requested(false);
        }
    }

    let context_len = context.get_file_entries().len();
    if context_len == 1 && dependant_entries.len() == 1
        && dependant_entries[0].get_original_name().is_empty()
    {
        let context_entry = &mut context.get_file_entries_mut()[0];
        copy_values(context_entry, &dependant_entries[0]);
        return Ok(());
    }

    let mut sorted: Vec<usize> = (0..context_len).collect();
    sorted.sort_by(|&left, &right| {
        context.get_file_entries()[left]
            .get_original_name()
            .cmp(&context.get_file_entries()[right].get_original_name())
    });

    for dependant_entry in &dependant_entries {
        let original_name = dependant_entry.get_original_name();
        let pos = sorted
            .binary_search_by(|&idx| {
                context.get_file_entries()[idx]
                    .get_original_name()
                    .cmp(&original_name)
            })
            .map_err(|_| format!("No entry {} in torrent file", original_name))?;
        let context_entry = &mut context.get_file_entries_mut()[sorted[pos]];
        copy_values(context_entry, dependant_entry);
    }
    Ok(())
}

fn copy_values(destination: &mut FileEntry, source: &FileEntry) {
    destination.set_requested(true);
    destination.set_path(source.get_path());
    for uri in source.get_remaining_uris() {
        destination.add_uri(&uri);
    }
    destination.set_max_connection_per_server(source.get_max_connection_per_server());
    destination.set_unique_protocol(source.is_unique_protocol());
}