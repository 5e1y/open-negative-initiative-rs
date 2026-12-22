//! A `.npy` table of half floats laid so it compresses five times better: each value as its difference from its
//! neighbours in the table's plane, the low bytes then the high ones. Whole numbers all along, so nothing is rounded.

/// The table's shape read off its header: where its values start, its rows, its columns and each cell's values.
fn shape(npy: &[u8]) -> Option<(usize, [usize; 3])> {
    let start = 10 + usize::from(u16::from_le_bytes([*npy.get(8)?, *npy.get(9)?]));
    let header = std::str::from_utf8(npy.get(10..start)?).ok()?;
    let dims: Vec<usize> = header.split("'shape': (").nth(1)?.split(')').next()?.split(',').filter_map(|d| d.trim().parse().ok()).collect();
    let [rows, columns, cell] = dims[..] else { return None };
    (header.contains("'descr': '<f2'") && npy.len() == start + rows * columns * cell * 2).then_some((start, [rows, columns, cell]))
}

/// A difference folded so a small one, either way, is a small number.
fn folded(d: u16) -> u16 {
    (d << 1) ^ (((d as i16) >> 15) as u16)
}

fn unfolded(z: u16) -> u16 {
    (z >> 1) ^ (z & 1).wrapping_neg()
}

/// `npy` as its header, then its differences' low bytes, then their high ones; none if it is no table of half floats.
pub fn woven(npy: &[u8]) -> Option<Vec<u8>> {
    let (start, [rows, columns, cell]) = shape(npy)?;
    let body = &npy[start..];
    let at = |i: usize, j: usize, k: usize| {
        let b = ((i * columns + j) * cell + k) * 2;
        u16::from_le_bytes([body[b], body[b + 1]])
    };
    let mut differences = Vec::with_capacity(rows * columns * cell);
    for i in 0..rows {
        for j in 0..columns {
            for k in 0..cell {
                let up = if i > 0 { at(i - 1, j, k) } else { 0 };
                let left = if j > 0 { at(i, j - 1, k) } else { 0 };
                let corner = if i > 0 && j > 0 { at(i - 1, j - 1, k) } else { 0 };
                differences.push(folded(at(i, j, k).wrapping_sub(up).wrapping_sub(left).wrapping_add(corner)));
            }
        }
    }
    let mut out = npy[..start].to_vec();
    out.extend(differences.iter().map(|d| *d as u8));
    out.extend(differences.iter().map(|d| (d >> 8) as u8));
    Some(out)
}

/// The `.npy` file `woven` was given.
pub fn unwoven(woven: &[u8]) -> Option<Vec<u8>> {
    let (start, [rows, columns, cell]) = shape(woven)?;
    let (low, high) = woven[start..].split_at(rows * columns * cell);
    let wide = columns * cell;
    // A row's running sum along the columns, added to the row above, undoes both differences at once.
    let (mut above, mut along) = (vec![0u16; wide], vec![0u16; cell]);
    let mut out = Vec::with_capacity(woven.len());
    out.extend_from_slice(&woven[..start]);
    for (low, high) in low.chunks_exact(wide).zip(high.chunks_exact(wide)) {
        along.fill(0);
        for ((above, low), high) in above.chunks_exact_mut(cell).zip(low.chunks_exact(cell)).zip(high.chunks_exact(cell)) {
            for k in 0..cell {
                along[k] = along[k].wrapping_add(unfolded(u16::from_le_bytes([low[k], high[k]])));
                above[k] = above[k].wrapping_add(along[k]);
            }
        }
        out.extend(above.iter().flat_map(|v| v.to_le_bytes()));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npy(rows: usize, columns: usize, cell: usize, values: impl Iterator<Item = u16>) -> Vec<u8> {
        let header = format!("{{'descr': '<f2', 'fortran_order': False, 'shape': ({rows}, {columns}, {cell}), }}\n");
        let mut out = b"\x93NUMPY\x01\x00".to_vec();
        out.extend((header.len() as u16).to_le_bytes());
        out.extend(header.as_bytes());
        out.extend(values.take(rows * columns * cell).flat_map(u16::to_le_bytes));
        out
    }

    #[test]
    fn a_table_comes_back_to_the_bit_whatever_its_values() {
        // Every half float there is, the largest and the not-a-numbers included, in an order of no pattern.
        let table = npy(64, 32, 32, (0..=u16::MAX).map(|i| i.wrapping_mul(40_503)));
        let laid = woven(&table).unwrap();
        assert_eq!(laid.len(), table.len());
        assert_eq!(unwoven(&laid).unwrap(), table);
        // Twin: one difference moved is another table.
        let mut moved = laid.clone();
        *moved.last_mut().unwrap() ^= 1;
        assert_ne!(unwoven(&moved).unwrap(), table);
        assert!(woven(b"no table").is_none() && unwoven(&laid[..laid.len() - 1]).is_none());
    }

    #[test]
    fn a_smooth_table_compresses_better_laid_than_plain() {
        let smooth = npy(48, 48, 16, (0..48u32 * 48 * 16).map(|n| (0x3000 + (n / 768) * 37 + (n / 16 % 48) * 53 + (n % 16) * 911) as u16));
        let (plain, laid) = (crate::deflated(&smooth).len(), crate::deflated(&woven(&smooth).unwrap()).len());
        assert!(laid * 4 < plain, "{laid} laid, {plain} plain");
    }
}
