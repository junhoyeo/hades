'use client';

import { useEffect, useRef } from 'react';
import { createChart, IChartApi, LineData, Time, AreaSeries } from 'lightweight-charts';

export interface DrawdownData {
  date: string;
  drawdown: number;
}

interface DrawdownChartProps {
  data: DrawdownData[];
  height?: number;
}

function dateStringToTime(dateStr: string): Time {
  return dateStr as Time;
}

export function DrawdownChart({ data, height = 300 }: DrawdownChartProps) {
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
        priceFormatter: (price: number) => `${(price * 100).toFixed(2)}%`,
      },
    });

    chartRef.current = chart;

    const drawdownSeries = chart.addSeries(AreaSeries, {
      lineColor: '#ef4444',
      topColor: 'rgba(239, 68, 68, 0.3)',
      bottomColor: 'rgba(239, 68, 68, 0.05)',
      lineWidth: 2,
      title: '드로다운',
    });

    const chartData: LineData[] = data.map(point => ({
      time: dateStringToTime(point.date),
      value: point.drawdown,
    }));

    drawdownSeries.setData(chartData);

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
  }, [data, height]);

  const maxDrawdown = data.length > 0 ? Math.min(...data.map(d => d.drawdown)) : 0;

  return (
    <div className="w-full">
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-2">
          <div className="w-8 h-0.5 bg-red-500"></div>
          <span className="text-gray-700 font-medium">드로다운</span>
        </div>
        <div className="text-sm">
          <span className="text-gray-500">최대 낙폭:</span>
          <span className="ml-2 font-semibold text-red-600">
            {(maxDrawdown * 100).toFixed(2)}%
          </span>
        </div>
      </div>
      <div ref={containerRef} className="w-full" />
    </div>
  );
}
