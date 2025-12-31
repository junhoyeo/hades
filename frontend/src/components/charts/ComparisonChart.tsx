'use client';

import { useEffect, useRef, useState } from 'react';
import { createChart, IChartApi, LineData, Time, LineSeries, ISeriesApi } from 'lightweight-charts';

export interface EquityPoint {
  date: string;
  value: number;
}

export interface StrategyData {
  name: string;
  data: EquityPoint[];
  finalReturn: number;
}

interface ComparisonChartProps {
  strategies: StrategyData[];
  benchmark?: EquityPoint[];
  height?: number;
}

const STRATEGY_COLORS = ['#2563eb', '#22c55e', '#f97316', '#a855f7', '#ef4444'];
const BENCHMARK_COLOR = '#9ca3af';

function dateStringToTime(dateStr: string): Time {
  return dateStr as Time;
}

export function ComparisonChart({ strategies, benchmark, height = 400 }: ComparisonChartProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const chartRef = useRef<IChartApi | null>(null);
  const [visibleSeries, setVisibleSeries] = useState<Set<string>>(
    new Set(strategies.map(s => s.name))
  );

  useEffect(() => {
    if (!containerRef.current || strategies.length === 0) return;

    const chart = createChart(containerRef.current, {
      width: containerRef.current.clientWidth,
      height,
      layout: {
        background: { color: '#ffffff' },
        textColor: '#333',
      },
      grid: {
        vertLines: { color: '#e1e1e1' },
        horzLines: { color: '#e1e1e1' },
      },
      rightPriceScale: {
        borderColor: '#ccc',
      },
      timeScale: {
        borderColor: '#ccc',
        tickMarkFormatter: (time: Time) => {
          if (typeof time === 'string') {
            const [, month, day] = time.split('-');
            return `${month}/${day}`;
          } else if (typeof time === 'number') {
            const date = new Date(time * 1000);
            return `${String(date.getMonth() + 1).padStart(2, '0')}/${String(date.getDate()).padStart(2, '0')}`;
          } else if (typeof time === 'object' && 'year' in time) {
            return `${String(time.month).padStart(2, '0')}/${String(time.day).padStart(2, '0')}`;
          }
          return String(time);
        },
      },
      localization: {
        priceFormatter: (price: number) => `${price.toFixed(2)}%`,
      },
    });

    chartRef.current = chart;

    if (benchmark && benchmark.length > 0) {
      const benchmarkSeries = chart.addSeries(LineSeries, {
        color: BENCHMARK_COLOR,
        lineWidth: 2,
        lineStyle: 2,
        title: 'Benchmark',
      });

      const benchmarkData: LineData[] = benchmark.map(point => ({
        time: dateStringToTime(point.date),
        value: point.value,
      }));

      benchmarkSeries.setData(benchmarkData);
    }

    const seriesMap = new Map<string, ISeriesApi<'Line'>>();

    strategies.forEach((strategy, index) => {
      const color = STRATEGY_COLORS[index % STRATEGY_COLORS.length];
      const series = chart.addSeries(LineSeries, {
        color,
        lineWidth: 2,
        title: strategy.name,
      });

      const strategyData: LineData[] = strategy.data.map(point => ({
        time: dateStringToTime(point.date),
        value: point.value,
      }));

      series.setData(strategyData);
      seriesMap.set(strategy.name, series);

      if (!visibleSeries.has(strategy.name)) {
        series.applyOptions({ visible: false });
      }
    });

    chart.timeScale().fitContent();

    const handleResize = () => {
      if (containerRef.current) {
        chart.applyOptions({ width: containerRef.current.clientWidth });
      }
    };

    window.addEventListener('resize', handleResize);

    return () => {
      window.removeEventListener('resize', handleResize);
      chart.remove();
    };
  }, [strategies, benchmark, height, visibleSeries]);

  const toggleSeries = (strategyName: string) => {
    setVisibleSeries(prev => {
      const newSet = new Set(prev);
      if (newSet.has(strategyName)) {
        newSet.delete(strategyName);
      } else {
        newSet.add(strategyName);
      }
      return newSet;
    });
  };

  return (
    <div className="w-full">
      <h3 className="text-lg font-semibold mb-4 text-gray-800">전략 비교</h3>
      
      <div className="flex flex-wrap items-center gap-4 mb-4 text-sm">
        {strategies.map((strategy, index) => {
          const color = STRATEGY_COLORS[index % STRATEGY_COLORS.length];
          const isVisible = visibleSeries.has(strategy.name);
          
          return (
            <button
              key={strategy.name}
              onClick={() => toggleSeries(strategy.name)}
              className={`flex items-center gap-2 px-2 py-1 rounded transition-opacity ${
                isVisible ? 'opacity-100' : 'opacity-40'
              }`}
            >
              <div 
                className="w-8 h-0.5" 
                style={{ backgroundColor: color }}
              ></div>
              <span className="text-gray-700 font-medium">{strategy.name}</span>
              <span className={`text-xs ${strategy.finalReturn >= 0 ? 'text-green-600' : 'text-red-600'}`}>
                ({strategy.finalReturn >= 0 ? '+' : ''}{(strategy.finalReturn * 100).toFixed(2)}%)
              </span>
            </button>
          );
        })}
        
        {benchmark && benchmark.length > 0 && (
          <div className="flex items-center gap-2">
            <div 
              className="w-8 h-0.5 border-t-2 border-dashed" 
              style={{ borderColor: BENCHMARK_COLOR }}
            ></div>
            <span className="text-gray-700">Benchmark</span>
          </div>
        )}
      </div>

      <div ref={containerRef} className="w-full" />
    </div>
  );
}
