'use client';

import { useState, useEffect } from 'react';
import Link from 'next/link';
import {
  getStrategies,
  getStrategy,
  runBacktest,
  StrategyResult,
  StrategyDetail,
  formatPercent,
  formatDate,
} from '@/lib/api';

const MARKETS = ['kospi', 'kosdaq', 'all'] as const;
const FILTER_PRESETS = ['conservative', 'moderate', 'aggressive'] as const;
const ROTATIONS = ['weekly', 'monthly'] as const;
const SELECTIONS = ['momentum', 'volume_breakout', 'mean_reversion', 'relative_strength', 'low_volatility'] as const;
const ENTRIES = ['day1', 'gapdown'] as const;

export default function BacktestPage() {
  const [strategies, setStrategies] = useState<StrategyResult[]>([]);
  const [selectedStrategy, setSelectedStrategy] = useState<StrategyDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [detailLoading, setDetailLoading] = useState(false);
  const [running, setRunning] = useState(false);

  const [config, setConfig] = useState({
    market: 'kospi' as (typeof MARKETS)[number],
    filter_preset: 'moderate' as (typeof FILTER_PRESETS)[number],
    rotation: 'monthly' as (typeof ROTATIONS)[number],
    selection: 'momentum' as (typeof SELECTIONS)[number],
    entry: 'day1' as (typeof ENTRIES)[number],
  });

  useEffect(() => {
    async function loadStrategies() {
      try {
        const data = await getStrategies();
        setStrategies(data);
      } catch (error) {
        console.error('Failed to load strategies:', error);
      } finally {
        setLoading(false);
      }
    }
    loadStrategies();
  }, []);

  async function handleRunBacktest() {
    setRunning(true);
    try {
      const result = await runBacktest(config);
      console.log('Backtest started:', result.job_id);
      setTimeout(async () => {
        const data = await getStrategies();
        setStrategies(data);
        setRunning(false);
      }, 2000);
    } catch (error) {
      console.error('Failed to run backtest:', error);
      setRunning(false);
    }
  }

  async function handleSelectStrategy(id: string) {
    setDetailLoading(true);
    try {
      const detail = await getStrategy(id);
      setSelectedStrategy(detail);
    } catch (error) {
      console.error('Failed to load strategy:', error);
    } finally {
      setDetailLoading(false);
    }
  }

  return (
    <div className="space-y-8">
      <div>
        <h1 className="text-2xl font-bold">Backtest</h1>
        <p className="text-zinc-500 mt-1">
          Run and analyze cross-sectional momentum backtests
        </p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <div className="lg:col-span-1 space-y-6">
          <div className="bg-zinc-900 border border-zinc-800 rounded-xl p-6">
            <h2 className="text-sm font-medium text-zinc-400 mb-4">Configuration</h2>
            
            <div className="space-y-4">
              <div>
                <label className="block text-xs text-zinc-500 mb-2">Market</label>
                <select
                  value={config.market}
                  onChange={(e) => setConfig({ ...config, market: e.target.value as typeof config.market })}
                  className="w-full bg-zinc-800 border border-zinc-700 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-emerald-500/50"
                >
                  {MARKETS.map((m) => (
                    <option key={m} value={m}>{m.toUpperCase()}</option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-xs text-zinc-500 mb-2">Selection Strategy</label>
                <select
                  value={config.selection}
                  onChange={(e) => setConfig({ ...config, selection: e.target.value as typeof config.selection })}
                  className="w-full bg-zinc-800 border border-zinc-700 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-emerald-500/50"
                >
                  {SELECTIONS.map((s) => (
                    <option key={s} value={s}>{s.replace('_', ' ')}</option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-xs text-zinc-500 mb-2">Filter Preset</label>
                <select
                  value={config.filter_preset}
                  onChange={(e) => setConfig({ ...config, filter_preset: e.target.value as typeof config.filter_preset })}
                  className="w-full bg-zinc-800 border border-zinc-700 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-emerald-500/50"
                >
                  {FILTER_PRESETS.map((f) => (
                    <option key={f} value={f}>{f.charAt(0).toUpperCase() + f.slice(1)}</option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-xs text-zinc-500 mb-2">Rotation</label>
                <select
                  value={config.rotation}
                  onChange={(e) => setConfig({ ...config, rotation: e.target.value as typeof config.rotation })}
                  className="w-full bg-zinc-800 border border-zinc-700 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-emerald-500/50"
                >
                  {ROTATIONS.map((r) => (
                    <option key={r} value={r}>{r.charAt(0).toUpperCase() + r.slice(1)}</option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-xs text-zinc-500 mb-2">Entry</label>
                <select
                  value={config.entry}
                  onChange={(e) => setConfig({ ...config, entry: e.target.value as typeof config.entry })}
                  className="w-full bg-zinc-800 border border-zinc-700 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-emerald-500/50"
                >
                  {ENTRIES.map((e) => (
                    <option key={e} value={e}>{e === 'day1' ? 'Day 1 Open' : 'Gap Down'}</option>
                  ))}
                </select>
              </div>

              <button
                onClick={handleRunBacktest}
                disabled={running}
                className="w-full bg-emerald-500 hover:bg-emerald-600 disabled:bg-zinc-700 disabled:text-zinc-500 text-white font-medium py-2 rounded-lg transition-colors"
              >
                {running ? 'Running...' : 'Run Backtest'}
              </button>
            </div>
          </div>
        </div>

        <div className="lg:col-span-2 space-y-6">
          <div className="bg-zinc-900 border border-zinc-800 rounded-xl overflow-hidden">
            <div className="px-6 py-4 border-b border-zinc-800 flex items-center justify-between">
              <h2 className="text-sm font-medium text-zinc-400">Results</h2>
              <span className="text-xs text-zinc-600">{strategies.length} strategies</span>
            </div>
            
            {loading ? (
              <div className="p-6 text-center text-zinc-500">Loading...</div>
            ) : strategies.length === 0 ? (
              <div className="p-6 text-center text-zinc-500">
                No backtest results yet. Run your first backtest!
              </div>
            ) : (
              <div className="divide-y divide-zinc-800/50">
                {strategies.map((strategy) => (
                  <button
                    key={strategy.id}
                    onClick={() => handleSelectStrategy(strategy.id)}
                    className="w-full px-6 py-4 text-left hover:bg-zinc-800/30 transition-colors flex items-center justify-between"
                  >
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="font-medium">{strategy.selection}</span>
                        <span className="text-xs bg-zinc-800 px-2 py-0.5 rounded text-zinc-400">
                          {strategy.market}
                        </span>
                        <span className="text-xs bg-zinc-800 px-2 py-0.5 rounded text-zinc-400">
                          {strategy.rotation}
                        </span>
                      </div>
                      <div className="text-sm text-zinc-500 mt-1">
                        {strategy.filter_preset} · {strategy.entry}
                      </div>
                    </div>
                    <div className="text-right">
                      <div className={`font-mono font-medium ${
                        strategy.total_return >= 0 ? 'text-emerald-400' : 'text-red-400'
                      }`}>
                        {formatPercent(strategy.total_return)}
                      </div>
                      <div className="text-xs text-zinc-500">
                        {strategy.num_trades} trades · {(strategy.win_rate * 100).toFixed(1)}% win
                      </div>
                    </div>
                  </button>
                ))}
              </div>
            )}
          </div>

          {selectedStrategy && (
            <div className="bg-zinc-900 border border-zinc-800 rounded-xl overflow-hidden">
              <div className="px-6 py-4 border-b border-zinc-800">
                <h2 className="text-sm font-medium text-zinc-400">Strategy Details</h2>
              </div>
              
              {detailLoading ? (
                <div className="p-6 text-center text-zinc-500">Loading...</div>
              ) : (
                <>
                  <div className="px-6 py-4 grid grid-cols-4 gap-4 border-b border-zinc-800/50">
                    <div>
                      <p className="text-xs text-zinc-500">Total Return</p>
                      <p className={`text-lg font-bold ${
                        selectedStrategy.result.total_return >= 0 ? 'text-emerald-400' : 'text-red-400'
                      }`}>
                        {formatPercent(selectedStrategy.result.total_return)}
                      </p>
                    </div>
                    <div>
                      <p className="text-xs text-zinc-500">Win Rate</p>
                      <p className="text-lg font-bold">
                        {(selectedStrategy.result.win_rate * 100).toFixed(1)}%
                      </p>
                    </div>
                    <div>
                      <p className="text-xs text-zinc-500">Best Trade</p>
                      <p className="text-lg font-bold text-emerald-400">
                        {formatPercent(selectedStrategy.result.best_trade)}
                      </p>
                    </div>
                    <div>
                      <p className="text-xs text-zinc-500">Worst Trade</p>
                      <p className="text-lg font-bold text-red-400">
                        {formatPercent(selectedStrategy.result.worst_trade)}
                      </p>
                    </div>
                  </div>

                  <div className="px-6 py-4">
                    <h3 className="text-xs text-zinc-500 mb-3">Recent Trades</h3>
                    <div className="space-y-2 max-h-64 overflow-y-auto">
                      {selectedStrategy.trades.slice(0, 20).map((trade, i) => (
                        <div key={i} className="flex items-center justify-between text-sm py-2 border-b border-zinc-800/30 last:border-0">
                          <div className="flex items-center gap-3">
                            <Link
                              href={`/?symbol=${trade.symbol}`}
                              className="font-medium hover:text-emerald-400 transition-colors"
                            >
                              {trade.stock_name || trade.symbol}
                            </Link>
                            <span className="text-zinc-500 text-xs">
                              {formatDate(trade.entry_date)} → {formatDate(trade.exit_date)}
                            </span>
                          </div>
                          <div className={`font-mono ${
                            trade.return_pct >= 0 ? 'text-emerald-400' : 'text-red-400'
                          }`}>
                            {formatPercent(trade.return_pct)}
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                </>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
