import { useMutation } from '@tanstack/react-query';
import { api } from '@/lib/api';
import { BacktestConfig } from '@/lib/types';

export function useBacktestMutation() {
  return useMutation({
    mutationFn: (config: BacktestConfig) => api.runBacktest(config),
  });
}
