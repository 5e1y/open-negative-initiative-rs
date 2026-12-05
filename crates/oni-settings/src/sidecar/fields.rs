//! The field setters: each reads the sidecar, changes one field and writes it back, the sidecar held from the read to the
//! rename, its settings as read: a write posted keeps the field, and a field set keeps every edit, dropping none.

use super::{Error, ExifLine, WriteOptions, held, laid_now, original_present, pending, read_stored as read, write_bytes};
use crate::document::{AutoBalance, AutoWhite};
use crate::date::Date;
use crate::modes::Medal;
use crate::settings::PipelineSettings;
use std::path::Path;

/// Reads, transforms and writes back; false on a sidecar kept read-only and when nothing changed. A write posted for
/// the sidecar lands first, so the transform takes its settings.
pub fn update(original: &Path, mosaic: bool, transform: impl FnOnce(&PipelineSettings) -> PipelineSettings) -> Result<bool, Error> {
    let _wait = crate::waits::wait("sidecar::update");
    pending::settle(&[original]);
    let _held = held::hold(original);
    let loaded = read(original, mosaic)?;
    if !loaded.writable {
        return Ok(false);
    }
    let next = transform(&loaded.settings);
    if next == loaded.settings {
        return Ok(false);
    }
    laid_now(&next, original, WriteOptions::default())?;
    Ok(true)
}

/// Sets a label without touching the settings or the revision.
pub fn set_label(label: Medal, original: &Path, mosaic: bool) -> Result<(), Error> {
    let _wait = crate::waits::wait("sidecar::set_label");
    let _held = held::hold(original);
    original_present(original)?;
    // An unreadable sidecar is an error, never rewritten as defaults around the one field.
    let existing = read(original, mosaic)?;
    existing.standing()?;
    let settings = existing.settings.clone();
    write_bytes(
        &settings,
        original,
        WriteOptions {
            imported_at: existing.imported_at,
            label: Some(label),
            preserving_revision: true,
            ..WriteOptions::default()
        },
    )
}

/// Sets the frame's EXIF, the settings and the revision untouched; a frame never touched gains no
/// sidecar for an empty line.
pub fn set_exif(exif: ExifLine, original: &Path, mosaic: bool) -> Result<(), Error> {
    let _wait = crate::waits::wait("sidecar::set_exif");
    let _held = held::hold(original);
    original_present(original)?;
    // An unreadable sidecar is an error, never rewritten as defaults around the one field.
    let existing = read(original, mosaic)?;
    existing.standing()?;
    // The same line, an empty one beside no sidecar included, writes nothing.
    if existing.exif == exif {
        return Ok(());
    }
    let settings = existing.settings.clone();
    write_bytes(
        &settings,
        original,
        WriteOptions {
            imported_at: existing.imported_at,
            label: Some(existing.label),
            exif: Some(exif),
            preserving_revision: true,
            ..WriteOptions::default()
        },
    )
}

/// Marks the photo in the ONI Trash, or back on `None`; false on a newer format, an unreadable one or
/// one held back an error, and a missing original `Unreachable` before its absent sidecar could read as a fresh photo.
pub fn set_trashed(date: Option<Date>, original: &Path, mosaic: bool) -> Result<bool, Error> {
    let _wait = crate::waits::wait("sidecar::set_trashed");
    let _held = held::hold(original);
    original_present(original)?;
    let existing = read(original, mosaic)?;
    if let Some(why) = existing.held_back {
        return Err(Error::Held(why));
    }
    if !existing.writable {
        return Ok(false);
    }
    if existing.trashed_at == date {
        return Ok(true);
    }
    let options = WriteOptions { trashed_at: Some(date), preserving_revision: true, ..WriteOptions::default() };
    write_bytes(&existing.settings, original, options)?;
    Ok(true)
}

/// The balance kept with the frame; `None` when absent, unreadable or written for another file.
pub fn auto_balance(original: &Path, mosaic: bool) -> Option<AutoBalance> {
    let _wait = crate::waits::wait("sidecar::auto_balance");
    read(original, mosaic).ok().filter(|l| !l.foreign)?.auto_balance
}

/// Keeps `balance` with the frame, the settings and the revision as they stand; only in a sidecar
/// written for this file, never seeding one. Whether it wrote.
pub fn set_auto_balance(original: &Path, mosaic: bool, balance: &AutoBalance) -> Result<bool, Error> {
    let _wait = crate::waits::wait("sidecar::set_auto_balance");
    let _held = held::hold(original);
    original_present(original)?;
    let existing = read(original, mosaic)?;
    if !existing.writable || existing.foreign || existing.is_new || existing.auto_balance.as_ref() == Some(balance) {
        return Ok(false);
    }
    let options = WriteOptions { auto_balance: Some(Some(balance.clone())), preserving_revision: true, ..WriteOptions::default() };
    write_bytes(&existing.settings, original, options)?;
    Ok(true)
}

/// The White point kept with the frame; `None` when absent, unreadable or written for another file.
pub fn auto_white(original: &Path, mosaic: bool) -> Option<AutoWhite> {
    let _wait = crate::waits::wait("sidecar::auto_white");
    read(original, mosaic).ok().filter(|l| !l.foreign)?.auto_white
}

/// Keeps `white` with the frame as `set_auto_balance` keeps a balance: only in a sidecar written for this file, never
/// seeding one. Whether it wrote.
pub fn set_auto_white(original: &Path, mosaic: bool, white: &AutoWhite) -> Result<bool, Error> {
    let _wait = crate::waits::wait("sidecar::set_auto_white");
    let _held = held::hold(original);
    original_present(original)?;
    let existing = read(original, mosaic)?;
    if !existing.writable || existing.foreign || existing.is_new || existing.auto_white.as_ref() == Some(white) {
        return Ok(false);
    }
    let options = WriteOptions { auto_white: Some(white.clone()), preserving_revision: true, ..WriteOptions::default() };
    write_bytes(&existing.settings, original, options)?;
    Ok(true)
}
