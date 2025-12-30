'use client';

import { useEffect, useState } from 'react';
import { api } from '@/lib/api';
import type { OhlcvBar } from '@/lib/types';

export interface BenchmarkData {
  date: number;
  cumulativeReturn: number;
}

interface UseMarketBenchmarkResult {
  data: BenchmarkData[] | null;
  isLoading: boolean;
  error: Error | null;
}

export function useMarketBenchmark(
  market: 'kospi' | 'kosdaq' | 'all',
  startDate: number,
  endDate: number
): UseMarketBenchmarkResult {
  const [data, setData] = useState<BenchmarkData[] | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<Error | null>(null);

  useEffect(() => {
    if (market === 'all') {
      setData(null);
      setIsLoading(false);
      return;
    }

    let isMounted = true;

    async function fetchBenchmark() {
      try {
        setIsLoading(true);
        setError(null);

        const marketType = market as 'kospi' | 'kosdaq';
        const indexData = await api.getMarketIndex(marketType);

        if (!isMounted) return;

        if (!indexData || indexData.length === 0) {
          setData(null);
          setIsLoading(false);
          return;
        }

        const filteredData = indexData
          .filter(bar => bar.date >= startDate && bar.date <= endDate)
          .sort((a, b) => a.date - b.date);

        if (filteredData.length === 0) {
          setData(null);
          setIsLoading(false);
          return;
        }

        const initialPrice = filteredData[0].close;
        const benchmarkReturns: BenchmarkData[] = filteredData.map(bar => ({
          date: bar.date,
          cumulativeReturn: ((bar.close - initialPrice) / initialPrice) * 100,
        }));

        setData(benchmarkReturns);
        setIsLoading(false);
      } catch (err) {
        if (isMounted) {
          setError(err instanceof Error ? err : new Error('Failed to fetch benchmark data'));
          setData(null);
          setIsLoading(false);
        }
      }
    }

    fetchBenchmark();

    return () => {
      isMounted = false;
    };
  }, [market, startDate, endDate]);

  return { data, isLoading, error };
}
