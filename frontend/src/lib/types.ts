export interface Stock {
  symbol: string;
  name: string;
  market: 'kospi' | 'kosdaq';
}

export interface OhlcvBar {
  date: number;  // YYYYMMDD
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
}

export interface StrategyResult {
  id: string;
  filter_preset: 'conservative' | 'moderate' | 'aggressive';
  rotation: 'weekly' | 'monthly';
  selection: 'momentum' | 'volume_breakout' | 'random';
  entry: 'day1' | 'gap_down';
  market: 'kospi' | 'kosdaq' | 'all';
  total_return: number;
  win_rate: number;
  avg_win: number;
  avg_loss: number;
  best_trade: number;
  worst_trade: number;
  num_trades: number;
  final_value: number;
}

export interface TradeLog {
  period_label: string;
  symbol: string;
  stock_name: string;
  signal: number;
  entry_date: number;
  entry_price: number;
  exit_date: number;
  exit_price: number;
  shares: number;
  return_pct: number;
}

export interface BacktestConfig {
  market: 'all' | 'kospi' | 'kosdaq';
  filter_preset: 'conservative' | 'moderate' | 'aggressive';
  rotation: 'weekly' | 'monthly';
  selection: 'momentum' | 'volume_breakout' | 'random';
  entry: 'day1' | 'gap_down';
}

export interface BacktestJob {
  id: string;
  status: 'pending' | 'running' | 'completed' | 'failed';
  progress: number;
  result?: StrategyResult;
  trades?: TradeLog[];
  error?: string;
}
