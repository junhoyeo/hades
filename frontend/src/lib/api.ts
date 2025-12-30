import type { Stock, OhlcvBar, StrategyResult, TradeLog, BacktestConfig, BacktestJob } from './types';

const API_BASE = process.env.NEXT_PUBLIC_API_URL || 'http://localhost:3001';

export async function fetchApi<T>(path: string, options?: RequestInit): Promise<T> {
  const controller = new AbortController();
  const timeoutId = setTimeout(() => controller.abort(), 30000); // 30s timeout

  try {
    const res = await fetch(`${API_BASE}${path}`, {
      ...options,
      headers: {
        'Content-Type': 'application/json',
        ...options?.headers,
      },
      signal: controller.signal,
    });
    clearTimeout(timeoutId);

    if (!res.ok) {
      throw new Error(`API error: ${res.status}`);
    }
    return res.json();
  } catch (error) {
    clearTimeout(timeoutId);
    if (error instanceof Error && error.name === 'AbortError') {
      throw new Error('Request timed out after 30 seconds');
    }
    throw error;
  }
}

export const api = {
  getStocks: () => fetchApi<Stock[]>('/api/stocks'),
  getOhlcv: (symbol: string) => fetchApi<OhlcvBar[]>(`/api/stocks/${symbol}/ohlcv`),
  getMarketIndex: (market: 'kospi' | 'kosdaq') => {
    const symbol = market.toUpperCase();
    return fetchApi<OhlcvBar[]>(`/api/stocks/${symbol}/ohlcv`).catch(() => null);
  },
  getStrategies: (params?: Record<string, string>) => {
    const query = params ? '?' + new URLSearchParams(params).toString() : '';
    return fetchApi<StrategyResult[]>(`/api/strategies${query}`);
  },
  getStrategy: (id: string) => fetchApi<{ result: StrategyResult; trades: TradeLog[] }>(`/api/strategies/${id}`),
  runBacktest: (config: BacktestConfig) => fetchApi<{ job_id: string }>('/api/backtest/run', {
    method: 'POST',
    body: JSON.stringify(config),
  }),
  getBacktestStatus: (id: string) => fetchApi<BacktestJob>(`/api/backtest/status/${id}`),
};
