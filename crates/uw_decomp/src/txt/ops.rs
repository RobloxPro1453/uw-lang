//! The kit's statement-block shape (`process_operations.py` `save_statement_block`):
//! a count, then that many statements of `code argc operand*`.

use super::TxtMod;
use super::decode::decode_operand;
use crate::RawOp;

/// Reads one count-prefixed statement block from the front of `toks`, advancing `pos`
/// past it. Operands are decoded through `m`.
pub fn read_block(toks: &[i64], pos: &mut usize, m: &TxtMod) -> Result<Vec<RawOp>, String> {
    let count = *toks
        .get(*pos)
        .ok_or("unexpected end of operation block (count)")?;
    *pos += 1;
    if count < 0 {
        return Err(format!("negative operation count {count}"));
    }
    // Cap the pre-allocation at the tokens actually present: a corrupt huge count must be a
    // clean end-of-block error below, not a capacity-overflow panic.
    let mut ops = Vec::with_capacity((count as usize).min(toks.len()));
    for _ in 0..count {
        let code = *toks
            .get(*pos)
            .ok_or("unexpected end of operation block (code)")?;
        *pos += 1;
        let argc = *toks
            .get(*pos)
            .ok_or("unexpected end of operation block (argc)")?;
        *pos += 1;
        if argc < 0 {
            return Err(format!("negative argument count {argc}"));
        }
        let mut args = Vec::with_capacity((argc as usize).min(toks.len()));
        for _ in 0..argc {
            let v = *toks
                .get(*pos)
                .ok_or("unexpected end of operation block (operand)")?;
            *pos += 1;
            args.push(decode_operand(v, m));
        }
        ops.push(RawOp {
            code: code as u64,
            args,
        });
    }
    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::read_block;
    use crate::txt::TxtMod;
    use crate::{RawArg, RawOp};

    fn tagged(tag: i64, index: i64) -> i64 {
        (tag << 56) | index
    }

    fn fixture() -> TxtMod {
        let mut m = TxtMod::default();
        m.variables = vec!["g_player_luck".to_owned()];
        m.set_ids("troops", vec!["trp_player".to_owned()]);
        m
    }

    #[test]
    fn reads_count_prefixed_block_and_advances_pos() {
        // count=2: `2133 2 $g_player_luck 200`, then bare `3 0`.
        let toks = vec![2, 2133, 2, tagged(2, 0), 200, 3, 0, 999];
        let mut pos = 0;
        let ops = read_block(&toks, &mut pos, &fixture()).expect("valid block");
        assert_eq!(
            ops,
            vec![
                RawOp {
                    code: 2133,
                    args: vec![RawArg::Str("$g_player_luck".into()), RawArg::Int(200)]
                },
                RawOp {
                    code: 3,
                    args: vec![]
                },
            ]
        );
        // The trailing 999 is not part of this block.
        assert_eq!(pos, 7);
    }

    #[test]
    fn zero_count_and_zero_arg_statement() {
        let m = fixture();
        let mut pos = 0;
        assert_eq!(read_block(&[0], &mut pos, &m), Ok(vec![]));
        assert_eq!(pos, 1);

        let mut pos = 0;
        let ops = read_block(&[1, 4, 0], &mut pos, &m).expect("zero-arg statement");
        assert_eq!(
            ops,
            vec![RawOp {
                code: 4,
                args: vec![]
            }]
        );
        assert_eq!(pos, 3);
    }

    #[test]
    fn plain_and_negative_operands_stay_ints_through_block() {
        let toks = vec![1, 2133, 3, -1, 0, tagged(5, 0)];
        let mut pos = 0;
        let ops = read_block(&toks, &mut pos, &fixture()).expect("valid block");
        assert_eq!(
            ops[0].args,
            vec![
                RawArg::Int(-1),
                RawArg::Int(0),
                RawArg::Str("trp_player".into())
            ]
        );
    }

    #[test]
    fn truncated_inputs_error_instead_of_panicking() {
        let m = fixture();
        // Missing count.
        assert!(read_block(&[], &mut 0, &m).is_err());
        // Count promised a statement, code missing.
        assert!(read_block(&[1], &mut 0, &m).is_err());
        // Code present, argc missing.
        assert!(read_block(&[1, 2133], &mut 0, &m).is_err());
        // argc promised two operands, only one present.
        let err = read_block(&[1, 2133, 2, 200], &mut 0, &m).expect_err("truncated operand");
        assert!(
            err.contains("operand"),
            "error names the missing operand: {err}"
        );
        // Absurd count with a short slice: must error, not capacity-overflow.
        assert!(read_block(&[i64::MAX], &mut 0, &m).is_err());
        // Absurd argc likewise.
        assert!(read_block(&[1, 2133, i64::MAX], &mut 0, &m).is_err());
    }

    #[test]
    fn negative_counts_error() {
        let m = fixture();
        assert!(read_block(&[-1], &mut 0, &m).is_err());
        assert!(read_block(&[1, 2133, -1], &mut 0, &m).is_err());
    }
}
