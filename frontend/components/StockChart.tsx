'use client';

import {
  AreaChart,
  Area,
  XAxis,
  YAxis,
  Tooltip,
  ResponsiveContainer,
} from 'recharts';
import { OhlcvBar, formatDate, formatKRW } from '@/lib/api';

interface StockChartProps {
  data: OhlcvBar[];
  loading?: boolean;
}

export function StockChart({ data, loading }: StockChartProps) {
  if (loading) {
    return (
      <div className="bg-zinc-900 border border-zinc-800 rounded-xl p-6 h-[400px] animate-pulse">
        <div className="h-full bg-zinc-800 rounded" />
      </div>
    );
  }

  if (!data || data.length === 0) {
    return (
      <div className="bg-zinc-900 border border-zinc-800 rounded-xl p-6 h-[400px] flex items-center justify-center">
        <p className="text-zinc-500">No chart data available</p>
      </div>
    );
  }

  const chartData = data.map((bar) => ({
    date: formatDate(bar.date),
    close: bar.close,
    volume: bar.volume,
  }));

  const minPrice = Math.min(...data.map((d) => d.low)) * 0.98;
  const maxPrice = Math.max(...data.map((d) => d.high)) * 1.02;

  const isPositive = data[data.length - 1].close >= data[0].close;
  const gradientColor = isPositive ? '#10b981' : '#ef4444';

  return (
    <div className="bg-zinc-900 border border-zinc-800 rounded-xl p-6">
      <h3 className="text-sm font-medium text-zinc-400 mb-4">Price Chart</h3>
      <div className="h-[350px]">
        <ResponsiveContainer width="100%" height="100%">
          <AreaChart data={chartData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
            <defs>
              <linearGradient id="colorPrice" x1="0" y1="0" x2="0" y2="1">
                <stop offset="5%" stopColor={gradientColor} stopOpacity={0.3} />
                <stop offset="95%" stopColor={gradientColor} stopOpacity={0} />
              </linearGradient>
            </defs>
            <XAxis
              dataKey="date"
              axisLine={false}
              tickLine={false}
              tick={{ fill: '#71717a', fontSize: 12 }}
              tickFormatter={(value) => value.slice(5)}
              interval="preserveStartEnd"
            />
            <YAxis
              domain={[minPrice, maxPrice]}
              axisLine={false}
              tickLine={false}
              tick={{ fill: '#71717a', fontSize: 12 }}
              tickFormatter={(value) => formatKRW(value)}
              width={70}
            />
            <Tooltip
              contentStyle={{
                backgroundColor: '#18181b',
                border: '1px solid #27272a',
                borderRadius: '8px',
                padding: '8px 12px',
              }}
              labelStyle={{ color: '#a1a1aa', marginBottom: '4px' }}
              formatter={(value) => [formatKRW(value as number), 'Price']}
            />
            <Area
              type="monotone"
              dataKey="close"
              stroke={gradientColor}
              strokeWidth={2}
              fill="url(#colorPrice)"
            />
          </AreaChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
}
