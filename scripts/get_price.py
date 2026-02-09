#!/usr/bin/env python3
"""
Get current/latest stock price from KRX.

Usage:
    python get_price.py <symbol>
    python get_price.py 005930
    python get_price.py 222800

Output: JSON with current price info
"""

import sys
import json
from datetime import datetime, timedelta

try:
    from pykrx import stock
except ImportError:
    print(json.dumps({"error": "pykrx not installed", "code": "DEPENDENCY_MISSING"}))
    sys.exit(1)


def get_latest_trading_date() -> str:
    """Get the most recent trading date."""
    today = datetime.now()
    # If before 4pm KST, use yesterday
    if today.hour < 16:
        target = today - timedelta(days=1)
    else:
        target = today

    # Skip weekends
    while target.weekday() >= 5:
        target -= timedelta(days=1)

    return target.strftime("%Y%m%d")


def get_price(symbol: str) -> dict:
    """Get current price info for a symbol."""
    try:
        date = get_latest_trading_date()

        # Get stock name
        try:
            name = stock.get_market_ticker_name(symbol)
        except Exception:
            name = symbol

        # Get OHLCV for the day
        df = stock.get_market_ohlcv(date, date, symbol)

        if df.empty:
            # Try previous days if no data
            for i in range(1, 8):
                prev_date = (
                    datetime.strptime(date, "%Y%m%d") - timedelta(days=i)
                ).strftime("%Y%m%d")
                df = stock.get_market_ohlcv(prev_date, prev_date, symbol)
                if not df.empty:
                    date = prev_date
                    break

        if df.empty:
            return {
                "error": f"No data available for symbol {symbol}",
                "code": "DATA_NOT_FOUND",
            }

        # Extract data
        row = df.iloc[0]

        # Get column names (Korean)
        open_price = int(row.get("시가", row.get("open", 0)))
        high_price = int(row.get("고가", row.get("high", 0)))
        low_price = int(row.get("저가", row.get("low", 0)))
        close_price = int(row.get("종가", row.get("close", 0)))
        volume = int(row.get("거래량", row.get("volume", 0)))
        change_pct = float(row.get("등락률", row.get("change", 0)))

        # Calculate change amount
        if change_pct != 0 and close_price > 0:
            prev_close = close_price / (1 + change_pct / 100)
            change_amount = close_price - int(prev_close)
        else:
            change_amount = 0

        return {
            "symbol": symbol,
            "name": name,
            "date": f"{date[:4]}-{date[4:6]}-{date[6:]}",
            "price": close_price,
            "open": open_price,
            "high": high_price,
            "low": low_price,
            "close": close_price,
            "volume": volume,
            "change": change_amount,
            "change_pct": round(change_pct, 2),
        }

    except Exception as e:
        return {"error": str(e), "code": "FETCH_ERROR"}


def main():
    if len(sys.argv) < 2:
        print(
            json.dumps(
                {
                    "error": "Symbol required. Usage: python get_price.py <symbol>",
                    "code": "INVALID_ARGUMENT",
                }
            )
        )
        sys.exit(1)

    symbol = sys.argv[1].strip()
    result = get_price(symbol)

    if "error" in result:
        print(json.dumps(result, ensure_ascii=False))
        sys.exit(1)
    else:
        print(json.dumps(result, ensure_ascii=False))
        sys.exit(0)


if __name__ == "__main__":
    main()
