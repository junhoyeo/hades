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
  selection: 'momentum' | 'volume_breakout' | 'foreign_flow' | 'random';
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
  // Advanced configuration (optional for backwards compatibility)
  custom_filter?: CustomFilterConfig;
  selection_config?: SelectionConfig;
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

export interface CustomFilterConfig {
  market_cap_top_n?: number;
  min_avg_trading_value?: number;     // 억원 단위 (100M KRW)
  min_listing_months?: number;
}

export type FilterPresetType = 'conservative' | 'moderate' | 'aggressive' | 'custom';

export const FILTER_PRESETS: Record<FilterPresetType, CustomFilterConfig> = {
  conservative: { market_cap_top_n: 500, min_avg_trading_value: 10, min_listing_months: 13 },
  moderate: { market_cap_top_n: 1000, min_avg_trading_value: 5, min_listing_months: 6 },
  aggressive: { min_avg_trading_value: 1, min_listing_months: 3 },
  custom: {},
};

export interface ForeignFlowParams {
  lookback_days: number;
  metric: 'net_buy_volume' | 'net_buy_value' | 'consecutive_buy_days';
  top_n: number;
}

export interface EnsembleMethod {
  method: 'momentum' | 'volume_breakout' | 'foreign_flow' | 'random';
  weight: number;
  params?: ForeignFlowParams;
}

export interface SelectionConfig {
  type: 'single' | 'ensemble';
  method?: 'momentum' | 'volume_breakout' | 'foreign_flow' | 'random';
  methods?: EnsembleMethod[];
}

export interface BacktestConfig {
  market: 'all' | 'kospi' | 'kosdaq';
  filter_preset: 'conservative' | 'moderate' | 'aggressive';
  rotation: 'weekly' | 'monthly';
  selection: 'momentum' | 'volume_breakout' | 'foreign_flow' | 'random';
  entry: 'day1' | 'gap_down';
  custom_filter?: CustomFilterConfig;
  selection_config?: SelectionConfig;
}

export interface BacktestJob {
  id: string;
  status: 'pending' | 'running' | 'completed' | 'failed';
  progress: number;
  result?: StrategyResult;
  trades?: TradeLog[];
  error?: string;
}
