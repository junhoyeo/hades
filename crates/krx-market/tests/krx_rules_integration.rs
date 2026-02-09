//! Integration tests for Korean market rules.
//!
//! Tests the full order validation flow: tick alignment + price limits + fee calculation.
//! This verifies that all components of krx-market work together correctly.

use krx_market::{
    KoreaMarket, KoreanTransactionCostModel, KrxCalendar, LimitError, OrderType, PriceRounding,
    Side, TradingPhase, calculate_daily_limits, get_limit_pct_for_date, get_trading_phase,
    is_order_type_allowed, snap_to_tick, tick_size_krw, validate_tick_aligned,
    validate_within_limits,
};

// =============================================================================
// Full Order Validation Flow Tests
// =============================================================================

/// Test scenario from TASK-118:
/// Validate sell order at 53,500 KRW (prev close 50,000), compute fees
#[test]
fn test_full_order_validation_sell_53500() {
    // Setup: Previous close is 50,000 KRW
    let prev_close: i64 = 50_000;
    let order_price: i64 = 53_500;
    let quantity: i64 = 100;
    let date: i32 = 20250615; // Use 2025 date for current tax rates

    // Step 1: Verify tick alignment
    // At 53,500 KRW, tick size should be 100 (50,000 ~ 100,000 range)
    let tick = tick_size_krw(order_price).expect("tick_size_krw should succeed");
    assert_eq!(tick, 100, "Tick size at 53,500 should be 100");

    // Verify 53,500 is tick-aligned (53,500 % 100 == 0)
    validate_tick_aligned(order_price).expect("53,500 should be tick-aligned");

    // Step 2: Calculate and validate price limits
    let limit_pct = get_limit_pct_for_date(date);
    assert!((limit_pct - 0.30).abs() < 1e-9, "2025 limit should be 30%");

    let limits = calculate_daily_limits(prev_close, limit_pct);
    // Expected: lower = 50,000 * 0.7 = 35,000, upper = 50,000 * 1.3 = 65,000
    // Both should be tick-aligned
    assert_eq!(limits.lower(), 35_000, "Lower limit should be 35,000");
    assert_eq!(limits.upper(), 65_000, "Upper limit should be 65,000");

    // Verify order price is within limits
    validate_within_limits(order_price, &limits).expect("53,500 should be within limits");

    // Step 3: Calculate fees for SELL order
    let cost_model = KoreanTransactionCostModel::default_2025();
    let notional = order_price * quantity; // 53,500 * 100 = 5,350,000 KRW

    let fee = cost_model
        .total_fee_krw(notional, Side::Sell, date, KoreaMarket::Kospi)
        .expect("fee calculation should succeed");

    // Expected breakdown:
    // - Commission: 5,350,000 * 5bps = 5,350,000 * 0.0005 = 2,675 KRW
    // - Tax (KOSPI 2025): 5,350,000 * 0.15% = 5,350,000 * 0.0015 = 8,025 KRW
    // - Total: 2,675 + 8,025 = 10,700 KRW
    let expected_commission = (notional as f64 * 0.0005).round() as i64;
    let expected_tax = (notional as f64 * 0.0015).round() as i64;
    let expected_total = expected_commission + expected_tax;

    assert_eq!(
        fee, expected_total,
        "Total fee should be {}",
        expected_total
    );
    assert_eq!(fee, 10_700, "Total fee should be 10,700 KRW");
}

/// Verify BUY order has no transaction tax (only commission)
#[test]
fn test_full_order_validation_buy_no_tax() {
    let order_price: i64 = 53_500;
    let quantity: i64 = 100;
    let date: i32 = 20250615;
    let notional = order_price * quantity;

    // Validate tick alignment and limits (same as sell)
    validate_tick_aligned(order_price).expect("should be tick-aligned");

    let limits = calculate_daily_limits(50_000, 0.30);
    validate_within_limits(order_price, &limits).expect("should be within limits");

    // BUY order - should have commission only, no tax
    let cost_model = KoreanTransactionCostModel::default_2025();
    let fee = cost_model
        .total_fee_krw(notional, Side::Buy, date, KoreaMarket::Kospi)
        .expect("fee calculation should succeed");

    // Expected: Commission only = 5,350,000 * 0.0005 = 2,675 KRW
    let expected_commission = (notional as f64 * 0.0005).round() as i64;
    assert_eq!(fee, expected_commission, "BUY should only have commission");
    assert_eq!(fee, 2_675, "BUY fee should be 2,675 KRW");
}

/// Test order at exact lower limit price
#[test]
fn test_order_at_lower_limit() {
    let prev_close: i64 = 50_000;
    let limits = calculate_daily_limits(prev_close, 0.30);

    // Order exactly at lower limit (35,000)
    let order_price = limits.lower();
    validate_tick_aligned(order_price).expect("lower limit should be tick-aligned");
    validate_within_limits(order_price, &limits).expect("order at lower limit should be valid");
}

/// Test order at exact upper limit price
#[test]
fn test_order_at_upper_limit() {
    let prev_close: i64 = 50_000;
    let limits = calculate_daily_limits(prev_close, 0.30);

    // Order exactly at upper limit (65,000)
    let order_price = limits.upper();
    validate_tick_aligned(order_price).expect("upper limit should be tick-aligned");
    validate_within_limits(order_price, &limits).expect("order at upper limit should be valid");
}

/// Test order rejection when price exceeds upper limit
#[test]
fn test_order_above_upper_limit_rejected() {
    let prev_close: i64 = 50_000;
    let limits = calculate_daily_limits(prev_close, 0.30);

    // Order above upper limit (66,000 > 65,000)
    let order_price: i64 = 66_000;
    let result = validate_within_limits(order_price, &limits);

    assert!(
        result.is_err(),
        "Order above upper limit should be rejected"
    );
    match result {
        Err(LimitError::AboveUpperLimit { price, upper }) => {
            assert_eq!(price, 66_000);
            assert_eq!(upper, 65_000);
        }
        _ => panic!("Expected AboveUpperLimit error"),
    }
}

/// Test order rejection when price is below lower limit
#[test]
fn test_order_below_lower_limit_rejected() {
    let prev_close: i64 = 50_000;
    let limits = calculate_daily_limits(prev_close, 0.30);

    // Order below lower limit (34,000 < 35,000)
    let order_price: i64 = 34_000;
    let result = validate_within_limits(order_price, &limits);

    assert!(
        result.is_err(),
        "Order below lower limit should be rejected"
    );
    match result {
        Err(LimitError::BelowLowerLimit { price, lower }) => {
            assert_eq!(price, 34_000);
            assert_eq!(lower, 35_000);
        }
        _ => panic!("Expected BelowLowerLimit error"),
    }
}

/// Test tick snapping for non-aligned prices
#[test]
fn test_tick_snapping_integration() {
    // Price 53,523 is not tick-aligned (tick=100 at this range)
    let raw_price: i64 = 53_523;

    // Verify it's NOT aligned
    assert!(
        validate_tick_aligned(raw_price).is_err(),
        "53,523 should NOT be tick-aligned"
    );

    // Snap to valid prices
    let snapped_down = snap_to_tick(raw_price, PriceRounding::Down);
    let snapped_up = snap_to_tick(raw_price, PriceRounding::Up);
    let snapped_nearest = snap_to_tick(raw_price, PriceRounding::Nearest);

    assert_eq!(snapped_down, 53_500, "Snapped down should be 53,500");
    assert_eq!(snapped_up, 53_600, "Snapped up should be 53,600");
    assert_eq!(snapped_nearest, 53_500, "Snapped nearest should be 53,500");

    // Verify snapped prices are valid
    validate_tick_aligned(snapped_down).expect("snapped_down should be aligned");
    validate_tick_aligned(snapped_up).expect("snapped_up should be aligned");
    validate_tick_aligned(snapped_nearest).expect("snapped_nearest should be aligned");
}

// =============================================================================
// Cross-Tier Price Limit Tests
// =============================================================================

/// Test price limits that cross tick tiers
/// Reference 50,000 (tick=100) with ±30%:
/// - Lower: 35,000 (tick=50)
/// - Upper: 65,000 (tick=100)
#[test]
fn test_cross_tier_limits() {
    let prev_close: i64 = 50_000;
    let limits = calculate_daily_limits(prev_close, 0.30);

    // Lower limit is in 10,000-50,000 range (tick=50)
    let lower_tick = tick_size_krw(limits.lower()).unwrap();
    assert_eq!(lower_tick, 50, "Lower limit tick should be 50");
    validate_tick_aligned(limits.lower()).expect("lower limit should be tick-aligned");

    // Upper limit is in 50,000-100,000 range (tick=100)
    let upper_tick = tick_size_krw(limits.upper()).unwrap();
    assert_eq!(upper_tick, 100, "Upper limit tick should be 100");
    validate_tick_aligned(limits.upper()).expect("upper limit should be tick-aligned");
}

// =============================================================================
// Trading Calendar Integration Tests
// =============================================================================

/// Test trading day detection with 2025 calendar
#[test]
fn test_trading_calendar_integration() {
    let calendar = KrxCalendar::load_2025();

    // New Year 2025 - holiday
    assert!(
        !calendar.is_trading_day(20250101),
        "Jan 1 should be holiday"
    );

    // Lunar New Year 2025 - holiday
    assert!(
        !calendar.is_trading_day(20250129),
        "Jan 29 (설날) should be holiday"
    );

    // Chuseok 2025 - holiday
    assert!(
        !calendar.is_trading_day(20251006),
        "Oct 6 (추석) should be holiday"
    );

    // Regular trading day
    assert!(
        calendar.is_trading_day(20250102),
        "Jan 2 (Thu) should be trading day"
    );

    // Weekend
    assert!(
        !calendar.is_trading_day(20250104),
        "Jan 4 (Sat) should NOT be trading day"
    );
}

/// Test T+2 settlement calculation
#[test]
fn test_settlement_date_calculation() {
    let calendar = KrxCalendar::load_2025();

    // Trade on Thursday Jan 2 -> Settle on Monday Jan 6 (skipping weekend)
    let trade_date = 20250102;
    let settlement_date = calendar.add_business_days(trade_date, 2);
    assert_eq!(
        settlement_date, 20250106,
        "T+2 from Thu Jan 2 should be Mon Jan 6"
    );

    // Trade on Friday Jan 3 -> Settle on Tuesday Jan 7
    let trade_date = 20250103;
    let settlement_date = calendar.add_business_days(trade_date, 2);
    assert_eq!(
        settlement_date, 20250107,
        "T+2 from Fri Jan 3 should be Tue Jan 7"
    );
}

// =============================================================================
// Trading Phase Integration Tests
// =============================================================================

/// Test trading phase detection
#[test]
fn test_trading_phase_detection() {
    // 09:00 (540 minutes) - Continuous trading
    assert_eq!(
        get_trading_phase(540),
        Some(TradingPhase::Continuous),
        "09:00 should be Continuous"
    );

    // 15:20 (920 minutes) - Closing auction
    assert_eq!(
        get_trading_phase(920),
        Some(TradingPhase::ClosingAuction),
        "15:20 should be ClosingAuction"
    );

    // 08:45 (525 minutes) - Opening auction
    assert_eq!(
        get_trading_phase(525),
        Some(TradingPhase::OpeningAuction),
        "08:45 should be OpeningAuction"
    );

    // 15:35 (935 minutes) - Gap between sessions
    assert_eq!(get_trading_phase(935), None, "15:35 should be None (gap)");
}

/// Test order type compatibility per phase
#[test]
fn test_order_type_phase_compatibility() {
    // Limit orders allowed in all phases
    assert!(is_order_type_allowed(
        OrderType::Limit,
        TradingPhase::Continuous
    ));
    assert!(is_order_type_allowed(
        OrderType::Limit,
        TradingPhase::OpeningAuction
    ));
    assert!(is_order_type_allowed(
        OrderType::Limit,
        TradingPhase::ClosingAuction
    ));

    // Market orders only in Continuous phase
    assert!(is_order_type_allowed(
        OrderType::Market,
        TradingPhase::Continuous
    ));
    assert!(!is_order_type_allowed(
        OrderType::Market,
        TradingPhase::OpeningAuction
    ));
    assert!(!is_order_type_allowed(
        OrderType::Market,
        TradingPhase::ClosingAuction
    ));

    // MarketOnOpen only in OpeningAuction
    assert!(is_order_type_allowed(
        OrderType::MarketOnOpen,
        TradingPhase::OpeningAuction
    ));
    assert!(!is_order_type_allowed(
        OrderType::MarketOnOpen,
        TradingPhase::Continuous
    ));

    // MarketOnClose only in ClosingAuction
    assert!(is_order_type_allowed(
        OrderType::MarketOnClose,
        TradingPhase::ClosingAuction
    ));
    assert!(!is_order_type_allowed(
        OrderType::MarketOnClose,
        TradingPhase::Continuous
    ));
}

// =============================================================================
// Fee Calculation for Different Markets
// =============================================================================

/// Compare KOSPI vs KOSDAQ fee calculation for 2025
#[test]
fn test_kospi_vs_kosdaq_fees_2025() {
    let cost_model = KoreanTransactionCostModel::default_2025();
    let notional: i64 = 10_000_000; // 10M KRW
    let date: i32 = 20250615;

    // KOSPI sell fee
    let kospi_fee = cost_model
        .total_fee_krw(notional, Side::Sell, date, KoreaMarket::Kospi)
        .unwrap();

    // KOSDAQ sell fee
    let kosdaq_fee = cost_model
        .total_fee_krw(notional, Side::Sell, date, KoreaMarket::Kosdaq)
        .unwrap();

    // Both should be the same in 2025 (0.15% total tax rate)
    // Commission: 10M * 0.0005 = 5,000
    // Tax: 10M * 0.0015 = 15,000
    // Total: 20,000
    assert_eq!(kospi_fee, 20_000, "KOSPI fee should be 20,000");
    assert_eq!(kosdaq_fee, 20_000, "KOSDAQ fee should be 20,000");

    // But the composition differs:
    // KOSPI 2025: STT=0%, Rural=0.15%
    // KOSDAQ 2025: STT=0.15%, Rural=0%
    let kospi_rates = cost_model
        .get_tax_rates_for_date(date, KoreaMarket::Kospi)
        .unwrap();
    let kosdaq_rates = cost_model
        .get_tax_rates_for_date(date, KoreaMarket::Kosdaq)
        .unwrap();

    assert!(
        (kospi_rates.stt_rate - 0.0).abs() < 1e-9,
        "KOSPI STT=0 in 2025"
    );
    assert!(
        (kospi_rates.rural_tax_rate - 0.0015).abs() < 1e-9,
        "KOSPI rural=0.15% in 2025"
    );
    assert!(
        (kosdaq_rates.stt_rate - 0.0015).abs() < 1e-9,
        "KOSDAQ STT=0.15% in 2025"
    );
    assert!(
        (kosdaq_rates.rural_tax_rate - 0.0).abs() < 1e-9,
        "KOSDAQ rural=0 in 2025"
    );
}

/// Test historical fee rates (pre-2023)
#[test]
fn test_historical_fee_rates() {
    let cost_model = KoreanTransactionCostModel::default_2025();
    let notional: i64 = 10_000_000;
    let date: i32 = 20220615; // Pre-2023

    // KOSPI pre-2023: STT=0.10%, Rural=0.15%, Total=0.25%
    let kospi_fee = cost_model
        .total_fee_krw(notional, Side::Sell, date, KoreaMarket::Kospi)
        .unwrap();

    // Commission: 10M * 0.0005 = 5,000
    // Tax: 10M * 0.0025 = 25,000
    // Total: 30,000
    assert_eq!(kospi_fee, 30_000, "Pre-2023 KOSPI fee should be 30,000");
}

// =============================================================================
// Complete Order Validation Workflow
// =============================================================================

/// Simulates a complete order validation workflow that would be used
/// in a backtesting engine
#[test]
fn test_complete_order_validation_workflow() {
    let date: i32 = 20250616;
    let market = KoreaMarket::Kospi;
    let calendar = KrxCalendar::load_2025();
    let cost_model = KoreanTransactionCostModel::default_2025();

    // Order details
    let symbol = "005930"; // Samsung
    let prev_close: i64 = 50_000;
    let raw_order_price: i64 = 53_523; // Not tick-aligned
    let quantity: i64 = 100;
    let side = Side::Sell;

    // Step 1: Verify trading day
    assert!(calendar.is_trading_day(date), "Should be a trading day");

    // Step 2: Snap price to valid tick
    let order_price = snap_to_tick(raw_order_price, PriceRounding::Nearest);
    assert_eq!(order_price, 53_500);

    // Step 3: Validate tick alignment
    validate_tick_aligned(order_price).expect("Price should be tick-aligned after snapping");

    // Step 4: Calculate and validate price limits
    let limit_pct = get_limit_pct_for_date(date);
    let limits = calculate_daily_limits(prev_close, limit_pct);
    validate_within_limits(order_price, &limits).expect("Price should be within daily limits");

    // Step 5: Calculate execution cost
    let notional = order_price * quantity;
    let fee = cost_model
        .total_fee_krw(notional, side, date, market)
        .expect("Fee calculation should succeed");

    // Step 6: Calculate net proceeds
    let gross_proceeds = notional;
    let net_proceeds = gross_proceeds - fee;

    // Verify final results
    assert_eq!(order_price, 53_500);
    assert_eq!(notional, 5_350_000);
    assert_eq!(fee, 10_700); // Commission (2,675) + Tax (8,025)
    assert_eq!(net_proceeds, 5_339_300);

    // Log the complete workflow result (for documentation)
    let _ = symbol; // Used for context
    println!(
        "Order validation complete: {} shares at {} KRW = {} KRW notional",
        quantity, order_price, notional
    );
    println!("Fee: {} KRW, Net proceeds: {} KRW", fee, net_proceeds);
}
