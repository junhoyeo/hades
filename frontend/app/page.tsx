'use client';

import { useState, useEffect, useCallback } from 'react';
import { getStocks, getOhlcv, getHealth, StockInfo, OhlcvBar } from '@/lib/api';
import { PriceCard } from '@/components/PriceCard';
import { StockChart } from '@/components/StockChart';

export default function Dashboard() {
  const [stocks, setStocks] = useState<StockInfo[]>([]);
  const [selectedSymbol, setSelectedSymbol] = useState<string>('222800');
  const [searchQuery, setSearchQuery] = useState('');
  const [ohlcvData, setOhlcvData] = useState<OhlcvBar[]>([]);
  const [loading, setLoading] = useState(true);
  const [chartLoading, setChartLoading] = useState(false);
  const [serverStatus, setServerStatus] = useState<'connected' | 'disconnected' | 'checking'>('checking');
  const [stockCount, setStockCount] = useState(0);

  const selectedStock = stocks.find(s => s.symbol === selectedSymbol);

  useEffect(() => {
    async function checkHealth() {
      try {
        const health = await getHealth();
        setServerStatus('connected');
        setStockCount(health.stock_count);
      } catch {
        setServerStatus('disconnected');
      }
    }
    checkHealth();
  }, []);

  useEffect(() => {
    async function loadStocks() {
      try {
        const data = await getStocks();
        setStocks(data);
      } catch (error) {
        console.error('Failed to load stocks:', error);
      } finally {
        setLoading(false);
      }
    }
    if (serverStatus === 'connected') {
      loadStocks();
    }
  }, [serverStatus]);

  const loadOhlcv = useCallback(async (symbol: string) => {
    setChartLoading(true);
    try {
      const data = await getOhlcv(symbol);
      setOhlcvData(data);
    } catch (error) {
      console.error('Failed to load OHLCV:', error);
      setOhlcvData([]);
    } finally {
      setChartLoading(false);
    }
  }, []);

  useEffect(() => {
    if (selectedSymbol && serverStatus === 'connected') {
      loadOhlcv(selectedSymbol);
    }
  }, [selectedSymbol, serverStatus, loadOhlcv]);

  const filteredStocks = stocks.filter(
    (s) =>
      s.symbol.includes(searchQuery) ||
      s.name?.toLowerCase().includes(searchQuery.toLowerCase())
  );

  if (serverStatus === 'checking') {
    return (
      <div className="flex flex-col items-center justify-center min-h-[60vh] gap-4">
        <div className="w-8 h-8 border-2 border-zinc-700 border-t-emerald-500 rounded-full animate-spin" />
        <p className="text-zinc-500">Connecting to server...</p>
      </div>
    );
  }

  if (serverStatus === 'disconnected') {
    return (
      <div className="flex flex-col items-center justify-center min-h-[60vh] gap-4">
        <div className="w-16 h-16 rounded-full bg-red-500/10 flex items-center justify-center">
          <svg className="w-8 h-8 text-red-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
          </svg>
        </div>
        <h2 className="text-xl font-semibold">Server Disconnected</h2>
        <p className="text-zinc-500 text-center max-w-md">
          Unable to connect to the Hades backend server.<br />
          Make sure the server is running on port 3001.
        </p>
        <code className="bg-zinc-900 border border-zinc-800 rounded-lg px-4 py-2 text-sm font-mono text-zinc-400">
          cargo run -p krx-server
        </code>
      </div>
    );
  }

  return (
    <div className="space-y-8">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold">Dashboard</h1>
          <p className="text-zinc-500 mt-1">
            Korean stock data and backtesting
          </p>
        </div>
        <div className="flex items-center gap-2 text-sm">
          <span className="w-2 h-2 rounded-full bg-emerald-500" />
          <span className="text-zinc-400">
            {stockCount} stocks available
          </span>
        </div>
      </div>

      {/* Search */}
      <div className="relative">
        <input
          type="text"
          placeholder="Search by symbol or name..."
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          className="w-full bg-zinc-900 border border-zinc-800 rounded-xl px-4 py-3 text-zinc-50 placeholder:text-zinc-600 focus:outline-none focus:ring-2 focus:ring-emerald-500/50 focus:border-emerald-500"
        />
        {searchQuery && filteredStocks.length > 0 && (
          <div className="absolute top-full left-0 right-0 mt-2 bg-zinc-900 border border-zinc-800 rounded-xl overflow-hidden shadow-xl z-10 max-h-64 overflow-y-auto">
            {filteredStocks.slice(0, 10).map((stock) => (
              <button
                key={stock.symbol}
                onClick={() => {
                  setSelectedSymbol(stock.symbol);
                  setSearchQuery('');
                }}
                className="w-full px-4 py-3 text-left hover:bg-zinc-800 transition-colors flex items-center justify-between"
              >
                <div>
                  <span className="font-medium">{stock.name || stock.symbol}</span>
                  <span className="text-zinc-500 ml-2">{stock.symbol}</span>
                </div>
                <span className="text-xs text-zinc-600">{stock.market}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Quick Select */}
      <div className="flex flex-wrap gap-2">
        {['222800', '005930', '000660', '035720', '035420'].map((symbol) => {
          const stock = stocks.find(s => s.symbol === symbol);
          return (
            <button
              key={symbol}
              onClick={() => setSelectedSymbol(symbol)}
              className={`px-4 py-2 rounded-lg text-sm font-medium transition-colors ${
                selectedSymbol === symbol
                  ? 'bg-emerald-500 text-white'
                  : 'bg-zinc-900 border border-zinc-800 text-zinc-400 hover:text-zinc-50 hover:border-zinc-700'
              }`}
            >
              {stock?.name || symbol}
            </button>
          );
        })}
      </div>

      {/* Price Card & Chart */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <PriceCard
          symbol={selectedSymbol}
          name={selectedStock?.name}
          market={selectedStock?.market}
          data={ohlcvData}
          loading={chartLoading}
        />
        <StockChart data={ohlcvData} loading={chartLoading} />
      </div>

      {/* Recent Data Table */}
      {ohlcvData.length > 0 && (
        <div className="bg-zinc-900 border border-zinc-800 rounded-xl overflow-hidden">
          <div className="px-6 py-4 border-b border-zinc-800">
            <h3 className="text-sm font-medium text-zinc-400">Recent OHLCV Data</h3>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="text-zinc-500 text-left">
                  <th className="px-6 py-3 font-medium">Date</th>
                  <th className="px-6 py-3 font-medium text-right">Open</th>
                  <th className="px-6 py-3 font-medium text-right">High</th>
                  <th className="px-6 py-3 font-medium text-right">Low</th>
                  <th className="px-6 py-3 font-medium text-right">Close</th>
                  <th className="px-6 py-3 font-medium text-right">Volume</th>
                </tr>
              </thead>
              <tbody>
                {ohlcvData.slice(-10).reverse().map((bar, i) => (
                  <tr key={i} className="border-t border-zinc-800/50 hover:bg-zinc-800/30">
                    <td className="px-6 py-3 font-mono text-zinc-400">
                      {bar.date.toString().replace(/(\d{4})(\d{2})(\d{2})/, '$1-$2-$3')}
                    </td>
                    <td className="px-6 py-3 text-right font-mono">{bar.open.toLocaleString()}</td>
                    <td className="px-6 py-3 text-right font-mono text-emerald-400">{bar.high.toLocaleString()}</td>
                    <td className="px-6 py-3 text-right font-mono text-red-400">{bar.low.toLocaleString()}</td>
                    <td className="px-6 py-3 text-right font-mono font-medium">{bar.close.toLocaleString()}</td>
                    <td className="px-6 py-3 text-right font-mono text-zinc-500">{bar.volume.toLocaleString()}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
