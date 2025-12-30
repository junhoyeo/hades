'use client';

import { useState } from 'react';
import Link from 'next/link';
import { useStrategies } from '@/hooks/useStrategies';
import { SortHeader } from '@/components/ui/SortHeader';
import { MarketFilter } from '@/components/ui/MarketFilter';
import { StrategyResult } from '@/lib/types';

const SORT_COLUMNS = [
  { key: 'total_return', label: '최종수익률' },
  { key: 'win_rate', label: '승률' },
  { key: 'avg_win', label: '평균수익' },
  { key: 'avg_loss', label: '평균손실' },
  { key: 'best_trade', label: '최고수익' },
  { key: 'worst_trade', label: '최대손실' },
];

function formatPercent(value: number): string {
  return `${value >= 0 ? '+' : ''}${value.toFixed(2)}%`;
}

export function StrategiesTable() {
  const [sortBy, setSortBy] = useState<string>('total_return');
  const [sortOrder, setSortOrder] = useState<'asc' | 'desc'>('desc');
  const [market, setMarket] = useState<string>('all');
  
  const { data: strategies, isLoading, error } = useStrategies({
    sortBy,
    sortOrder,
    market,
  });
  
  const handleSort = (key: string) => {
    if (sortBy === key) {
      setSortOrder(sortOrder === 'desc' ? 'asc' : 'desc');
    } else {
      setSortBy(key);
      setSortOrder('desc');
    }
  };
  
  if (isLoading) {
    return <div className="text-center py-8">Loading strategies...</div>;
  }
  
  if (error) {
    return <div className="text-center py-8 text-red-500">Error loading strategies</div>;
  }
  
  return (
    <div className="space-y-4">
      <div className="flex justify-between items-center">
        <MarketFilter value={market} onChange={setMarket} />
        <span className="text-gray-500">{strategies?.length || 0} strategies</span>
      </div>
      
      <div className="overflow-x-auto">
        <table className="w-full border-collapse">
          <thead>
            <tr className="bg-gray-50 border-b">
              <th className="px-4 py-3 text-left">전략</th>
              {SORT_COLUMNS.map(col => (
                <th key={col.key} className="px-4 py-3 text-right">
                  <SortHeader
                    label={col.label}
                    sortKey={col.key}
                    currentSort={sortBy}
                    currentOrder={sortBy === col.key ? sortOrder : null}
                    onSort={handleSort}
                  />
                </th>
              ))}
              <th className="px-4 py-3 text-right">거래수</th>
            </tr>
          </thead>
          <tbody>
            {strategies?.map((strategy: StrategyResult) => (
              <tr key={strategy.id} className="border-b hover:bg-gray-50">
                <td className="px-4 py-3">
                  <Link 
                    href={`/strategies/${strategy.id}`}
                    className="text-blue-600 hover:underline"
                  >
                    {strategy.filter_preset} / {strategy.rotation} / {strategy.selection} / {strategy.entry}
                  </Link>
                  <div className="text-xs text-gray-500 uppercase">{strategy.market}</div>
                </td>
                <td className={`px-4 py-3 text-right font-mono ${strategy.total_return >= 0 ? 'text-green-600' : 'text-red-600'}`}>
                  {formatPercent(strategy.total_return)}
                </td>
                <td className="px-4 py-3 text-right font-mono">{strategy.win_rate.toFixed(1)}%</td>
                <td className="px-4 py-3 text-right font-mono text-green-600">{formatPercent(strategy.avg_win)}</td>
                <td className="px-4 py-3 text-right font-mono text-red-600">{formatPercent(strategy.avg_loss)}</td>
                <td className="px-4 py-3 text-right font-mono text-green-600">{formatPercent(strategy.best_trade)}</td>
                <td className="px-4 py-3 text-right font-mono text-red-600">{formatPercent(strategy.worst_trade)}</td>
                <td className="px-4 py-3 text-right">{strategy.num_trades}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      
      {(!strategies || strategies.length === 0) && (
        <div className="text-center py-8 text-gray-500">
          No strategies found. Run a backtest to see results here.
        </div>
      )}
    </div>
  );
}
