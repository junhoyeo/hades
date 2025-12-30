#!/usr/bin/env python3
"""
KRX Market Data Sync Tool

Downloads and maintains Korean stock (KOSPI/KOSDAQ) OHLCV data.
Supports initial bulk download and incremental daily sync.

Usage:
    # Initial download (5 years of data)
    python sync_krx_data.py --init --years 5

    # Incremental sync (fetch only new data)
    python sync_krx_data.py --sync

    # Sync specific market
    python sync_krx_data.py --sync --market KOSPI

    # Force re-download specific symbols
    python sync_krx_data.py --symbols 005930,000660 --start 20200101

Requirements:
    pip install pykrx pandas pyarrow tqdm
"""

import os
import json
import time
import argparse
from datetime import datetime, timedelta
from pathlib import Path
from typing import Optional, List, Dict

import pandas as pd
from tqdm import tqdm

try:
    from pykrx import stock
except ImportError:
    print("Error: pykrx not installed. Run: pip install pykrx")
    exit(1)

# Configuration
DATA_DIR = Path(__file__).parent.parent / "data" / "ohlcv"
METADATA_FILE = DATA_DIR / "_sync_metadata.json"
DEFAULT_DELAY = 0.5  # seconds between API calls (respect rate limits)


def get_latest_trading_date() -> str:
    """Get the most recent trading date (yesterday if today's market hasn't closed)."""
    today = datetime.now()
    # If before 4pm KST, use yesterday
    if today.hour < 16:
        target = today - timedelta(days=1)
    else:
        target = today

    # Skip weekends
    while target.weekday() >= 5:  # Saturday=5, Sunday=6
        target -= timedelta(days=1)

    return target.strftime("%Y%m%d")


def load_metadata() -> Dict:
    """Load sync metadata (last sync dates per symbol)."""
    if METADATA_FILE.exists():
        with open(METADATA_FILE, "r") as f:
            return json.load(f)
    return {"last_sync": None, "symbols": {}}


def save_metadata(metadata: Dict):
    """Save sync metadata."""
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    with open(METADATA_FILE, "w") as f:
        json.dump(metadata, f, indent=2, ensure_ascii=False)


def get_all_tickers(market: str = "ALL", date: Optional[str] = None) -> List[str]:
    """Get all stock tickers for a market."""
    if date is None:
        date = get_latest_trading_date()

    if market == "ALL":
        kospi = stock.get_market_ticker_list(date, market="KOSPI")
        kosdaq = stock.get_market_ticker_list(date, market="KOSDAQ")
        return list(set(kospi + kosdaq))
    else:
        return stock.get_market_ticker_list(date, market=market)


COLUMN_MAP = {
    "날짜": "date",
    "시가": "open",
    "고가": "high",
    "저가": "low",
    "종가": "close",
    "거래량": "volume",
    "거래대금": "amount",
    "등락률": "change",
}


def download_ohlcv(
    ticker: str, start_date: str, end_date: str
) -> Optional[pd.DataFrame]:
    """Download OHLCV data for a single ticker."""
    try:
        df = stock.get_market_ohlcv(start_date, end_date, ticker)
        if df.empty:
            return None

        df = df.reset_index()
        df.columns = [COLUMN_MAP.get(c, c) for c in df.columns]

        if "date" in df.columns:
            df["date"] = df["date"].dt.strftime("%Y%m%d").astype(int)

        for col in ["open", "high", "low", "close", "volume"]:
            if col in df.columns:
                df[col] = df[col].astype("int64")

        if "amount" in df.columns:
            df["amount"] = df["amount"].astype("int64")
        else:
            df["amount"] = 0

        if "change" not in df.columns:
            df["change"] = 0.0

        return df[
            ["date", "open", "high", "low", "close", "volume", "amount", "change"]
        ]
    except Exception as e:
        print(f"  Error downloading {ticker}: {e}")
        return None


def save_parquet(df: pd.DataFrame, ticker: str):
    """Save DataFrame to Parquet file."""
    filepath = DATA_DIR / f"{ticker}.parquet"
    df.to_parquet(filepath, index=False, engine="pyarrow")


def load_parquet(ticker: str) -> Optional[pd.DataFrame]:
    """Load existing Parquet file for a ticker."""
    filepath = DATA_DIR / f"{ticker}.parquet"
    if filepath.exists():
        return pd.read_parquet(filepath)
    return None


def merge_data(existing: pd.DataFrame, new_data: pd.DataFrame) -> pd.DataFrame:
    """Merge existing data with new data, avoiding duplicates."""
    if existing is None or existing.empty:
        return new_data

    # Concatenate and remove duplicates (keep latest)
    combined = pd.concat([existing, new_data], ignore_index=True)
    combined = combined.drop_duplicates(subset=["date"], keep="last")
    combined = combined.sort_values("date").reset_index(drop=True)

    return combined


def initial_download(years: int = 5, market: str = "ALL", delay: float = DEFAULT_DELAY):
    """Download historical data for all stocks."""
    end_date = get_latest_trading_date()
    start_date = (
        datetime.strptime(end_date, "%Y%m%d") - timedelta(days=years * 365)
    ).strftime("%Y%m%d")

    print(f"\n{'=' * 60}")
    print(f"KRX Data Initial Download")
    print(f"{'=' * 60}")
    print(f"Period: {start_date} ~ {end_date} ({years} years)")
    print(f"Market: {market}")
    print(f"Output: {DATA_DIR}")
    print(f"{'=' * 60}\n")

    # Create output directory
    DATA_DIR.mkdir(parents=True, exist_ok=True)

    # Get all tickers
    print("Fetching ticker list...")
    tickers = get_all_tickers(market, end_date)
    print(f"Found {len(tickers)} tickers")

    # Load metadata
    metadata = load_metadata()
    metadata["last_sync"] = end_date

    # Download each ticker
    success_count = 0
    error_count = 0

    for ticker in tqdm(tickers, desc="Downloading"):
        try:
            name = stock.get_market_ticker_name(ticker)
        except:
            name = ticker

        df = download_ohlcv(ticker, start_date, end_date)

        if df is not None and not df.empty:
            save_parquet(df, ticker)
            metadata["symbols"][ticker] = {
                "name": name,
                "last_date": int(df["date"].max()),
                "first_date": int(df["date"].min()),
                "rows": len(df),
            }
            success_count += 1
        else:
            error_count += 1

        time.sleep(delay)  # Rate limiting

    # Save metadata
    save_metadata(metadata)

    print(f"\n{'=' * 60}")
    print(f"Download Complete!")
    print(f"{'=' * 60}")
    print(f"Success: {success_count} symbols")
    print(f"Errors:  {error_count} symbols")
    print(f"Data saved to: {DATA_DIR}")
    print(f"{'=' * 60}\n")


def incremental_sync(market: str = "ALL", delay: float = DEFAULT_DELAY):
    """Sync only new data since last sync."""
    metadata = load_metadata()

    if not metadata["symbols"]:
        print("No existing data found. Run --init first.")
        return

    end_date = get_latest_trading_date()

    print(f"\n{'=' * 60}")
    print(f"KRX Data Incremental Sync")
    print(f"{'=' * 60}")
    print(f"Last sync: {metadata.get('last_sync', 'Never')}")
    print(f"Sync to: {end_date}")
    print(f"Market: {market}")
    print(f"{'=' * 60}\n")

    # Get current tickers (includes newly listed stocks)
    print("Fetching current ticker list...")
    current_tickers = set(get_all_tickers(market, end_date))
    existing_tickers = set(metadata["symbols"].keys())

    # Find new listings
    new_tickers = current_tickers - existing_tickers
    if new_tickers:
        print(f"Found {len(new_tickers)} newly listed stocks")

    # Combine all tickers to sync
    all_tickers = current_tickers

    updated_count = 0
    new_count = 0
    skipped_count = 0

    for ticker in tqdm(all_tickers, desc="Syncing"):
        is_new = ticker in new_tickers

        if is_new:
            # New stock - download all available data (last 5 years)
            start_date = (
                datetime.strptime(end_date, "%Y%m%d") - timedelta(days=5 * 365)
            ).strftime("%Y%m%d")
            existing_df = None
        else:
            # Existing stock - check if update needed
            symbol_meta = metadata["symbols"].get(ticker, {})
            last_date = symbol_meta.get("last_date")

            if last_date and int(last_date) >= int(end_date):
                skipped_count += 1
                continue  # Already up to date

            # Fetch from day after last date
            if last_date:
                start_dt = datetime.strptime(str(last_date), "%Y%m%d") + timedelta(
                    days=1
                )
                start_date = start_dt.strftime("%Y%m%d")
            else:
                start_date = (
                    datetime.strptime(end_date, "%Y%m%d") - timedelta(days=5 * 365)
                ).strftime("%Y%m%d")

            existing_df = load_parquet(ticker)

        # Skip if start_date > end_date
        if int(start_date) > int(end_date):
            skipped_count += 1
            continue

        # Download new data
        new_df = download_ohlcv(ticker, start_date, end_date)

        if new_df is not None and not new_df.empty:
            # Merge with existing data
            if not is_new and existing_df is not None:
                merged_df = merge_data(existing_df, new_df)
            else:
                merged_df = new_df

            # Save updated data
            save_parquet(merged_df, ticker)

            # Update metadata
            try:
                name = stock.get_market_ticker_name(ticker)
            except:
                name = ticker

            metadata["symbols"][ticker] = {
                "name": name,
                "last_date": int(merged_df["date"].max()),
                "first_date": int(merged_df["date"].min()),
                "rows": len(merged_df),
            }

            if is_new:
                new_count += 1
            else:
                updated_count += 1

        time.sleep(delay)  # Rate limiting

    # Update last sync date
    metadata["last_sync"] = end_date
    save_metadata(metadata)

    print(f"\n{'=' * 60}")
    print(f"Sync Complete!")
    print(f"{'=' * 60}")
    print(f"Updated: {updated_count} symbols")
    print(f"New:     {new_count} symbols")
    print(f"Skipped: {skipped_count} symbols (already up to date)")
    print(f"{'=' * 60}\n")


def download_specific_symbols(
    symbols: List[str], start_date: str, end_date: str, delay: float = DEFAULT_DELAY
):
    """Download specific symbols."""
    print(f"\n{'=' * 60}")
    print(f"Downloading Specific Symbols")
    print(f"{'=' * 60}")
    print(f"Symbols: {', '.join(symbols)}")
    print(f"Period: {start_date} ~ {end_date}")
    print(f"{'=' * 60}\n")

    DATA_DIR.mkdir(parents=True, exist_ok=True)
    metadata = load_metadata()

    for ticker in tqdm(symbols, desc="Downloading"):
        df = download_ohlcv(ticker, start_date, end_date)

        if df is not None and not df.empty:
            # Merge with existing if available
            existing_df = load_parquet(ticker)
            if existing_df is not None:
                df = merge_data(existing_df, df)

            save_parquet(df, ticker)

            try:
                name = stock.get_market_ticker_name(ticker)
            except:
                name = ticker

            metadata["symbols"][ticker] = {
                "name": name,
                "last_date": int(df["date"].max()),
                "first_date": int(df["date"].min()),
                "rows": len(df),
            }
            print(f"  {ticker} ({name}): {len(df)} rows")
        else:
            print(f"  {ticker}: No data available")

        time.sleep(delay)

    save_metadata(metadata)
    print("\nDone!")


def show_status():
    """Show current sync status."""
    metadata = load_metadata()

    print(f"\n{'=' * 60}")
    print(f"KRX Data Sync Status")
    print(f"{'=' * 60}")
    print(f"Data directory: {DATA_DIR}")
    print(f"Last sync: {metadata.get('last_sync', 'Never')}")
    print(f"Total symbols: {len(metadata.get('symbols', {}))}")

    if metadata.get("symbols"):
        # Count by first letter of ticker (rough market split)
        kospi_count = sum(1 for t in metadata["symbols"] if t[0] == "0")
        kosdaq_count = len(metadata["symbols"]) - kospi_count
        print(f"  KOSPI: ~{kospi_count}")
        print(f"  KOSDAQ: ~{kosdaq_count}")

        # Show disk usage
        total_size = sum(f.stat().st_size for f in DATA_DIR.glob("*.parquet"))
        print(f"Disk usage: {total_size / (1024 * 1024):.1f} MB")

    print(f"{'=' * 60}\n")


def main():
    parser = argparse.ArgumentParser(
        description="KRX Market Data Sync Tool",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  # Initial download (5 years)
  python sync_krx_data.py --init --years 5
  
  # Daily incremental sync
  python sync_krx_data.py --sync
  
  # Check status
  python sync_krx_data.py --status
  
  # Download specific symbols
  python sync_krx_data.py --symbols 005930,000660 --start 20200101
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
        "--market",
        type=str,
        default="ALL",
        choices=["ALL", "KOSPI", "KOSDAQ"],
        help="Market to sync",
    )
    parser.add_argument(
        "--symbols", type=str, help="Comma-separated list of specific symbols"
    )
    parser.add_argument(
        "--start", type=str, help="Start date (YYYYMMDD) for specific symbols"
    )
    parser.add_argument(
        "--delay",
        type=float,
        default=DEFAULT_DELAY,
        help="Delay between API calls (seconds)",
    )

    args = parser.parse_args()

    if args.status:
        show_status()
    elif args.init:
        initial_download(years=args.years, market=args.market, delay=args.delay)
    elif args.sync:
        incremental_sync(market=args.market, delay=args.delay)
    elif args.symbols:
        symbols = [s.strip() for s in args.symbols.split(",")]
        end_date = get_latest_trading_date()
        start_date = args.start or (
            datetime.strptime(end_date, "%Y%m%d") - timedelta(days=5 * 365)
        ).strftime("%Y%m%d")
        download_specific_symbols(symbols, start_date, end_date, delay=args.delay)
    else:
        parser.print_help()


if __name__ == "__main__":
    main()
