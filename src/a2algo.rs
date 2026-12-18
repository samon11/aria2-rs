//! Migrated from aria2 `a2algo.h`.
//!
//! Small generic algorithms shared across the code base.

/// Returns the start index and length of the longest run of consecutive
/// integers in `data` (each element equal to the previous one plus one).
///
/// The C++ original returns a `std::pair<size_t*, size_t>` (pointer to the
/// start of the run and its length). The Rust port returns the equivalent
/// `(start_index, length)` pair.
///
/// For an empty slice this returns `(0, 0)`.
///
/// # Examples
///
/// ```ignore
/// let a = [1, 2, 3, 4, 7, 10, 11, 12, 13, 14, 15, 100, 112, 113, 114];
/// assert_eq!(aria2_rs::a2algo::max_sequence(&a), (5, 6));
/// ```
pub fn max_sequence(data: &[usize]) -> (usize, usize) {
    let mut max_first = data.len();
    let mut max_len = 0;
    let mut i = 0;
    while i < data.len() {
        let seq_first = i;
        let mut len = 1;
        let mut prev = seq_first;
        i += 1;
        while i < data.len() && data[prev] + 1 == data[i] {
            len += 1;
            prev = i;
            i += 1;
        }
        if max_len < len {
            max_len = len;
            max_first = seq_first;
        }
    }
    (max_first, max_len)
}