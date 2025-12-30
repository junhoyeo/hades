'use client';

import { CandlestickChart, EquityCurveChart } from '@/components/charts';

const sampleOhlcv = [
  { date: 20250901, open: 50000, high: 52000, low: 49000, close: 51000, volume: 1000000 },
  { date: 20250902, open: 51000, high: 53000, low: 50000, close: 52500, volume: 1200000 },
  { date: 20250903, open: 52500, high: 54000, low: 51500, close: 53000, volume: 900000 },
  { date: 20250904, open: 53000, high: 53500, low: 51000, close: 51500, volume: 1100000 },
  { date: 20250905, open: 51500, high: 55000, low: 51000, close: 54500, volume: 1500000 },
];

const sampleTrades = [
  { date: 20250901, type: 'buy' as const, price: 50000, shares: 100 },
  { date: 20250905, type: 'sell' as const, price: 54500, shares: 100 },
];

const sampleEquity = [
  { date: 20250901, value: 100000000 },
  { date: 20250902, value: 102500000 },
  { date: 20250903, value: 103500000 },
  { date: 20250904, value: 101000000 },
  { date: 20250905, value: 109000000 },
];

export default function DemoPage() {
  return (
    <main className="min-h-screen p-8">
      <h1 className="text-3xl font-bold mb-8">Chart Demo</h1>
      
      <div className="space-y-8">
        <section>
          <h2 className="text-xl font-semibold mb-4">Candlestick Chart with Trade Markers</h2>
          <div className="border rounded-lg p-4">
            <CandlestickChart data={sampleOhlcv} trades={sampleTrades} />
          </div>
        </section>
        
        <section>
          <h2 className="text-xl font-semibold mb-4">Equity Curve</h2>
          <div className="border rounded-lg p-4">
            <EquityCurveChart data={sampleEquity} />
          </div>
        </section>
      </div>
    </main>
  );
}
