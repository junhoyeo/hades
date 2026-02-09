'use client';

import { OhlcvBar, formatKRW, formatDate } from '@/lib/api';

interface PriceCardProps {
  symbol: string;
  name?: string;
  market?: string;
  data: OhlcvBar[];
  loading?: boolean;
}

export function PriceCard({ symbol, name, market, data, loading }: PriceCardProps) {
  if (loading) {
    return (
      <div className="bg-zinc-900 border border-zinc-800 rounded-xl p-6 animate-pulse">
        <div className="h-4 bg-zinc-800 rounded w-1/3 mb-4" />
        <div className="h-8 bg-zinc-800 rounded w-1/2 mb-2" />
        <div className="h-4 bg-zinc-800 rounded w-1/4" />
      </div>
    );
  }

  if (!data || data.length === 0) {
    return (
      <div className="bg-zinc-900 border border-zinc-800 rounded-xl p-6">
        <p className="text-zinc-500">No data available for {symbol}</p>
      </div>
    );
  }

  const latest = data[data.length - 1];
  const previous = data.length > 1 ? data[data.length - 2] : null;
  
  const change = previous ? latest.close - previous.close : 0;
  const changePercent = previous ? (change / previous.close) * 100 : 0;
  const isPositive = change >= 0;

  return (
    <div className="bg-zinc-900 border border-zinc-800 rounded-xl p-6">
      <div className="flex items-center justify-between mb-4">
        <div>
          <h3 className="text-lg font-semibold text-zinc-50">
            {name || symbol}
          </h3>
          <p className="text-sm text-zinc-500">
            {symbol} {market && `· ${market}`}
          </p>
        </div>
        <span className="text-xs text-zinc-500">
          {formatDate(latest.date)}
        </span>
      </div>
      
      <div className="flex items-baseline gap-3">
        <span className="text-3xl font-bold tabular-nums">
          {formatKRW(latest.close)}
        </span>
        <div className={`flex items-center gap-1 text-sm font-medium ${
          isPositive ? 'text-emerald-400' : 'text-red-400'
        }`}>
          <span>{isPositive ? '+' : ''}{formatKRW(change)}</span>
          <span>({isPositive ? '+' : ''}{changePercent.toFixed(2)}%)</span>
        </div>
      </div>

      <div className="mt-4 grid grid-cols-4 gap-4 text-sm">
        <div>
          <p className="text-zinc-500">Open</p>
          <p className="font-medium tabular-nums">{formatKRW(latest.open)}</p>
        </div>
        <div>
          <p className="text-zinc-500">High</p>
          <p className="font-medium tabular-nums text-emerald-400">{formatKRW(latest.high)}</p>
        </div>
        <div>
          <p className="text-zinc-500">Low</p>
          <p className="font-medium tabular-nums text-red-400">{formatKRW(latest.low)}</p>
        </div>
        <div>
          <p className="text-zinc-500">Volume</p>
          <p className="font-medium tabular-nums">{latest.volume.toLocaleString()}</p>
        </div>
      </div>
    </div>
  );
}
