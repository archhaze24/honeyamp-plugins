//! Stateless helpers for music sources that page through a numbered catalogue.
//! Keep opaque server cursors, access credentials and caches with their provider.

/// Read a zero-based page number. Only an absent cursor means the initial page.
///
/// # Errors
/// Rejects empty or non-decimal input and indices above the provider's inclusive limit.
pub fn page_index(cursor: Option<&str>, max: u32) -> Result<u32, &'static str> {
    let Some(value) = cursor else { return Ok(0) };
    if value.is_empty() || value.len() > 10 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid cursor");
    }
    value.parse::<u32>().ok().filter(|&page| page <= max).ok_or("Invalid cursor")
}

/// Return a cursor only when the provider can supply a further page.
/// Pass false for an empty page, even if the server advertises more results.
pub fn next_cursor(index: u32, max: u32, has_more: bool) -> Option<String> {
    (has_more && index < max).then(|| (index + 1).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors_round_trip_without_wrapping_at_the_limit() {
        assert_eq!(page_index(None, 0), Ok(0));
        let last = next_cursor(u32::MAX - 1, u32::MAX, true);
        assert_eq!(page_index(last.as_deref(), u32::MAX), Ok(u32::MAX));
        assert_eq!(next_cursor(u32::MAX, u32::MAX, true), None);
        assert_eq!(next_cursor(0, 5, false), None);
        assert_eq!(next_cursor(5, 5, true), None);
    }

    #[test]
    fn malformed_or_out_of_range_input_never_restarts_a_listing() {
        for value in ["", "+1", "-0", " 1", "3 ", "１２", "11", "4294967296", "00000000001"] {
            assert!(page_index(Some(value), 10).is_err());
        }
    }
}
