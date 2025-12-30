'use client';

import { useEffect, useRef } from 'react';
import { createChart, IChartApi, LineData, Time, LineSeries, LineStyle } from 'lightweight-charts';

interface EquityCurveChartProps {
  data: Array<{
    date: number;
    value: number;
  }>;
  height?: number;
  initialCapital?: number;
}

function dateToTime(yyyymmdd: number): Time {
  const year = Math.floor(yyyymmdd / 10000);
  const month = Math.floor((yyyymmdd % 10000) / 100);
  const day = yyyymmdd % 100;
  return `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}` as Time;
}

export function EquityCurveChart({ data, height = 300, initialCapital = 100_000_000 }: EquityCurveChartProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const chartRef = useRef<IChartApi | null>(null);

  useEffect(() => {
    if (!containerRef.current) return;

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
      },
    });

    chartRef.current = chart;

    const lineSeries = chart.addSeries(LineSeries, {
      color: '#2563eb',
      lineWidth: 2,
    });

    const baselineSeries = chart.addSeries(LineSeries, {
      color: '#9ca3af',
      lineWidth: 1,
      lineStyle: LineStyle.Dashed,
    });

    const lineData: LineData[] = data.map(point => ({
      time: dateToTime(point.date),
      value: point.value,
    }));

    lineSeries.setData(lineData);

    if (data.length > 0) {
      baselineSeries.setData([
        { time: dateToTime(data[0].date), value: initialCapital },
        { time: dateToTime(data[data.length - 1].date), value: initialCapital },
      ]);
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
  }, [data, height, initialCapital]);

  return <div ref={containerRef} className="w-full" />;
}
