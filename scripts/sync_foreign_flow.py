#!/usr/bin/env python3
"""
Foreign Investor Flow Data Sync Script

Fetches 외국인 순매수 data from KRX via pykrx and saves to parquet files.

Usage:
    python scripts/sync_foreign_flow.py --month 202412
    python scripts/sync_foreign_flow.py --all --years 1
    python scripts/sync_foreign_flow.py --status
"""

import argparse
import os
import sys
import time
from datetime import datetime, timedelta
from pathlib import Path

import pandas as pd
from tqdm import tqdm

try:
    from pykrx import stock
except ImportError:
    print("Error: pykrx not installed. Run: pip install pykrx")
    exit(1)

# Configuration
DATA_DIR = Path(__file__).parent.parent / "data" / "foreign_flow"
RATE_LIMIT_DELAY = 0.5  # seconds between API calls


def get_month_range(year: int, month: int) -> tuple[str, str]:
    """Get start and end date for a month in YYYYMMDD format."""
    start_date = datetime(year, month, 1)
    if month == 12:
        end_date = datetime(year + 1, 1, 1) - timedelta(days=1)
    else:
        end_date = datetime(year, month + 1, 1) - timedelta(days=1)
    return start_date.strftime("%Y%m%d"), end_date.strftime("%Y%m%d")


def fetch_foreign_flow_for_month(year: int, month: int) -> pd.DataFrame:
    """Fetch foreign investor net purchases for a month."""
    start_date, end_date = get_month_range(year, month)
    print(f"Fetching foreign flow data: {start_date} ~ {end_date}")

    all_data = []

    # Get trading days in the month
    try:
        trading_days = stock.get_market_ohlcv_by_date(
            start_date, end_date, "005930"
        ).index
        trading_days = [d.strftime("%Y%m%d") for d in trading_days]
    except Exception as e:
        print(f"Error getting trading days: {e}")
        return pd.DataFrame()

    for date in tqdm(trading_days, desc=f"{year}-{month:02d}"):
        try:
            # Fetch foreign investor net purchases for all stocks on this date
            df = stock.get_market_net_purchases_of_equities_by_ticker(
                date, date, market="ALL", investor="외국인"
            )

            if df.empty:
                continue

            # Reset index to get ticker as column
            df = df.reset_index()
            df = df.rename(columns={"티커": "symbol"})

            # Add date column
            df["date"] = int(date)

            # Rename columns to English
            column_mapping = {
                "매도거래량": "sell_volume",
                "매수거래량": "buy_volume",
                "순매수거래량": "net_buy_volume",
                "매도거래대금": "sell_value",
                "매수거래대금": "buy_value",
                "순매수거래대금": "net_buy_value",
            }
            df = df.rename(columns=column_mapping)

            # Select only needed columns
            cols = [
                "symbol",
                "date",
                "net_buy_volume",
                "net_buy_value",
                "buy_volume",
                "sell_volume",
                "buy_value",
                "sell_value",
            ]
            df = df[[c for c in cols if c in df.columns]]

            all_data.append(df)
            time.sleep(RATE_LIMIT_DELAY)

        except Exception as e:
            print(f"Error fetching {date}: {e}")
            continue

    if not all_data:
        return pd.DataFrame()

    return pd.concat(all_data, ignore_index=True)


def save_month_data(df: pd.DataFrame, year: int, month: int) -> Path:
    """Save month data to parquet file."""
    DATA_DIR.mkdir(parents=True, exist_ok=True)

    filename = f"{year}{month:02d}.parquet"
    filepath = DATA_DIR / filename

    df.to_parquet(filepath, index=False)
    print(f"Saved {len(df)} records to {filepath}")

    return filepath


def sync_month(year: int, month: int) -> bool:
    """Sync a single month of foreign flow data."""
    df = fetch_foreign_flow_for_month(year, month)

    if df.empty:
        print(f"No data available for {year}-{month:02d}")
        return False

    save_month_data(df, year, month)
    return True


def sync_all(years: int = 1):
    """Sync all months for the past N years."""
    end_date = datetime.now()
    start_date = end_date - timedelta(days=365 * years)

    current = start_date.replace(day=1)
    months_synced = 0

    while current <= end_date:
        if sync_month(current.year, current.month):
            months_synced += 1

        # Move to next month
        if current.month == 12:
            current = current.replace(year=current.year + 1, month=1)
        else:
            current = current.replace(month=current.month + 1)

    print(f"\nSynced {months_synced} months of foreign flow data")


def show_status():
    """Show status of synced data."""
    if not DATA_DIR.exists():
        print("No foreign flow data directory found")
        return

    files = sorted(DATA_DIR.glob("*.parquet"))

    if not files:
        print("No parquet files found")
        return

    print(f"\nForeign Flow Data Status")
    print("=" * 50)
    print(f"Directory: {DATA_DIR}")
    print(f"Files: {len(files)}")
    print()

    total_records = 0
    for f in files:
        df = pd.read_parquet(f)
        total_records += len(df)
        print(f"  {f.name}: {len(df):,} records")

    print(f"\nTotal records: {total_records:,}")


def main():
    parser = argparse.ArgumentParser(
        description="Sync foreign investor flow data from KRX"
    )
    parser.add_argument(
        "--month", type=str, help="Sync specific month (YYYYMM format, e.g., 202412)"
    )
    parser.add_argument(
        "--all", action="store_true", help="Sync all months for past N years"
    )
    parser.add_argument(
        "--years", type=int, default=1, help="Number of years to sync (default: 1)"
    )
    parser.add_argument(
        "--status", action="store_true", help="Show status of synced data"
    )

    args = parser.parse_args()

    if args.status:
        show_status()
        return

    if args.month:
        year = int(args.month[:4])
        month = int(args.month[4:6])
        sync_month(year, month)
    elif args.all:
        sync_all(args.years)
    else:
        # Default: sync current month
        now = datetime.now()
        sync_month(now.year, now.month)


if __name__ == "__main__":
    main()
