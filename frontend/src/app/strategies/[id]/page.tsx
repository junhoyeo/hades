'use client';

import { useMemo } from 'react';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { useStrategy } from '@/hooks/useStrategy';
import { useMarketBenchmark } from '@/hooks/useMarketBenchmark';
import { TradeLogTable } from '@/components/tables';
import { EquityCurveChart, PercentReturnData } from '@/components/charts';
import { ConfigurationDisplay } from '@/components/ui';

const INITIAL_CAPITAL = 100_000_000;

function formatPercent(value: number): string {
  return `${value >= 0 ? '+' : ''}${value.toFixed(2)}%`;
}

function formatKRW(value: number): string {
  return new Intl.NumberFormat('ko-KR').format(value) + '원';
}

export default function StrategyDetailPage() {
  const params = useParams();
  const id = params.id as string;
  const { data, isLoading, error } = useStrategy(id);

  const { strategyEquityCurve, startDate, endDate, marketType } = useMemo(() => {
    if (!data) {
      return { strategyEquityCurve: [], startDate: 0, endDate: 0, marketType: 'kospi' as const };
    }

    const { result, trades } = data;
    
    const validTrades = trades.filter(t => 
      t.exit_date && 
      t.exit_date > 0 && 
      typeof t.return_pct === 'number' &&
      Number.isFinite(t.return_pct) &&
      t.return_pct > -100
    );
    const sortedTrades = [...validTrades].sort((a, b) => a.exit_date - b.exit_date);

    // Group trades by exit_date and collect returns
    const dailyReturnsByDate = new Map<number, number[]>();
    for (const trade of sortedTrades) {
      const existing = dailyReturnsByDate.get(trade.exit_date) || [];
      existing.push(trade.return_pct);
      dailyReturnsByDate.set(trade.exit_date, existing);
    }

    // Build equity curve using AVERAGE return per day (equal-weight portfolio)
    // Not multiplication - that was causing thousands of % returns!
    const curve = Array.from(dailyReturnsByDate.entries())
      .sort((a, b) => a[0] - b[0])
      .reduce<Array<{ date: number; value: number }>>((acc, [date, returns]) => {
        const avgReturnPct = returns.reduce((sum, r) => sum + r, 0) / returns.length;
        const prevValue = acc.length > 0 ? acc[acc.length - 1].value : INITIAL_CAPITAL;
        acc.push({ date, value: prevValue * (1 + avgReturnPct / 100) });
        return acc;
      }, []);

    return {
      strategyEquityCurve: curve,
      startDate: curve.length > 0 ? curve[0].date : 0,
      endDate: curve.length > 0 ? curve[curve.length - 1].date : 0,
      marketType: (result.market === 'all' ? 'kospi' : result.market) as 'kospi' | 'kosdaq',
    };
  }, [data]);

  const { data: benchmarkData } = useMarketBenchmark(marketType, startDate, endDate);

  const equityCurve: PercentReturnData[] = useMemo(() => {
    // If we have benchmark data, use its daily dates for granularity
    // and carry forward strategy values for dates between trade exits
    if (benchmarkData && benchmarkData.length > 0) {
      // Build a map for quick lookup of strategy equity values by date
      const strategyValueByDate = new Map<number, number>();
      strategyEquityCurve.forEach((point) => {
        strategyValueByDate.set(point.date, point.value);
      });

      // Sort strategy dates to find the last known value before any benchmark date
      const sortedStrategyDates = [...strategyValueByDate.keys()].sort((a, b) => a - b);
      
      // Build daily equity curve using benchmark dates as reference
      let lastStrategyValue = INITIAL_CAPITAL;
      
      return benchmarkData.map((benchmark) => {
        // Find the most recent strategy value on or before this date
        for (let i = sortedStrategyDates.length - 1; i >= 0; i--) {
          if (sortedStrategyDates[i] <= benchmark.date) {
            lastStrategyValue = strategyValueByDate.get(sortedStrategyDates[i])!;
            break;
          }
        }
        
        const strategyReturn = ((lastStrategyValue - INITIAL_CAPITAL) / INITIAL_CAPITAL) * 100;
        return {
          date: benchmark.date,
          strategyReturn,
          benchmarkReturn: benchmark.cumulativeReturn,
        };
      });
    }

    // Fallback: no benchmark data, use strategy points directly
    return strategyEquityCurve.map((point) => {
      const strategyReturn = ((point.value - INITIAL_CAPITAL) / INITIAL_CAPITAL) * 100;
      return {
        date: point.date,
        strategyReturn,
        benchmarkReturn: undefined,
      };
    });
  }, [strategyEquityCurve, benchmarkData]);

  if (isLoading) {
    return (
      <main className="min-h-screen p-8">
        <div className="text-center py-8">Loading strategy...</div>
      </main>
    );
  }
  
  if (error || !data) {
    return (
      <main className="min-h-screen p-8">
        <div className="text-center py-8 text-red-500">Failed to load strategy</div>
      </main>
    );
  }

  const { result, trades } = data;
  
  return (
    <main className="min-h-screen p-8">
      <Link href="/" className="text-blue-600 hover:underline mb-4 inline-block">
        ← 전략 목록으로
      </Link>
      
      <h1 className="text-3xl font-bold mb-2">
        {result.filter_preset} / {result.rotation} / {result.selection} / {result.entry}
      </h1>
      <p className="text-gray-500 uppercase mb-8">{result.market}</p>
      
      {/* Stats Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4 mb-8">
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">최종 수익률</div>
          <div className={`text-2xl font-bold ${result.total_return >= 0 ? 'text-green-600' : 'text-red-600'}`}>
            {formatPercent(result.total_return)}
          </div>
        </div>
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">최종 자산</div>
          <div className="text-2xl font-bold">{formatKRW(result.final_value)}</div>
        </div>
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">승률</div>
          <div className="text-2xl font-bold">{result.win_rate.toFixed(1)}%</div>
        </div>
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">거래 횟수</div>
          <div className="text-2xl font-bold">{result.num_trades}회</div>
        </div>
      </div>
      
      {/* More Stats */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4 mb-8">
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">평균 수익 (승)</div>
          <div className="text-xl font-bold text-green-600">{formatPercent(result.avg_win)}</div>
        </div>
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">평균 손실 (패)</div>
          <div className="text-xl font-bold text-red-600">{formatPercent(result.avg_loss)}</div>
        </div>
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">최고 수익</div>
          <div className="text-xl font-bold text-green-600">{formatPercent(result.best_trade)}</div>
        </div>
        <div className="bg-white p-4 rounded-lg shadow">
          <div className="text-sm text-gray-500">최대 손실</div>
          <div className="text-xl font-bold text-red-600">{formatPercent(result.worst_trade)}</div>
        </div>
      </div>
      
      {/* Configuration Display */}
      <section className="mb-8">
        <ConfigurationDisplay
          filterPreset={result.filter_preset}
          customFilter={result.custom_filter}
          selectionConfig={result.selection_config}
          selection={result.selection}
        />
      </section>
      
      {/* Equity Curve */}
      {equityCurve.length > 0 && (
        <section className="mb-8">
          <h2 className="text-xl font-semibold mb-4">수익률 비교 (누적 %)</h2>
          <div className="bg-white p-4 rounded-lg shadow">
            <EquityCurveChart 
              data={equityCurve} 
              benchmarkLabel={result.market === 'all' ? 'KOSPI' : result.market.toUpperCase()}
            />
          </div>
        </section>
      )}
      
      {/* Trade Log */}
      <section>
        <h2 className="text-xl font-semibold mb-4">거래 내역 ({trades.length}건)</h2>
        <div className="bg-white rounded-lg shadow overflow-hidden">
          <TradeLogTable trades={trades} />
        </div>
      </section>
    </main>
  );
}
