# Higher Beta Stock Selection for Sector Rotation

**Created**: 2025-12-30 03:01:00  
**Status**: Research  
**Priority**: Medium

## Problem Statement

The current monthly rotation strategy uses sector leaders:
- 심텍 (222800) - Semiconductor small cap: +73.95%
- SK하이닉스 (000660) - Semiconductor leader: +58.82%
- 에이비엘바이오 (298380) - Biotech: +83.66%
- 에스피지 (058610) - Robotics: +40.93%

Higher-beta stocks in the same sectors might provide even better returns during strong trend months.

## Research: 2등주 (Second-tier Stocks)

### Semiconductor Sector

| Stock | Code | Beta | Notes |
|-------|------|------|-------|
| 삼성전자 | 005930 | ~1.0 | Too large, lower volatility |
| 리노공업 | 058470 | ~1.3 | Probe card manufacturer |
| 테크윙 | 089030 | ~1.4 | Test handler equipment |
| 주성엔지니어링 | 036930 | ~1.5 | CVD equipment |
| 원익IPS | 240810 | ~1.4 | Semiconductor equipment |
| 피에스케이홀딩스 | 031980 | ~1.6 | Cleaning equipment |

**Hypothesis**: Instead of SK Hynix (memory), try equipment makers which have higher beta to the semiconductor cycle.

### Biotech Sector

| Stock | Code | Beta | Notes |
|-------|------|------|-------|
| 셀트리온 | 068270 | ~1.2 | Large cap biosimilar |
| 삼성바이오 | 207940 | ~0.9 | Contract manufacturing |
| 유한양행 | 000100 | ~0.8 | Pharma, lower beta |
| 셀트리온헬스케어 | 091990 | ~1.3 | Celtrion distribution |
| 알테오젠 | 196170 | ~1.8 | High-risk biotech |
| 레고켐바이오 | 141080 | ~1.5 | ADC platform |

**Hypothesis**: 에이비엘바이오 was already high-beta. Could try 알테오젠 for even higher returns (but higher risk).

### Robotics Sector

| Stock | Code | Beta | Notes |
|-------|------|------|-------|
| 레인보우로보틱스 | 277810 | ~1.8 | Humanoid robots |
| 두산로보틱스 | 454910 | ~1.5 | Cobot manufacturer |
| 로보스타 | 090360 | ~1.4 | Industrial robots |
| 유진로봇 | 056080 | ~1.6 | Service robots |

**Hypothesis**: 에스피지 (motors) is not pure robotics. Try 레인보우로보틱스 for pure robotics exposure.

## Proposed Experiment

### Experiment 1: Higher-Beta Rotation

Replace each stock with higher-beta alternative:

| Month | Original | Beta | Alternative | Beta |
|-------|----------|------|-------------|------|
| Sep | 심텍 (222800) | ~1.3 | 테크윙 (089030) | ~1.4 |
| Oct | SK하이닉스 (000660) | ~1.1 | 리노공업 (058470) | ~1.3 |
| Nov | 에이비엘바이오 (298380) | ~1.5 | 알테오젠 (196170) | ~1.8 |
| Dec | 에스피지 (058610) | ~1.2 | 레인보우로보틱스 (277810) | ~1.8 |

### Experiment 2: Same Sector, Different Names

Run backtest on alternative stocks in same sector:
- September: 리노공업, 테크윙, 주성엔지니어링 (pick best)
- October: Same alternatives or original
- November: 셀트리온헬스케어, 알테오젠
- December: 레인보우로보틱스, 두산로보틱스

## Implementation

```rust
// Alternative rotation periods for higher-beta test
fn get_high_beta_rotation_periods() -> Vec<RotationPeriod> {
    vec![
        RotationPeriod {
            symbol: "089030".to_string(),  // 테크윙
            name: "테크윙".to_string(),
            start_date: 20250901,
            end_date: 20250930,
        },
        RotationPeriod {
            symbol: "058470".to_string(),  // 리노공업
            name: "리노공업".to_string(),
            start_date: 20251001,
            end_date: 20251031,
        },
        RotationPeriod {
            symbol: "196170".to_string(),  // 알테오젠
            name: "알테오젠".to_string(),
            start_date: 20251101,
            end_date: 20251130,
        },
        RotationPeriod {
            symbol: "277810".to_string(),  // 레인보우로보틱스
            name: "레인보우로보틱스".to_string(),
            start_date: 20251201,
            end_date: 20251229,
        },
    ]
}
```

## Data Requirements

Need to download OHLCV data for:
- [ ] 089030 (테크윙)
- [ ] 058470 (리노공업)
- [ ] 036930 (주성엔지니어링)
- [ ] 240810 (원익IPS)
- [ ] 031980 (피에스케이홀딩스)
- [ ] 196170 (알테오젠)
- [ ] 141080 (레고켐바이오)
- [ ] 277810 (레인보우로보틱스)
- [ ] 454910 (두산로보틱스)

Use: `python scripts/sync_krx_data.py --symbols 089030,058470,036930,...`

## Risk Considerations

1. **Higher beta = higher drawdowns**
   - Need to add max drawdown tracking
   - Consider stop losses for higher-beta strategy

2. **Liquidity concerns**
   - Smaller stocks may have wider spreads
   - Slippage model needs adjustment

3. **Earnings/event risk**
   - Smaller stocks more volatile around earnings
   - Check event calendar before entry

## Success Metrics

- Compare total return vs baseline (+615%)
- Calculate Sharpe ratio for risk-adjusted comparison
- Track max drawdown for each strategy
- Count days of significant drawdown (> 10%)

## Next Steps

1. Download required stock data
2. Run baseline comparison
3. Calculate rolling beta for each stock
4. Implement beta-weighted position sizing
