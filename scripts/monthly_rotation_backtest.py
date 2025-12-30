#!/usr/bin/env python3
"""
Monthly Rotation Backtest Strategy

Simulates a monthly rotation strategy with the following portfolio:
- September: 심텍 (222800) - Semiconductor Components
- October: SK하이닉스 (000660) - Semiconductor Leader
- November: 에이비엘바이오 (298380) - Biotech
- December: 에스피지 (058610) - Robotics

Usage:
    python monthly_rotation_backtest.py [--strategy STRATEGY]

Strategies:
    - original: Buy first day open, sell last day close
    - rsi40: Wait for RSI<40, hold to end
    - optimal: Best discovered strategy (RSI<40 + Hold)
"""

import argparse
import pandas as pd
import numpy as np
from pathlib import Path

# Configuration
DATA_DIR = Path(__file__).parent.parent / "data" / "ohlcv"
INITIAL_CAPITAL = 100_000_000  # 1억 KRW
COMMISSION_PCT = 0.0005  # 0.05%
TAX_PCT = 0.0015  # 0.15% (sell only, 2025 rates)

# Monthly rotation schedule
ROTATION = [
    ("222800", "심텍", 20250901, 20250930),
    ("000660", "SK하이닉스", 20251001, 20251031),
    ("298380", "에이비엘바이오", 20251101, 20251130),
    ("058610", "에스피지", 20251201, 20251229),
]


def load_stock_data(code: str) -> pd.DataFrame:
    """Load OHLCV data for a stock."""
    filepath = DATA_DIR / f"{code}.parquet"
    if not filepath.exists():
        raise FileNotFoundError(f"Data file not found: {filepath}")

    df = pd.read_parquet(filepath)
    df["date"] = df["date"].astype(int)
    return df


def calculate_indicators(df: pd.DataFrame) -> pd.DataFrame:
    """Add technical indicators using Wilder's smoothing for RSI."""
    df = df.copy()

    # RSI 14 with Wilder's smoothing (EWM with alpha=1/14)
    delta = df["close"].diff()
    gain = delta.where(delta > 0, 0)
    loss = -delta.where(delta < 0, 0)
    # Wilder's smoothing: EWM with alpha = 1/period
    avg_gain = gain.ewm(alpha=1 / 14, min_periods=14, adjust=False).mean()
    avg_loss = loss.ewm(alpha=1 / 14, min_periods=14, adjust=False).mean()
    rs = avg_gain / avg_loss
    df["rsi"] = 100 - (100 / (1 + rs))

    df["sma5"] = df["close"].rolling(5).mean()
    df["sma10"] = df["close"].rolling(10).mean()

    return df


def strategy_original(df: pd.DataFrame, start_date: int, end_date: int):
    """Original strategy: buy first day open, sell last day close."""
    month_df = df[(df["date"] >= start_date) & (df["date"] <= end_date)]
    if len(month_df) == 0:
        return None, None, 0
    return month_df.iloc[0]["open"], month_df.iloc[-1]["close"], len(month_df)


def strategy_rsi40(df: pd.DataFrame, start_date: int, end_date: int):
    """RSI<40 entry: signal at close, execute NEXT day open (no lookahead bias)."""
    month_df = df[(df["date"] >= start_date) & (df["date"] <= end_date)].reset_index(
        drop=True
    )
    if len(month_df) == 0:
        return None, None, 0

    for i in range(len(month_df) - 1):
        row = month_df.iloc[i]
        if pd.notna(row.get("rsi")) and row["rsi"] < 40:
            next_day_open = month_df.iloc[i + 1]["open"]
            return next_day_open, month_df.iloc[-1]["close"], len(month_df) - i - 1

    return month_df.iloc[0]["open"], month_df.iloc[-1]["close"], len(month_df)


def run_backtest(strategy_name: str = "original"):
    """Run the monthly rotation backtest."""
    # Select strategy
    if strategy_name == "original":
        strategy_func = strategy_original
    elif strategy_name in ["rsi40", "optimal"]:
        strategy_func = strategy_rsi40
    else:
        raise ValueError(f"Unknown strategy: {strategy_name}")

    # Load all stock data
    stocks = {}
    for code, _, _, _ in ROTATION:
        df = load_stock_data(code)
        if strategy_name in ["rsi40", "optimal"]:
            df = calculate_indicators(df)
        stocks[code] = df

    # Run backtest
    cash = INITIAL_CAPITAL
    trades = []

    for code, name, start_date, end_date in ROTATION:
        df = stocks[code]
        entry_price, exit_price, holding_days = strategy_func(df, start_date, end_date)

        if entry_price is None:
            print(f"Warning: No data for {name} ({code})")
            continue

        # Buy: commission on executed notional
        shares = int(cash / (entry_price * (1 + COMMISSION_PCT)))
        buy_amount = shares * entry_price
        buy_commission = buy_amount * COMMISSION_PCT
        remaining = cash - buy_amount - buy_commission

        # Sell: commission + tax on executed notional
        sell_amount = shares * exit_price
        sell_cost = sell_amount * (COMMISSION_PCT + TAX_PCT)
        net_proceeds = sell_amount - sell_cost + remaining

        month_return = (net_proceeds - cash) / cash * 100

        trades.append(
            {
                "code": code,
                "name": name,
                "entry_price": entry_price,
                "exit_price": exit_price,
                "shares": shares,
                "start_capital": cash,
                "end_capital": net_proceeds,
                "return_pct": month_return,
                "holding_days": holding_days,
            }
        )

        cash = net_proceeds

    return cash, trades


def print_results(final_capital: float, trades: list, strategy_name: str):
    """Print backtest results."""
    print("=" * 70)
    print(f"MONTHLY ROTATION BACKTEST RESULTS")
    print(f"Strategy: {strategy_name.upper()}")
    print("=" * 70)
    print(f"Initial Capital: {INITIAL_CAPITAL:>20,.0f} KRW")
    print(f"Final Capital:   {final_capital:>20,.0f} KRW")
    print(
        f"Total Return:    {(final_capital - INITIAL_CAPITAL) / INITIAL_CAPITAL * 100:>19.2f}%"
    )
    print(f"Profit/Loss:     {final_capital - INITIAL_CAPITAL:>20,.0f} KRW")
    print("=" * 70)

    print("\nMonthly Breakdown:")
    print("-" * 70)
    cumulative = 1.0
    for t in trades:
        cumulative *= 1 + t["return_pct"] / 100
        print(f"  {t['name']:12} ({t['code']})")
        print(f"    Entry: {t['entry_price']:>10,.0f}  Exit: {t['exit_price']:>10,.0f}")
        print(
            f"    Return: {t['return_pct']:+6.2f}%  Cumulative: {(cumulative - 1) * 100:+.2f}%"
        )

    print("\n" + "=" * 70)


def main():
    parser = argparse.ArgumentParser(description="Monthly Rotation Backtest")
    parser.add_argument(
        "--strategy",
        type=str,
        default="original",
        choices=["original", "rsi40", "optimal"],
        help="Trading strategy to use",
    )
    args = parser.parse_args()

    final_capital, trades = run_backtest(args.strategy)
    print_results(final_capital, trades, args.strategy)


if __name__ == "__main__":
    main()
