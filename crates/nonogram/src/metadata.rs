use crate::report::PhotoError;

/// The photo without its metadata, such as where it was taken, for sending to
/// someone else. It decodes to the same pixels, so it gets the same check.
pub fn without_metadata(photo: &[u8]) -> Result<Vec<u8>, PhotoError> {
    nonogram_vision::without_metadata(photo).map_err(|err| PhotoError::ImageDecode(err.to_string()))
}
