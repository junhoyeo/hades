import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

interface UseStrategiesParams {
  sortBy?: string;
  sortOrder?: 'asc' | 'desc';
  market?: string;
  filterPreset?: string;
  rotation?: string;
  selection?: string;
  entry?: string;
}

export function useStrategies(params: UseStrategiesParams = {}) {
  return useQuery({
    queryKey: ['strategies', params],
    queryFn: () => {
      const queryParams: Record<string, string> = {};
      if (params.sortBy) queryParams.sort_by = params.sortBy;
      if (params.sortOrder) queryParams.sort_order = params.sortOrder;
      if (params.market && params.market !== 'all') queryParams.market = params.market;
      if (params.filterPreset) queryParams.filter_preset = params.filterPreset;
      if (params.rotation) queryParams.rotation = params.rotation;
      if (params.selection) queryParams.selection = params.selection;
      if (params.entry) queryParams.entry = params.entry;
      return api.getStrategies(queryParams);
    },
  });
}
