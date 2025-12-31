'use client';

import { BarChart, Bar, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer, Cell } from 'recharts';

export interface ReturnsDistributionProps {
  returns: number[];  // Array of decimal returns, e.g., 0.05 = 5%
  title?: string;
  height?: number;
}

interface BinData {
  binLabel: string;
  count: number;
  binStart: number;
  binEnd: number;
  binMid: number;
}

interface Stats {
  mean: number;
  stdDev: number;
  skewness: number;
}

function calculateStats(returns: number[]): Stats {
  if (returns.length === 0) {
    return { mean: 0, stdDev: 0, skewness: 0 };
  }

  const mean = returns.reduce((a, b) => a + b, 0) / returns.length;
  const variance = returns.reduce((a, b) => a + (b - mean) ** 2, 0) / returns.length;
  const stdDev = Math.sqrt(variance);
  
  let skewness = 0;
  if (stdDev > 0) {
    skewness = returns.reduce((a, b) => a + ((b - mean) / stdDev) ** 3, 0) / returns.length;
  }

  return { mean, stdDev, skewness };
}

function createHistogramBins(returns: number[], numBins: number = 15): BinData[] {
  if (returns.length === 0) return [];

  const min = Math.min(...returns);
  const max = Math.max(...returns);
  const binWidth = (max - min) / numBins;

  const bins: BinData[] = [];
  for (let i = 0; i < numBins; i++) {
    const binStart = min + i * binWidth;
    const binEnd = binStart + binWidth;
    const binMid = (binStart + binEnd) / 2;
    
    bins.push({
      binLabel: `${(binMid * 100).toFixed(1)}%`,
      count: 0,
      binStart,
      binEnd,
      binMid,
    });
  }

  returns.forEach(ret => {
    const binIndex = Math.min(
      Math.floor((ret - min) / binWidth),
      numBins - 1
    );
    if (binIndex >= 0 && binIndex < numBins) {
      bins[binIndex].count++;
    }
  });

  return bins;
}

export function ReturnsDistribution({ 
  returns, 
  title = '수익률 분포', 
  height = 400 
}: ReturnsDistributionProps) {
  if (!returns || returns.length === 0) {
    return (
      <div className="w-full p-8 text-center text-gray-500">
        No return data available
      </div>
    );
  }

  const stats = calculateStats(returns);
  const bins = createHistogramBins(returns);

  return (
    <div className="w-full">
      <h3 className="text-lg font-semibold mb-4 text-gray-800">{title}</h3>
      
      <div className="flex items-center gap-6 mb-6 text-sm">
        <div className="flex flex-col gap-1">
          <span className="text-gray-500">평균 (Mean)</span>
          <span className={`font-semibold ${stats.mean >= 0 ? 'text-green-600' : 'text-red-600'}`}>
            {(stats.mean * 100).toFixed(2)}%
          </span>
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-gray-500">표준편차 (Std Dev)</span>
          <span className="font-semibold text-gray-700">
            {(stats.stdDev * 100).toFixed(2)}%
          </span>
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-gray-500">왜도 (Skewness)</span>
          <span className="font-semibold text-gray-700">
            {stats.skewness.toFixed(3)}
          </span>
        </div>
      </div>

      <ResponsiveContainer width="100%" height={height}>
        <BarChart
          data={bins}
          margin={{ top: 20, right: 30, left: 20, bottom: 60 }}
        >
          <CartesianGrid strokeDasharray="3 3" stroke="#e1e1e1" />
          <XAxis 
            dataKey="binLabel" 
            angle={-45}
            textAnchor="end"
            height={80}
            tick={{ fontSize: 12, fill: '#666' }}
          />
          <YAxis 
            label={{ value: '빈도 (Frequency)', angle: -90, position: 'insideLeft', style: { fill: '#666' } }}
            tick={{ fontSize: 12, fill: '#666' }}
          />
          <Tooltip 
            content={({ active, payload }) => {
              if (active && payload && payload.length) {
                const data = payload[0].payload as BinData;
                return (
                  <div className="bg-white border border-gray-300 rounded-lg px-3 py-2 shadow-lg">
                    <p className="text-sm font-medium text-gray-800">
                      {(data.binStart * 100).toFixed(2)}% ~ {(data.binEnd * 100).toFixed(2)}%
                    </p>
                    <p className="text-sm text-gray-600">
                      빈도: {data.count}회
                    </p>
                  </div>
                );
              }
              return null;
            }}
          />
          <Bar dataKey="count" radius={[4, 4, 0, 0]}>
            {bins.map((entry, index) => (
              <Cell 
                key={`cell-${index}`} 
                fill={entry.binMid >= 0 ? '#3b82f6' : '#ef4444'} 
              />
            ))}
          </Bar>
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}
