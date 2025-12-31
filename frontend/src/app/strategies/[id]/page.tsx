'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { useStrategy } from '@/hooks/useStrategy';
import { useMarketBenchmark } from '@/hooks/useMarketBenchmark';
import { TradeLogTable } from '@/components/tables';
import { 
  EquityCurveChart, 
  PercentReturnData, 
  DrawdownChart, 
  DrawdownData,
  MonthlyHeatmap, 
  ReturnsDistribution 
} from '@/components/charts';
import { ConfigurationDisplay } from '@/components/ui';
import { TradeLog } from '@/lib/types';

const INITIAL_CAPITAL = 100_000_000;

type TabId = 'overview' | 'charts' | 'trades';

interface Tab {
  id: TabId;
  label: string;
}

const TABS: Tab[] = [
  { id: 'overview', label: '개요' },
  { id: 'charts', label: '차트' },
  { id: 'trades', label: '거래' },
];

function formatDateYYYYMMDD(dateNum: number): string {
  const year = Math.floor(dateNum / 10000);
  const month = Math.floor((dateNum % 10000) / 100);
  const day = dateNum % 100;
  return `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
}

function calculateDrawdown(equityCurve: { date: number; value: number }[]): DrawdownData[] {
  if (equityCurve.length === 0) return [];
  
  let peak = equityCurve[0].value;
  return equityCurve.map(point => {
    peak = Math.max(peak, point.value);
    const drawdown = peak > 0 ? (point.value - peak) / peak : 0;
    return { 
      date: formatDateYYYYMMDD(point.date), 
      drawdown 
    };
  });
}

interface MonthlyReturn {
  year: number;
  month: number;
  return: number;
}

function calculateMonthlyReturns(trades: TradeLog[]): MonthlyReturn[] {
  const monthlyReturnsMap = new Map<string, number[]>();
  
  for (const trade of trades) {
    if (!trade.exit_date || trade.return_pct === undefined) continue;
    
    const year = Math.floor(trade.exit_date / 10000);
    const month = Math.floor((trade.exit_date % 10000) / 100);
    const key = `${year}-${month}`;
    
    if (!monthlyReturnsMap.has(key)) {
      monthlyReturnsMap.set(key, []);
    }
    monthlyReturnsMap.get(key)!.push(trade.return_pct);
  }
  
  const result: MonthlyReturn[] = [];
  for (const [key, returns] of monthlyReturnsMap) {
    const [yearStr, monthStr] = key.split('-');
    const year = parseInt(yearStr, 10);
    const month = parseInt(monthStr, 10);
    
    let compoundReturn = 1;
    for (const r of returns) {
      compoundReturn *= (1 + r / 100);
    }
    
    result.push({
      year,
      month,
      return: compoundReturn - 1,
    });
  }
  
  result.sort((a, b) => a.year !== b.year ? a.year - b.year : a.month - b.month);
  
  return result;
}

function extractDailyReturns(equityCurve: { date: number; value: number }[]): number[] {
  if (equityCurve.length < 2) return [];
  
  return equityCurve.slice(1).map((point, i) => {
    const prevValue = equityCurve[i].value;
    if (prevValue === 0) return 0;
    return (point.value - prevValue) / prevValue;
  });
}

function formatPercent(value: number): string {
  return `${value >= 0 ? '+' : ''}${value.toFixed(2)}%`;
}

const SUNDAY = 0;
const SATURDAY = 6;

function generateTradingDays(startYYYYMMDD: number, endYYYYMMDD: number): number[] {
  const dates: number[] = [];
  
  const startYear = Math.floor(startYYYYMMDD / 10000);
  const startMonth = Math.floor((startYYYYMMDD % 10000) / 100) - 1;
  const startDay = startYYYYMMDD % 100;
  
  const endYear = Math.floor(endYYYYMMDD / 10000);
  const endMonth = Math.floor((endYYYYMMDD % 10000) / 100) - 1;
  const endDay = endYYYYMMDD % 100;
  
  const current = new Date(startYear, startMonth, startDay);
  const end = new Date(endYear, endMonth, endDay);
  
  while (current <= end) {
    const dayOfWeek = current.getDay();
    if (dayOfWeek !== SUNDAY && dayOfWeek !== SATURDAY) {
      const yyyymmdd = 
        current.getFullYear() * 10000 + 
        (current.getMonth() + 1) * 100 + 
        current.getDate();
      dates.push(yyyymmdd);
    }
    current.setDate(current.getDate() + 1);
  }
  
  return dates;
}

function formatKRW(value: number): string {
  return new Intl.NumberFormat('ko-KR').format(value) + '원';
}

export default function StrategyDetailPage() {
  const params = useParams();
  const id = params.id as string;
  const { data, isLoading, error } = useStrategy(id);
  const [activeTab, setActiveTab] = useState<TabId>('overview');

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

    const dailyReturnsByDate = new Map<number, number[]>();
    for (const trade of sortedTrades) {
      const existing = dailyReturnsByDate.get(trade.exit_date) || [];
      existing.push(trade.return_pct);
      dailyReturnsByDate.set(trade.exit_date, existing);
    }

    const curve = Array.from(dailyReturnsByDate.entries())
      .sort((a, b) => a[0] - b[0])
      .reduce<Array<{ date: number; value: number }>>((acc, [date, returns]) => {
        const avgReturnPct = returns.reduce((sum, r) => sum + r, 0) / returns.length;
        const prevValue = acc.length > 0 ? acc[acc.length - 1].value : INITIAL_CAPITAL;
        acc.push({ date, value: prevValue * (1 + avgReturnPct / 100) });
        return acc;
      }, []);

    const earliestEntryDate = validTrades.length > 0
      ? Math.min(...validTrades.map(t => t.entry_date))
      : 0;
    const latestExitDate = curve.length > 0 ? curve[curve.length - 1].date : 0;
    
    const normalizedMarket = result.market?.toLowerCase() || 'kospi';

    return {
      strategyEquityCurve: curve,
      startDate: earliestEntryDate || (curve.length > 0 ? curve[0].date : 0),
      endDate: latestExitDate,
      marketType: (normalizedMarket === 'all' ? 'kospi' : normalizedMarket) as 'kospi' | 'kosdaq',
    };
  }, [data]);

  const { data: benchmarkData } = useMarketBenchmark(marketType, startDate, endDate);

  const equityCurve: PercentReturnData[] = useMemo(() => {
    if (strategyEquityCurve.length === 0) {
      return [];
    }

    const strategyValueByDate = new Map<number, number>();
    strategyEquityCurve.forEach((point) => {
      strategyValueByDate.set(point.date, point.value);
    });

    const sortedStrategyDates = [...strategyValueByDate.keys()].sort((a, b) => a - b);
    
    const dailyDates = benchmarkData && benchmarkData.length > 0
      ? benchmarkData.map(b => b.date)
      : generateTradingDays(startDate, endDate);

    let lastStrategyValue = INITIAL_CAPITAL;
    
    return dailyDates.map((date) => {
      for (let i = sortedStrategyDates.length - 1; i >= 0; i--) {
        if (sortedStrategyDates[i] <= date) {
          lastStrategyValue = strategyValueByDate.get(sortedStrategyDates[i])!;
          break;
        }
      }
      
      const strategyReturn = ((lastStrategyValue - INITIAL_CAPITAL) / INITIAL_CAPITAL) * 100;
      const benchmarkPoint = benchmarkData?.find(b => b.date === date);
      
      return {
        date,
        strategyReturn,
        benchmarkReturn: benchmarkPoint?.cumulativeReturn,
      };
    });
  }, [strategyEquityCurve, benchmarkData, startDate, endDate]);

  const dailyEquityForDrawdown = useMemo(() => {
    return equityCurve.map(point => ({
      date: point.date,
      value: INITIAL_CAPITAL * (1 + point.strategyReturn / 100),
    }));
  }, [equityCurve]);

  const drawdownData = useMemo(() => 
    calculateDrawdown(dailyEquityForDrawdown), 
    [dailyEquityForDrawdown]
  );

  const monthlyReturns = useMemo(() => 
    data ? calculateMonthlyReturns(data.trades) : [], 
    [data]
  );

  const dailyReturns = useMemo(() => 
    extractDailyReturns(strategyEquityCurve), 
    [strategyEquityCurve]
  );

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
      <p className="text-gray-500 uppercase mb-6">{result.market}</p>
      
      <div className="border-b border-gray-200 mb-6">
        <nav className="flex gap-4">
          {TABS.map((tab) => (
            <button
              key={tab.id}
              onClick={() => setActiveTab(tab.id)}
              className={`py-3 px-1 border-b-2 font-medium text-sm transition-colors ${
                activeTab === tab.id
                  ? 'border-blue-500 text-blue-600'
                  : 'border-transparent text-gray-500 hover:text-gray-700 hover:border-gray-300'
              }`}
            >
              {tab.label}
            </button>
          ))}
        </nav>
      </div>

      {activeTab === 'overview' && (
        <>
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
          
          <section className="mb-8">
            <ConfigurationDisplay
              filterPreset={result.filter_preset}
              customFilter={result.custom_filter}
              selectionConfig={result.selection_config}
              selection={result.selection}
            />
          </section>
          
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
        </>
      )}

      {activeTab === 'charts' && (
        <div className="space-y-8">
          {drawdownData.length > 0 && (
            <section>
              <div className="bg-white p-4 rounded-lg shadow">
                <DrawdownChart data={drawdownData} />
              </div>
            </section>
          )}
          
          {monthlyReturns.length > 0 && (
            <section>
              <div className="bg-white p-4 rounded-lg shadow">
                <MonthlyHeatmap data={monthlyReturns} />
              </div>
            </section>
          )}
          
          {dailyReturns.length > 0 && (
            <section>
              <div className="bg-white p-4 rounded-lg shadow">
                <ReturnsDistribution returns={dailyReturns} />
              </div>
            </section>
          )}
          
          {drawdownData.length === 0 && monthlyReturns.length === 0 && dailyReturns.length === 0 && (
            <div className="text-center py-8 text-gray-500">
              차트 데이터가 없습니다
            </div>
          )}
        </div>
      )}

      {activeTab === 'trades' && (
        <section>
          <h2 className="text-xl font-semibold mb-4">거래 내역 ({trades.length}건)</h2>
          <div className="bg-white rounded-lg shadow overflow-hidden">
            <TradeLogTable trades={trades} />
          </div>
        </section>
      )}
    </main>
  );
}
