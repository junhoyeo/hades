'use client';

import { TradeLog } from '@/lib/types';

interface TradeLogTableProps {
  trades: TradeLog[];
}

function formatDate(yyyymmdd: number): string {
  const month = Math.floor((yyyymmdd % 10000) / 100);
  const day = yyyymmdd % 100;
  return `${month}/${day}`;
}

function formatKRW(value: number): string {
  return new Intl.NumberFormat('ko-KR').format(value);
}

function formatPercent(value: number): string {
  return `${value >= 0 ? '+' : ''}${value.toFixed(2)}%`;
}

export function TradeLogTable({ trades }: TradeLogTableProps) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full border-collapse text-sm">
        <thead>
          <tr className="bg-gray-50 border-b">
            <th className="px-3 py-2 text-left">기간</th>
            <th className="px-3 py-2 text-left">종목</th>
            <th className="px-3 py-2 text-right">시그널</th>
            <th className="px-3 py-2 text-center">매수일</th>
            <th className="px-3 py-2 text-right">매수가</th>
            <th className="px-3 py-2 text-center">매도일</th>
            <th className="px-3 py-2 text-right">매도가</th>
            <th className="px-3 py-2 text-right">수량</th>
            <th className="px-3 py-2 text-right">수익률</th>
          </tr>
        </thead>
        <tbody>
          {trades.map((trade, idx) => (
            <tr key={idx} className="border-b hover:bg-gray-50">
              <td className="px-3 py-2">{trade.period_label}</td>
              <td className="px-3 py-2">
                <div>{trade.stock_name}</div>
                <div className="text-xs text-gray-500">{trade.symbol}</div>
              </td>
              <td className="px-3 py-2 text-right font-mono">{formatPercent(trade.signal)}</td>
              <td className="px-3 py-2 text-center">{formatDate(trade.entry_date)}</td>
              <td className="px-3 py-2 text-right font-mono">{formatKRW(trade.entry_price)}</td>
              <td className="px-3 py-2 text-center">{formatDate(trade.exit_date)}</td>
              <td className="px-3 py-2 text-right font-mono">{formatKRW(trade.exit_price)}</td>
              <td className="px-3 py-2 text-right">{trade.shares}</td>
              <td className={`px-3 py-2 text-right font-mono font-medium ${trade.return_pct >= 0 ? 'text-green-600' : 'text-red-600'}`}>
                {formatPercent(trade.return_pct)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
