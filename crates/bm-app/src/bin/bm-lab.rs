//! `bm-lab`: walk-forward strategy research over the backtest catalog. See `docs/STRATEGY-LAB.md`.
//! Usage: `bm-lab --universe <index|tech|highrisk|biotech|highvol|assets|all> [--out docs/lab]`.

fn main() {
    std::process::exit(bm_lab::cli::main(std::env::args().skip(1).collect()));
}
