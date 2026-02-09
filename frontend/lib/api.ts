const API_BASE = process.env.NEXT_PUBLIC_API_URL || 'http://localhost:3001';

export interface StockInfo {
  symbol: string;
  name: string;
  market: string;
}

export interface OhlcvBar {
  date: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
}

export interface StrategyResult {
  id: string;
  filter_preset: string;
  rotation: string;
  selection: string;
  entry: string;
  market: string;
  total_return: number;
  final_value?: number;
  num_trades: number;
  win_rate: number;
  avg_win: number;
  avg_loss: number;
  best_trade: number;
  worst_trade: number;
}

export interface TradeLog {
  period_label?: string;
  symbol: string;
  stock_name?: string;
  signal?: number;
  entry_date: number;
  entry_price: number;
  exit_date: number;
  exit_price: number;
  shares: number;
  return_pct: number;
}

export interface StrategyDetail {
  result: StrategyResult;
  trades: TradeLog[];
}

export interface BacktestRequest {
  market: string;
  filter_preset: string;
  rotation: string;
  selection: string;
  entry: string;
}

export async function getStocks(): Promise<StockInfo[]> {
  const res = await fetch(`${API_BASE}/api/stocks`);
  if (!res.ok) throw new Error('Failed to fetch stocks');
  return res.json();
}

export async function getOhlcv(symbol: string, startDate?: number, endDate?: number): Promise<OhlcvBar[]> {
  const params = new URLSearchParams();
  if (startDate) params.set('start_date', startDate.toString());
  if (endDate) params.set('end_date', endDate.toString());
  
  const url = `${API_BASE}/api/stocks/${symbol}/ohlcv${params.toString() ? '?' + params : ''}`;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`Failed to fetch OHLCV for ${symbol}`);
  return res.json();
}

export async function getStrategies(): Promise<StrategyResult[]> {
  const res = await fetch(`${API_BASE}/api/strategies`);
  if (!res.ok) throw new Error('Failed to fetch strategies');
  return res.json();
}

export async function getStrategy(id: string): Promise<StrategyDetail> {
  const res = await fetch(`${API_BASE}/api/strategies/${id}`);
  if (!res.ok) throw new Error(`Failed to fetch strategy ${id}`);
  return res.json();
}

export async function runBacktest(config: BacktestRequest): Promise<{ job_id: string }> {
  const res = await fetch(`${API_BASE}/api/backtest/run`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(config),
  });
  if (!res.ok) throw new Error('Failed to start backtest');
  return res.json();
}

export async function getHealth(): Promise<{ status: string; version: string; stock_count: number }> {
  const res = await fetch(`${API_BASE}/api/health`);
  if (!res.ok) throw new Error('Failed to fetch health');
  return res.json();
}

export function formatDate(date: number): string {
  const str = date.toString();
  return `${str.slice(0, 4)}-${str.slice(4, 6)}-${str.slice(6, 8)}`;
}

export function formatKRW(value: number): string {
  if (value >= 1_000_000_000_000) return `₩${(value / 1_000_000_000_000).toFixed(1)}조`;
  if (value >= 100_000_000) return `₩${(value / 100_000_000).toFixed(1)}억`;
  if (value >= 10_000) return `₩${(value / 10_000).toFixed(0)}만`;
  return `₩${value.toLocaleString()}`;
}

export function formatPercent(value: number): string {
  return `${value >= 0 ? '+' : ''}${(value * 100).toFixed(2)}%`;
}
