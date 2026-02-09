use krx_backtest_core::indicators::{
    StochasticConfig, atr, bollinger_bands, ema, macd, rsi, sma, stochastic,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_rsi_bounds_and_warmup() {
    let prices: Vec<f64> = (0..64)
        .map(|i| 100.0 + (i as f64 * 0.3).sin() * 5.0)
        .collect();
    let period = 14;
    let values = rsi(&prices, period);

    assert_eq!(values.len(), prices.len());
    for value in values.iter().take(period) {
        assert!(value.is_nan());
    }
    for value in values.iter().skip(period) {
        assert!(!value.is_nan());
        assert!(*value >= 0.0 && *value <= 100.0);
    }
}

#[test]
fn test_sma_stays_within_window_range() {
    let prices = vec![100.0, 103.0, 101.0, 99.0, 105.0, 102.0, 104.0];
    let period = 3;
    let values = sma(&prices, period);

    for i in (period - 1)..prices.len() {
        let start = i + 1 - period;
        let window = &prices[start..=i];
        let min = window.iter().copied().fold(f64::INFINITY, f64::min);
        let max = window.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(values[i] >= min && values[i] <= max);
    }
}

#[test]
fn test_ema_seed_matches_sma() {
    let prices = vec![10.0, 11.0, 12.0, 11.0, 13.0];
    let period = 3;
    let ema_values = ema(&prices, period);
    let expected_seed = (10.0 + 11.0 + 12.0) / 3.0;
    assert!(approx_eq(ema_values[period - 1], expected_seed, 1e-10));
}

#[test]
fn test_macd_histogram_identity() {
    let prices: Vec<f64> = (0..120)
        .map(|i| 100.0 + (i as f64 * 0.1).sin() * 10.0 + i as f64 * 0.05)
        .collect();
    let result = macd(&prices, 12, 26, 9);

    for i in 0..prices.len() {
        if !result.macd_line[i].is_nan() && !result.signal_line[i].is_nan() {
            assert!(approx_eq(
                result.histogram[i],
                result.macd_line[i] - result.signal_line[i],
                1e-10,
            ));
        }
    }
}

#[test]
fn test_bollinger_band_ordering() {
    let prices: Vec<f64> = (0..40)
        .map(|i| 100.0 + (i as f64 * 0.2).cos() * 8.0)
        .collect();
    let bb = bollinger_bands(&prices, 20, 2.0);

    assert_eq!(bb.upper.len(), prices.len() - 20 + 1);
    for i in 0..bb.middle.len() {
        assert!(bb.upper[i] >= bb.middle[i]);
        assert!(bb.middle[i] >= bb.lower[i]);
    }
}

#[test]
fn test_atr_warmup_and_non_negative() {
    let high = vec![
        105.0, 107.0, 106.0, 108.0, 110.0, 109.0, 111.0, 113.0, 112.0, 114.0,
    ];
    let low = vec![
        99.0, 101.0, 100.0, 102.0, 104.0, 103.0, 105.0, 107.0, 106.0, 108.0,
    ];
    let close = vec![
        102.0, 105.0, 103.0, 106.0, 108.0, 107.0, 109.0, 111.0, 110.0, 112.0,
    ];
    let period = 5;
    let values = atr(&high, &low, &close, period);

    assert_eq!(values.len(), high.len() - 1);
    for value in values.iter().take(period - 1) {
        assert!(value.is_nan());
    }
    for value in values.iter().skip(period - 1) {
        assert!(!value.is_nan());
        assert!(*value >= 0.0);
    }
}

#[test]
fn test_stochastic_bounds() {
    let high: Vec<f64> = (0..40).map(|i| 110.0 + i as f64 * 0.4).collect();
    let low: Vec<f64> = (0..40).map(|i| 100.0 + i as f64 * 0.4).collect();
    let close: Vec<f64> = (0..40).map(|i| 105.0 + i as f64 * 0.4).collect();
    let values = stochastic(&high, &low, &close, &StochasticConfig::default());

    for value in values.k_line.iter().filter(|v| !v.is_nan()) {
        assert!(*value >= 0.0 && *value <= 100.0);
    }
    for value in values.d_line.iter().filter(|v| !v.is_nan()) {
        assert!(*value >= 0.0 && *value <= 100.0);
    }
}
