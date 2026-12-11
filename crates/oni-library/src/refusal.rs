//! What a sidecar write that did not happen says, in the reader's language: the cause typed by the
//! sidecar, the photos named, so a refusal never reads as a success or a bare system error.

use crate::names::Platform;
use oni_i18n::{tr, trn};
use oni_settings::migrate::Refusal;
use oni_settings::sidecar::Error;

/// One refused write, its cause in words.
pub fn said(error: &Error) -> String {
    match error {
        Error::Unreachable => tr("The original cannot be found, its disk disconnected or the file moved. Nothing was changed.").into(),
        Error::Newer => tr("A newer version of ONI wrote these settings, and this one never rewrites them.").into(),
        Error::TooLong => tr("The photo's name is too long for a settings file beside it. Shorten the name to keep its edits.").into(),
        Error::Held(why) => held_back(why),
        other => other.to_string(),
    }
}

/// Why a photo's settings of an earlier format stay as they are, so it opens read-only.
pub fn held_back(why: &Refusal) -> String {
    match why {
        Refusal::Unwritable(_) => tr("This photo's settings are in an earlier format and its disk refuses to be written."),
        Refusal::ScanUnknown => tr("This photo's settings are in an earlier format and its original could not be read to place its dust strokes."),
        Refusal::CameraUnknown => tr("This photo's settings are in an earlier format and its original could not be read to keep its colours."),
        Refusal::Away => tr("This photo's settings are in an earlier format and its original is not downloaded."),
        Refusal::MatrixUnknown => tr("This photo's settings are in an earlier format and this computer does not know the colour matrix its camera was edited under."),
        Refusal::Foreign => tr("This photo's settings file was written for another photo of the same name."),
        Refusal::Drafts(_) => tr("This photo's settings are in an earlier format and its folder's Prepare the Roll file could not be read or written."),
        Refusal::Newer(_) => tr("A newer version of ONI wrote these settings, and this one never rewrites them."),
        Refusal::Unreadable(_) | Refusal::Unverified | Refusal::Moved => tr("This photo's settings are in an earlier format and could not be brought up to date."),
    }
    .into()
}

/// What a refusal of the disk means, in words a reader knows; the system's own message for the rest.
pub fn cause(error: &std::io::Error) -> String {
    use std::io::ErrorKind;
    if held(error, Platform::THIS) {
        return tr("another app is using it").into();
    }
    match error.kind() {
        ErrorKind::NotFound => tr("it is no longer there").into(),
        ErrorKind::PermissionDenied => tr("it cannot be written to").into(),
        ErrorKind::AlreadyExists => tr("an item of that name is already there").into(),
        ErrorKind::ReadOnlyFilesystem => tr("its disk is read-only").into(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => tr("the disk is full").into(),
        ErrorKind::InvalidFilename => tr("the disk refuses that name").into(),
        _ => error.to_string(),
    }
}

/// Whether another program holds the file open: busy anywhere, a sharing or a lock violation on
/// Windows (32, 33), as an indexer, a cloud client or an antivirus leaves it for a moment.
pub fn held(error: &std::io::Error, platform: Platform) -> bool {
    error.kind() == std::io::ErrorKind::ResourceBusy || (platform == Platform::Windows && matches!(error.raw_os_error(), Some(32 | 33)))
}

/// Why a folder kept its name; Windows denies a folder holding a file another app has open.
pub fn rename_refused(error: &std::io::Error, platform: Platform) -> String {
    if held(error, platform) || denied_on_windows(error, platform) {
        return tr("The folder could not be renamed: a file in it is open in another app. Close that app, then try again.").into();
    }
    oni_i18n::tr!("The folder could not be renamed: {error}", error = cause(error))
}

/// Windows' "access is denied" (5) on a rename: a file open inside the folder, more often than a right.
pub(crate) fn denied_on_windows(error: &std::io::Error, platform: Platform) -> bool {
    platform == Platform::Windows && error.raw_os_error() == Some(5)
}

/// Why photos were left out because their originals are not on disk.
pub(crate) fn why_gone(count: usize) -> String {
    trn(
        "its original cannot be found, its disk disconnected or the file moved. Nothing was changed.",
        "their originals cannot be found, their disk disconnected or the files moved. Nothing was changed.",
        count as u64,
    )
}

/// Why photos were left out, said beside others that went ahead: no "Nothing was changed".
pub(crate) fn why_unreachable(count: usize) -> String {
    trn(
        "its original cannot be found, its disk disconnected or the file moved.",
        "their originals cannot be found, their disk disconnected or the files moved.",
        count as u64,
    )
}

/// The one sentence a gesture says for the photos whose originals it could not reach.
pub fn left_out(count: usize) -> String {
    let head = trn("One photo was left out", "{n} photos were left out", count as u64);
    tr!("{head}: {why}", head = head, why = why_gone(count))
}
