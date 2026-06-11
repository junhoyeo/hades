//! Smoke-scan: run the implemented P-codes against real universe data.
//!
//! Usage: cargo run -p krx-signals --example scan -- 20260511 [data_dir]

use krx_signals::{breadth, ma_state, new_entrants, relative_strength, P1Config, P9Config};
use krx_view::{MarketView, ParquetMarketView};

fn main() {
    let mut args = std::env::args().skip(1);
    let as_of: i32 = args.next().expect("usage: scan <YYYYMMDD> [data_dir]").parse().unwrap();
    let data_dir = args.next().unwrap_or_else(|| {
        format!("{}/hades/data", std::env::var("HOME").unwrap())
    });
    let view = ParquetMarketView::open(&data_dir, as_of).expect("open view");
    let today = *view.trading_days(1).first().expect("has data");
    println!("as_of {} (last trading day {})", as_of, today);

    let b = breadth(&view, &P9Config::default());
    println!(
        "\nP9 breadth (mcap>=5000억 & +15%): count={} 합산={:.1}조",
        b.count,
        b.combined_market_cap as f64 / 1e12
    );
    let snap = view.snapshot(today).unwrap();
    for s in b.symbols.iter().take(12) {
        let r = &snap[s];
        println!("  {} {} {:+.1}% mcap {:.1}조", s, r.name, r.change_ratio, r.market_cap as f64 / 1e12);
    }

    for market in [None, Some("KOSDAQ".to_string())] {
        let cfg = P1Config { top_n: 5, window: 20, market: market.clone() };
        let hits = new_entrants(&view, &cfg);
        println!(
            "\nP1 new entrants (top-5 turnover, {}):",
            market.as_deref().unwrap_or("combined")
        );
        for h in &hits {
            let r = &snap[&h.symbol];
            println!(
                "  #{} {} {} amount {:.2}조 {:+.1}%",
                h.rank, h.symbol, r.name, h.amount as f64 / 1e12, r.change_ratio
            );
        }
        if hits.is_empty() {
            println!("  (none)");
        }
    }

    println!("\nP3/P5 spot checks:");
    for sym in ["005930", "000660", "036930", "277810"] {
        let st = ma_state(&view, sym);
        let rs = relative_strength(&view, sym, 20);
        match (st, snap.get(sym)) {
            (Some(st), Some(r)) => println!(
                "  {} {}: close {} sma10 {:.0} broke10={} aligned={} RS20={:+.1}%",
                sym, r.name, st.close,
                st.sma10.unwrap_or(f64::NAN),
                st.broke10, st.aligned,
                rs.map(|x| x * 100.0).unwrap_or(f64::NAN)
            ),
            _ => println!("  {} not trading on {}", sym, today),
        }
    }
}
