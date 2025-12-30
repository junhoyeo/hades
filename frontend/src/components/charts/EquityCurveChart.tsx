'use client';

import { useEffect, useRef } from 'react';
import { createChart, IChartApi, LineData, Time, LineSeries, TickMarkType } from 'lightweight-charts';

export interface PercentReturnData {
  date: number;
  strategyReturn: number;
  benchmarkReturn?: number;
}

interface EquityCurveChartProps {
  data: PercentReturnData[];
  height?: number;
  benchmarkLabel?: string;
}

function dateToTime(yyyymmdd: number): Time {
  const year = Math.floor(yyyymmdd / 10000);
  const month = Math.floor((yyyymmdd % 10000) / 100);
  const day = yyyymmdd % 100;
  return `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}` as Time;
}

export function EquityCurveChart({ data, height = 300, benchmarkLabel = 'Market' }: EquityCurveChartProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const chartRef = useRef<IChartApi | null>(null);

  useEffect(() => {
    if (!containerRef.current || data.length === 0) return;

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
            // String format: "YYYY-MM-DD"
            const [, month, day] = time.split('-');
            return `${month}/${day}`;
          } else if (typeof time === 'number') {
            // UTCTimestamp: seconds since epoch
            const date = new Date(time * 1000);
            return `${String(date.getMonth() + 1).padStart(2, '0')}/${String(date.getDate()).padStart(2, '0')}`;
          } else if (typeof time === 'object' && 'year' in time) {
            // BusinessDay object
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

    const strategySeries = chart.addSeries(LineSeries, {
      color: '#2563eb',
      lineWidth: 2,
      title: 'Strategy',
    });

    const hasBenchmark = data.some(d => d.benchmarkReturn !== undefined);
    let benchmarkSeries;

    if (hasBenchmark) {
      benchmarkSeries = chart.addSeries(LineSeries, {
        color: '#9ca3af',
        lineWidth: 2,
        title: benchmarkLabel,
      });
    }

    const strategyData: LineData[] = data.map(point => ({
      time: dateToTime(point.date),
      value: point.strategyReturn,
    }));

    strategySeries.setData(strategyData);

    if (hasBenchmark && benchmarkSeries) {
      const benchmarkData: LineData[] = data
        .filter(d => d.benchmarkReturn !== undefined)
        .map(point => ({
          time: dateToTime(point.date),
          value: point.benchmarkReturn!,
        }));

      benchmarkSeries.setData(benchmarkData);
    }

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
  }, [data, height, benchmarkLabel]);

  return (
    <div className="w-full">
      <div className="flex items-center gap-6 mb-4 text-sm">
        <div className="flex items-center gap-2">
          <div className="w-8 h-0.5 bg-blue-600"></div>
          <span className="text-gray-700">Strategy</span>
        </div>
        {data.some(d => d.benchmarkReturn !== undefined) && (
          <div className="flex items-center gap-2">
            <div className="w-8 h-0.5 bg-gray-400"></div>
            <span className="text-gray-700">{benchmarkLabel}</span>
          </div>
        )}
      </div>
      <div ref={containerRef} className="w-full" />
    </div>
  );
}
