import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

export function useStrategy(id: string) {
  return useQuery({
    queryKey: ['strategy', id],
    queryFn: () => api.getStrategy(id),
    enabled: !!id,
  });
}
