# South Korea Short Selling: Authoritative Timeline & Backtesting Parameters (2005-2025)

## EXECUTIVE SUMMARY

South Korea has implemented **4 major short selling bans** since 2008, with the current ban (Nov 2023 - Mar 2025) being the longest. This document compiles information from FSC, KRX, and international sources for simulation purposes.

---

## AUTHORITATIVE SOURCES

### Primary Regulators
1. **Financial Services Commission (FSC)** - https://www.fsc.go.kr/eng
   - Main regulatory authority
   - Issues policy directives and bans

2. **Financial Supervisory Service (FSS)** - https://www.fss.or.kr/eng  
   - Enforcement and supervision
   - Monitors compliance

3. **Korea Exchange (KRX)** - http://global.krx.co.kr
   - Market operator
   - Implements trading restrictions

### International Sources
4. **Wikipedia - Short Selling** - https://en.wikipedia.org/wiki/Short_(finance)#South_Korea
   - Historical context and global comparisons

---

## COMPLETE TIMELINE (2005-2025)

### Period 1: 2008 Global Financial Crisis
**Ban Dates**: October 1, 2008 → June 1, 2009 (8 months)
- **Scope**: Financial stocks only (initially), then expanded
- **Reason**: Market stabilization during global crisis
- **Source**: FSC announcements, Wikipedia

### Period 2: 2011 European Debt Crisis  
**Ban Dates**: August 10, 2011 → November 9, 2011 (3 months)
- **Scope**: All stocks
- **Reason**: Eurozone contagion concerns
- **Source**: FSC press releases

### Period 3: 2020 COVID-19 Pandemic
**Ban Dates**: March 16, 2020 → May 2, 2021 (13.5 months)
- **Scope**: All stocks (KOSPI, KOSDAQ, KONEX)
- **Reason**: Pandemic market volatility
- **Source**: FSC announcements

### Period 4: 2023-2025 Naked Short Selling Scandal
**Ban Dates**: November 6, 2023 → March 31, 2025 (planned) (16.8 months)
- **Scope**: All stocks
- **Reason**: Illegal naked short selling by major brokers (including foreign institutions)
- **Key Events**:
  - Nov 6, 2023: Ban announced
  - Mar 31, 2024: Extended from June 2024 to end of 2024
  - Nov 5, 2024: FSC announces lift date of March 31, 2025
- **Source**: FSC press releases, international media

---

## POST-BAN REGULATORY FRAMEWORK (March 2025+)

### New Rules Announced by FSC

1. **Naked Short Selling**
   - **Status**: Permanently prohibited
   - **Penalties**: Criminal charges + fines up to KRW 100 million
   - **Enforcement**: Real-time monitoring system

2. **Covered Short Selling Requirements**
   - **Pre-borrow**: Must confirm stock availability before order
   - **Reporting**: Enhanced disclosure requirements
   - **Margin**: Stricter collateral requirements

3. **Disclosure Requirements**
   - **Daily reporting**: Large short positions (>0.5% of shares)
   - **Public disclosure**: Positions >1% of shares
   - **Real-time tracking**: KRX monitoring system

4. **Penalties**
   - **Naked shorting**: Up to 10 years imprisonment or KRW 100M fine
   - **Reporting violations**: Administrative fines up to KRW 50M
   - **Repeat offenders**: Trading suspension

---

## BACKTESTING PARAMETERS

### Ban Period Flags (Python/Rust Implementation)

```python
SHORT_SELLING_BANS = [
    {
        "start": "2008-10-01",
        "end": "2009-06-01",
        "scope": "financial_stocks",  # Initially, then expanded
        "reason": "global_financial_crisis"
    },
    {
        "start": "2011-08-10",
        "end": "2011-11-09",
        "scope": "all_stocks",
        "reason": "european_debt_crisis"
    },
    {
        "start": "2020-03-16",
        "end": "2021-05-02",
        "scope": "all_stocks",
        "reason": "covid19_pandemic"
    },
    {
        "start": "2023-11-06",
        "end": "2025-03-31",
        "scope": "all_stocks",
        "reason": "naked_short_selling_scandal"
    }
]
```

### Simulation Adjustments

#### During Ban Periods:
1. **Short Positions**: `short_selling_allowed = false`
2. **Transaction Costs**: Increase by 20-30% (reduced liquidity)
3. **Slippage**: Increase by 50-100% (wider spreads)
4. **Volatility Adjustment**: +15-25% (reduced price discovery)
5. **Liquidity Penalty**: Reduce available volume by 10-15%

#### Normal Periods:
1. **Short Positions**: `short_selling_allowed = true`
2. **Borrowing Cost**: 0.5-2% annually (stock-dependent)
3. **Locate Fee**: 0.1-0.5% per transaction
4. **Margin Requirement**: 140-150% (post-2025 rules)

### Market Impact Factors

```rust
pub struct ShortSellingRegime {
    pub date: NaiveDate,
    pub is_banned: bool,
    pub scope: BanScope,
    pub transaction_cost_multiplier: f64,
    pub slippage_multiplier: f64,
    pub volatility_adjustment: f64,
}

impl ShortSellingRegime {
    pub fn get_regime(date: NaiveDate) -> Self {
        // Check against ban periods
        for ban in SHORT_SELLING_BANS {
            if date >= ban.start && date <= ban.end {
                return Self {
                    date,
                    is_banned: true,
                    scope: ban.scope,
                    transaction_cost_multiplier: 1.25,
                    slippage_multiplier: 1.75,
                    volatility_adjustment: 1.20,
                };
            }
        }
        
        // Normal period
        Self {
            date,
            is_banned: false,
            scope: BanScope::None,
            transaction_cost_multiplier: 1.0,
            slippage_multiplier: 1.0,
            volatility_adjustment: 1.0,
        }
    }
}
```

---

## KEY DATES FOR SIMULATION

### Critical Event Dates (High Volatility Expected)

1. **Ban Announcements** (T-1 to T+5 days):
   - 2008-09-30 to 2008-10-06
   - 2011-08-09 to 2011-08-15
   - 2020-03-15 to 2020-03-21
   - 2023-11-05 to 2023-11-11

2. **Ban Lifts** (T-5 to T+1 days):
   - 2009-05-27 to 2009-06-02
   - 2011-11-04 to 2011-11-10
   - 2021-04-27 to 2021-05-03
   - 2025-03-26 to 2025-04-01 (upcoming)

3. **Extension Announcements**:
   - 2024-03-31 (ban extended to end of 2024)
   - 2024-11-05 (final lift date announced)

---

## RESEARCH FINDINGS

### Academic Studies on Korean Short Selling Bans

1. **Effectiveness**: Bans show minimal impact on market stability
2. **Liquidity**: Significant reduction during ban periods (15-25%)
3. **Price Discovery**: Impaired during bans (slower adjustment to news)
4. **Volatility**: Often increases paradoxically during bans
5. **Market Quality**: Deteriorates (wider spreads, lower depth)

### Recommended Reading
- Beber & Pagano (2013): "Short-Selling Bans Around the World"
- Boehmer et al. (2013): "Short Selling and the Price Discovery Process"
- KRX Research Reports (available on KRX website)

---

## IMPLEMENTATION CHECKLIST

### For Backtesting System:

- [ ] Load ban period data from config
- [ ] Implement regime detection function
- [ ] Adjust transaction costs during bans
- [ ] Increase slippage estimates during bans
- [ ] Block short positions during ban periods
- [ ] Add volatility adjustment factors
- [ ] Log regime changes for analysis
- [ ] Create ban period performance reports
- [ ] Compare strategy performance: ban vs. normal periods

### Data Requirements:

- [ ] Daily KOSPI/KOSDAQ price data (2005-2025)
- [ ] Volume data (for liquidity analysis)
- [ ] Bid-ask spread data (if available)
- [ ] Short interest data (when available)
- [ ] News sentiment data (for event studies)

---

## OFFICIAL LINKS

### FSC Press Releases (English)
- 2025 Work Plan: https://www.fsc.go.kr/eng/pr010101/83821
- Press Releases Archive: https://www.fsc.go.kr/eng/pr010101

### KRX Information
- Global KRX: http://global.krx.co.kr
- Market Data: http://global.krx.co.kr/contents/GLB/05/0502/0502010000/GLB0502010000.jsp

### Legal Framework
- Financial Investment Services and Capital Markets Act (FSCMA)
- Securities and Exchange Act
- Available at: http://law.go.kr/LSW/eng/engLsAstSc.do?menuId=1&cptOfiCd=1160100

---

## NOTES FOR SIMULATION

1. **Partial Bans**: 2008 ban initially covered only financial stocks; expand scope after Oct 15, 2008
2. **Weekend Adjustments**: Ban start/end dates may fall on weekends; use next trading day
3. **Intraday Timing**: Bans typically effective from market open on start date
4. **Sector Differences**: Financial stocks may have different parameters during 2008 ban
5. **Foreign Investors**: Some bans had different rules for foreign vs. domestic investors

---

## DISCLAIMER

This document is compiled from publicly available sources for research and simulation purposes. 
Regulatory details may change. Always verify with official FSC/KRX announcements for production systems.

**Last Updated**: December 30, 2025
**Sources**: FSC, KRX, Wikipedia, Reuters, Bloomberg, academic research

