#!/usr/bin/env python3
"""
KRX Market Cap Data Sync Tool

Downloads and maintains historical market capitalization data for Korean stocks.
Used for implementing market_cap_top_n filter without lookahead bias.

Data source: pykrx stock.get_market_cap_by_ticker(date)
Returns: 종가, 시가총액, 거래량, 거래대금, 상장주식수

Usage:
    # Initial download (5 years of data)
    python sync_market_cap.py --init --years 5

    # Incremental sync (fetch only new data)
    python sync_market_cap.py --sync

    # Check sync status
    python sync_market_cap.py --status

Requirements:
    pip install pykrx pandas pyarrow tqdm
"""

import argparse
import json
import time
from datetime import datetime, timedelta
from pathlib import Path
from typing import Dict, List, Optional, Set

import pandas as pd
from tqdm import tqdm

try:
    from pykrx import stock
except ImportError:
    print("Error: pykrx not installed. Run: pip install pykrx")
    exit(1)

DATA_DIR = Path(__file__).parent.parent / "data" / "market_cap"
METADATA_FILE = DATA_DIR / "_sync_metadata.json"
DEFAULT_DELAY = 0.5


def get_latest_trading_date() -> str:
    today = datetime.now()
    target = today - timedelta(days=1) if today.hour < 16 else today
    while target.weekday() >= 5:
        target -= timedelta(days=1)
    return target.strftime("%Y%m%d")


def load_metadata() -> Dict:
    if METADATA_FILE.exists():
        with open(METADATA_FILE, "r") as f:
            return json.load(f)
    return {"last_sync": None, "synced_dates": [], "total_records": 0}


def save_metadata(metadata: Dict):
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    with open(METADATA_FILE, "w") as f:
        json.dump(metadata, f, indent=2, ensure_ascii=False)


def get_trading_days(start_date: str, end_date: str) -> List[str]:
    try:
        # 005930 (Samsung Electronics) is always traded - use it to derive trading days
        df = stock.get_market_ohlcv_by_date(start_date, end_date, "005930")
        if df.empty:
            return []
        return [d.strftime("%Y%m%d") for d in df.index]
    except Exception as e:
        print(f"Error getting trading days: {e}")
        return []


MARKET_CAP_COLUMN_MAP = {
    "티커": "symbol",
    "종가": "close",
    "시가총액": "market_cap",
    "거래량": "volume",
    "거래대금": "trading_value",
    "상장주식수": "shares_outstanding",
}


def download_market_cap_for_date(date: str) -> Optional[pd.DataFrame]:
    try:
        df = stock.get_market_cap_by_ticker(date=date, market="ALL")
        if df.empty:
            return None

        df = df.reset_index()
        df = df.rename(columns=MARKET_CAP_COLUMN_MAP)

        required_cols = ["symbol", "market_cap", "shares_outstanding", "close"]
        for col in required_cols:
            if col not in df.columns:
                print(f"  Warning: Missing column {col} for date {date}")
                return None

        df = df[
            [
                "symbol",
                "market_cap",
                "shares_outstanding",
                "close",
                "volume",
                "trading_value",
            ]
        ]

        for col in [
            "market_cap",
            "shares_outstanding",
            "close",
            "volume",
            "trading_value",
        ]:
            df[col] = df[col].astype("int64")

        return df

    except Exception as e:
        print(f"  Error downloading market cap for {date}: {e}")
        return None


def save_date_parquet(df: pd.DataFrame, date: str):
    filepath = DATA_DIR / f"{date}.parquet"
    df.to_parquet(filepath, index=False, engine="pyarrow")


def load_date_parquet(date: str) -> Optional[pd.DataFrame]:
    filepath = DATA_DIR / f"{date}.parquet"
    if filepath.exists():
        return pd.read_parquet(filepath)
    return None


def initial_download(years: int = 5, delay: float = DEFAULT_DELAY):
    end_date = get_latest_trading_date()
    start_date = (
        datetime.strptime(end_date, "%Y%m%d") - timedelta(days=years * 365)
    ).strftime("%Y%m%d")

    print(f"\n{'=' * 60}")
    print(f"Market Cap Data Initial Download")
    print(f"{'=' * 60}")
    print(f"Period: {start_date} ~ {end_date} ({years} years)")
    print(f"Output: {DATA_DIR}")
    print(f"{'=' * 60}\n")

    DATA_DIR.mkdir(parents=True, exist_ok=True)

    print("Fetching trading days...")
    trading_days = get_trading_days(start_date, end_date)
    print(f"Found {len(trading_days)} trading days")

    if not trading_days:
        print("No trading days found. Exiting.")
        return

    metadata = load_metadata()
    synced_dates_set: Set[str] = set(metadata.get("synced_dates", []))

    success_count = 0
    skip_count = 0
    error_count = 0
    total_records = 0

    for date in tqdm(trading_days, desc="Downloading"):
        if date in synced_dates_set:
            skip_count += 1
            continue

        df = download_market_cap_for_date(date)

        if df is not None and not df.empty:
            save_date_parquet(df, date)
            synced_dates_set.add(date)
            success_count += 1
            total_records += len(df)
        else:
            error_count += 1

        time.sleep(delay)

    metadata["last_sync"] = end_date
    metadata["synced_dates"] = sorted(list(synced_dates_set))
    metadata["total_records"] = total_records
    save_metadata(metadata)

    print(f"\n{'=' * 60}")
    print(f"Download Complete!")
    print(f"{'=' * 60}")
    print(f"New dates downloaded: {success_count}")
    print(f"Skipped (already synced): {skip_count}")
    print(f"Errors: {error_count}")
    print(f"Total records: {total_records:,}")
    print(f"Data saved to: {DATA_DIR}")
    print(f"{'=' * 60}\n")


def incremental_sync(delay: float = DEFAULT_DELAY):
    metadata = load_metadata()
    end_date = get_latest_trading_date()

    if metadata.get("synced_dates"):
        last_synced = max(metadata["synced_dates"])
        start_dt = datetime.strptime(last_synced, "%Y%m%d") + timedelta(days=1)
        start_date = start_dt.strftime("%Y%m%d")
    else:
        start_date = (
            datetime.strptime(end_date, "%Y%m%d") - timedelta(days=30)
        ).strftime("%Y%m%d")

    print(f"\n{'=' * 60}")
    print(f"Market Cap Data Incremental Sync")
    print(f"{'=' * 60}")
    print(f"Last sync: {metadata.get('last_sync', 'Never')}")
    print(f"Sync period: {start_date} ~ {end_date}")
    print(f"{'=' * 60}\n")

    if int(start_date) > int(end_date):
        print("Already up to date. Nothing to sync.")
        return

    print("Fetching trading days...")
    trading_days = get_trading_days(start_date, end_date)

    if not trading_days:
        print("No new trading days to sync.")
        return

    print(f"Found {len(trading_days)} trading days to sync")

    synced_dates_set: Set[str] = set(metadata.get("synced_dates", []))

    success_count = 0
    skip_count = 0
    error_count = 0
    total_new_records = 0

    for date in tqdm(trading_days, desc="Syncing"):
        if date in synced_dates_set:
            skip_count += 1
            continue

        df = download_market_cap_for_date(date)

        if df is not None and not df.empty:
            save_date_parquet(df, date)
            synced_dates_set.add(date)
            success_count += 1
            total_new_records += len(df)
        else:
            error_count += 1

        time.sleep(delay)

    metadata["last_sync"] = end_date
    metadata["synced_dates"] = sorted(list(synced_dates_set))
    save_metadata(metadata)

    print(f"\n{'=' * 60}")
    print(f"Sync Complete!")
    print(f"{'=' * 60}")
    print(f"New dates synced: {success_count}")
    print(f"Skipped (already synced): {skip_count}")
    print(f"Errors: {error_count}")
    print(f"New records: {total_new_records:,}")
    print(f"{'=' * 60}\n")


def show_status():
    metadata = load_metadata()

    print(f"\n{'=' * 60}")
    print(f"Market Cap Data Sync Status")
    print(f"{'=' * 60}")
    print(f"Data directory: {DATA_DIR}")
    print(f"Last sync: {metadata.get('last_sync', 'Never')}")

    synced_dates = metadata.get("synced_dates", [])
    print(f"Total synced dates: {len(synced_dates)}")

    if synced_dates:
        print(f"Date range: {min(synced_dates)} ~ {max(synced_dates)}")

        if DATA_DIR.exists():
            parquet_files = list(DATA_DIR.glob("*.parquet"))
            total_size = sum(f.stat().st_size for f in parquet_files)
            print(f"Parquet files: {len(parquet_files)}")
            print(f"Disk usage: {total_size / (1024 * 1024):.1f} MB")

            if parquet_files:
                sample_file = parquet_files[-1]
                sample_df = pd.read_parquet(sample_file)
                print(f"Sample ({sample_file.name}): {len(sample_df)} symbols")

    print(f"{'=' * 60}\n")


def download_specific_dates(dates: List[str], delay: float = DEFAULT_DELAY):
    print(f"\n{'=' * 60}")
    print(f"Downloading Specific Dates")
    print(f"{'=' * 60}")
    print(f"Dates: {', '.join(dates)}")
    print(f"{'=' * 60}\n")

    DATA_DIR.mkdir(parents=True, exist_ok=True)
    metadata = load_metadata()
    synced_dates_set: Set[str] = set(metadata.get("synced_dates", []))

    success_count = 0

    for date in tqdm(dates, desc="Downloading"):
        df = download_market_cap_for_date(date)

        if df is not None and not df.empty:
            save_date_parquet(df, date)
            synced_dates_set.add(date)
            success_count += 1
            print(f"  {date}: {len(df)} symbols")
        else:
            print(f"  {date}: No data available")

        time.sleep(delay)

    metadata["synced_dates"] = sorted(list(synced_dates_set))
    save_metadata(metadata)

    print(f"\nDownloaded {success_count}/{len(dates)} dates successfully")


def main():
    parser = argparse.ArgumentParser(
        description="KRX Market Cap Data Sync Tool",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  # Initial download (5 years)
  python sync_market_cap.py --init --years 5
  
  # Daily incremental sync
  python sync_market_cap.py --sync
  
  # Check status
  python sync_market_cap.py --status
  
  # Download specific dates
  python sync_market_cap.py --dates 20240101,20240102
        """,
    )

    parser.add_argument("--init", action="store_true", help="Initial bulk download")
    parser.add_argument("--sync", action="store_true", help="Incremental sync")
    parser.add_argument("--status", action="store_true", help="Show sync status")
    parser.add_argument(
        "--years",
        type=int,
        default=5,
        help="Years of history for initial download (default: 5)",
    )
    parser.add_argument(
        "--dates",
        type=str,
        help="Comma-separated list of specific dates (YYYYMMDD)",
    )
    parser.add_argument(
        "--delay",
        type=float,
        default=DEFAULT_DELAY,
        help="Delay between API calls in seconds (default: 0.5)",
    )

    args = parser.parse_args()

    if args.status:
        show_status()
    elif args.init:
        initial_download(years=args.years, delay=args.delay)
    elif args.sync:
        incremental_sync(delay=args.delay)
    elif args.dates:
        dates = [d.strip() for d in args.dates.split(",")]
        download_specific_dates(dates, delay=args.delay)
    else:
        parser.print_help()


if __name__ == "__main__":
    main()
