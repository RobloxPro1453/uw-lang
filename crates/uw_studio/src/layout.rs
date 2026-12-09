//! Layered (Sugiyama-style) top-down layout. Pure maths, no drawing.
//! Layers come from the caller (breadth-first depth); here we order nodes inside
//! a layer (barycenter sweeps), assign x (parent/child averaging with spacing)
//! and y (layer stacking).

pub struct Item {
    pub depth: usize,
    pub w: f32,
    pub h: f32,
}

/// Gap between neighbours inside one layer (the app lays layers out left to right, so this is
/// the vertical gap between cards in a column).
pub const H_GAP: f32 = 40.0;
/// Gap between layers (horizontal in the app: room for arrows and their labels).
pub const V_GAP: f32 = 180.0;

/// `edges` are (from, to) pairs between items; only pairs going exactly one layer
/// down take part in ordering. Returns (center_x, top_y) per item.
pub fn layout(items: &[Item], edges: &[(usize, usize)]) -> Vec<(f32, f32)> {
    let n = items.len();
    if n == 0 {
        return vec![];
    }
    let max_depth = items.iter().map(|i| i.depth).max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_depth + 1];
    for (i, it) in items.iter().enumerate() {
        layers[it.depth].push(i);
    }
    let mut parents: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in edges {
        if items[b].depth == items[a].depth + 1 {
            parents[b].push(a);
            kids[a].push(b);
        }
    }

    // --- ordering inside layers: alternating barycenter sweeps
    let mut pos_in_layer = vec![0f32; n];
    let refresh = |layers: &Vec<Vec<usize>>, pos: &mut Vec<f32>| {
        for l in layers {
            for (k, &i) in l.iter().enumerate() {
                pos[i] = k as f32;
            }
        }
    };
    refresh(&layers, &mut pos_in_layer);
    for sweep in 0..8 {
        let down = sweep % 2 == 0;
        let order: Vec<usize> = if down {
            (1..layers.len()).collect()
        } else {
            (0..layers.len().saturating_sub(1)).rev().collect()
        };
        for d in order {
            let mut keyed: Vec<(f32, usize)> = layers[d]
                .iter()
                .map(|&i| {
                    let nb = if down { &parents[i] } else { &kids[i] };
                    let key = if nb.is_empty() {
                        pos_in_layer[i]
                    } else {
                        nb.iter().map(|&p| pos_in_layer[p]).sum::<f32>() / nb.len() as f32
                    };
                    (key, i)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.cmp(&b.1)));
            layers[d] = keyed.into_iter().map(|(_, i)| i).collect();
            refresh(&layers, &mut pos_in_layer);
        }
    }

    // --- x coordinates
    let mut x = vec![0f32; n];
    for l in &layers {
        let total: f32 = l.iter().map(|&i| items[i].w).sum::<f32>() + H_GAP * (l.len() as f32 - 1.0);
        let mut cur = -total / 2.0;
        for &i in l {
            x[i] = cur + items[i].w / 2.0;
            cur += items[i].w + H_GAP;
        }
    }
    let resolve = |l: &Vec<usize>, want: &Vec<f32>, x: &mut Vec<f32>| {
        let m = l.len();
        if m == 0 {
            return;
        }
        let mut fwd = vec![0f32; m];
        let mut bwd = vec![0f32; m];
        for k in 0..m {
            let i = l[k];
            fwd[k] = want[i];
            if k > 0 {
                let j = l[k - 1];
                fwd[k] = fwd[k].max(fwd[k - 1] + (items[j].w + items[i].w) / 2.0 + H_GAP);
            }
        }
        for k in (0..m).rev() {
            let i = l[k];
            bwd[k] = want[i];
            if k + 1 < m {
                let j = l[k + 1];
                bwd[k] = bwd[k].min(bwd[k + 1] - (items[j].w + items[i].w) / 2.0 - H_GAP);
            }
        }
        for k in 0..m {
            x[l[k]] = (fwd[k] + bwd[k]) / 2.0;
        }
    };
    for round in 0..10 {
        let down = round % 2 == 0;
        let order: Vec<usize> = if down {
            (1..layers.len()).collect()
        } else {
            (0..layers.len().saturating_sub(1)).rev().collect()
        };
        for d in order {
            let want: Vec<f32> = (0..n)
                .map(|i| {
                    if items[i].depth != d {
                        return x[i];
                    }
                    let nb = if down { &parents[i] } else { &kids[i] };
                    if nb.is_empty() {
                        x[i]
                    } else {
                        nb.iter().map(|&p| x[p]).sum::<f32>() / nb.len() as f32
                    }
                })
                .collect();
            resolve(&layers[d].clone(), &want, &mut x);
        }
    }
    // centre the whole drawing on x = 0
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for i in 0..n {
        lo = lo.min(x[i] - items[i].w / 2.0);
        hi = hi.max(x[i] + items[i].w / 2.0);
    }
    let shift = (lo + hi) / 2.0;

    // --- y coordinates
    let mut y_of_layer = vec![0f32; layers.len()];
    let mut y = 0.0;
    for (d, l) in layers.iter().enumerate() {
        y_of_layer[d] = y;
        let h = l.iter().map(|&i| items[i].h).fold(0.0, f32::max);
        y += h + V_GAP;
    }
    (0..n)
        .map(|i| (x[i] - shift, y_of_layer[items[i].depth]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_overlap_in_layer() {
        let items: Vec<Item> = (0..5)
            .map(|i| Item { depth: if i == 0 { 0 } else { 1 }, w: 280.0, h: 100.0 })
            .collect();
        let e: Vec<(usize, usize)> = (1..5).map(|i| (0, i)).collect();
        let p = layout(&items, &e);
        let mut xs: Vec<f32> = (1..5).map(|i| p[i].0).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for w in xs.windows(2) {
            assert!(w[1] - w[0] >= 280.0 + H_GAP - 0.1);
        }
        assert!(p[1].1 > p[0].1);
    }
}
