//! Exact integer comparisons. No floats.

use core::cmp::Ordering;

/// The full 256-bit product of two `u128` values, as `(high, low)` halves.
/// Tuples compare lexicographically, so the result can be compared directly.
pub fn mul_wide(a: u128, b: u128) -> (u128, u128) {
    const MASK: u128 = u64::MAX as u128;
    let (a_hi, a_lo) = (a >> 64, a & MASK);
    let (b_hi, b_lo) = (b >> 64, b & MASK);
    let lo_lo = a_lo * b_lo;
    let lo_hi = a_lo * b_hi;
    let hi_lo = a_hi * b_lo;
    let hi_hi = a_hi * b_hi;
    // Below 3 * 2^64, so it cannot overflow.
    let mid = (lo_lo >> 64) + (lo_hi & MASK) + (hi_lo & MASK);
    let low = (lo_lo & MASK) | (mid << 64);
    let high = hi_hi + (lo_hi >> 64) + (hi_lo >> 64) + (mid >> 64);
    (high, low)
}

/// Compares `num_a / den_a` with `num_b / den_b` exactly, by cross-multiplying.
/// Denominators must be positive.
pub fn compare_ratios(num_a: u128, den_a: u128, num_b: u128, den_b: u128) -> Ordering {
    mul_wide(num_a, den_b).cmp(&mul_wide(num_b, den_a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_wide_matches_known_products() {
        assert_eq!(mul_wide(0, u128::MAX), (0, 0));
        assert_eq!(mul_wide(3, 5), (0, 15));
        assert_eq!(mul_wide(1 << 64, 1 << 64), (1, 0));
        // (2^128 - 1)^2 = 2^256 - 2^129 + 1
        assert_eq!(mul_wide(u128::MAX, u128::MAX), (u128::MAX - 1, 1));
        // (2^64 - 1)(2^64 + 1) = 2^128 - 1
        let m = u64::MAX as u128;
        assert_eq!(mul_wide(m, m + 2), (0, u128::MAX));
        // Products of four u64 maxima: (2^64-1)^4 high half = (2^64-1)^4 >> 128.
        let sq = m * m;
        let (high, low) = mul_wide(sq, sq);
        assert_eq!(low, sq.wrapping_mul(sq));
        assert_eq!(high, 0xFFFF_FFFF_FFFF_FFFC_0000_0000_0000_0005u128);
    }

    #[test]
    fn compare_ratios_is_exact() {
        assert_eq!(compare_ratios(2, 3, 4, 6), Ordering::Equal);
        assert_eq!(compare_ratios(2, 3, 3, 5), Ordering::Greater);
        let big = u128::MAX;
        assert_eq!(
            compare_ratios(big, big - 1, big - 1, big - 2),
            Ordering::Less
        );
    }
}
