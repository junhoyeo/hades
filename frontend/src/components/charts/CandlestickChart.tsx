'use client';

import { useEffect, useRef } from 'react';
import { createChart, IChartApi, CandlestickData, Time, CandlestickSeries, createSeriesMarkers } from 'lightweight-charts';

interface Trade {
  date: number;
  type: 'buy' | 'sell';
  price: number;
  shares: number;
}

interface CandlestickChartProps {
  data: Array<{
    date: number;
    open: number;
    high: number;
    low: number;
    close: number;
    volume: number;
  }>;
  trades?: Trade[];
  height?: number;
}

function dateToTime(yyyymmdd: number): Time {
  const year = Math.floor(yyyymmdd / 10000);
  const month = Math.floor((yyyymmdd % 10000) / 100);
  const day = yyyymmdd % 100;
  return `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}` as Time;
}

export function CandlestickChart({ data, trades = [], height = 400 }: CandlestickChartProps) {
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
      crosshair: {
        mode: 0,
      },
      rightPriceScale: {
        borderColor: '#ccc',
      },
      timeScale: {
        borderColor: '#ccc',
        timeVisible: true,
      },
    });

    chartRef.current = chart;

    const candleSeries = chart.addSeries(CandlestickSeries, {
      upColor: '#22c55e',
      downColor: '#ef4444',
      borderUpColor: '#22c55e',
      borderDownColor: '#ef4444',
      wickUpColor: '#22c55e',
      wickDownColor: '#ef4444',
    });

    const chartData: CandlestickData[] = data.map(bar => ({
      time: dateToTime(bar.date),
      open: bar.open,
      high: bar.high,
      low: bar.low,
      close: bar.close,
    }));

    candleSeries.setData(chartData);

    if (trades.length > 0) {
      const markers = trades.map(trade => ({
        time: dateToTime(trade.date),
        position: trade.type === 'buy' ? 'belowBar' as const : 'aboveBar' as const,
        color: trade.type === 'buy' ? '#22c55e' : '#ef4444',
        shape: trade.type === 'buy' ? 'arrowUp' as const : 'arrowDown' as const,
        text: `${trade.type.toUpperCase()} ${trade.shares}@${trade.price.toLocaleString()}`,
      }));
      createSeriesMarkers(candleSeries, markers);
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
  }, [data, trades, height]);

  return <div ref={containerRef} className="w-full" />;
}
