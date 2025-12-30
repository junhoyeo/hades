'use client';

import { useState } from 'react';
import { useForm } from 'react-hook-form';
import { zodResolver } from '@hookform/resolvers/zod';
import { z } from 'zod';
import { useBacktestMutation } from '@/hooks/useBacktest';
import { useBacktestWebSocket } from '@/hooks/useWebSocket';
import { ProgressBar } from '@/components/ui/ProgressBar';

const configSchema = z.object({
  market: z.enum(['all', 'kospi', 'kosdaq']),
  filter_preset: z.enum(['conservative', 'moderate', 'aggressive']),
  rotation: z.enum(['weekly', 'monthly']),
  selection: z.enum(['momentum', 'volume_break', 'random']),
  entry: z.enum(['day1', 'gap_down']),
});

type ConfigFormData = z.infer<typeof configSchema>;

const FIELD_OPTIONS = {
  market: [
    { value: 'all', label: '전체' },
    { value: 'kospi', label: 'KOSPI' },
    { value: 'kosdaq', label: 'KOSDAQ' },
  ],
  filter_preset: [
    { value: 'conservative', label: 'Conservative (보수적)' },
    { value: 'moderate', label: 'Moderate (중립)' },
    { value: 'aggressive', label: 'Aggressive (공격적)' },
  ],
  rotation: [
    { value: 'weekly', label: '주간 (Weekly)' },
    { value: 'monthly', label: '월간 (Monthly)' },
  ],
  selection: [
    { value: 'momentum', label: '모멘텀 (Momentum)' },
    { value: 'volume_break', label: '거래량 돌파 (Volume Break)' },
    { value: 'random', label: '랜덤 (Random)' },
  ],
  entry: [
    { value: 'day1', label: '첫날 시가 (Day 1)' },
    { value: 'gap_down', label: '갭하락 대기 (Gap Down)' },
  ],
};

export function BacktestConfigForm() {
  const [jobId, setJobId] = useState<string | null>(null);
  const mutation = useBacktestMutation();
  const { progress, isConnected } = useBacktestWebSocket(jobId);
  
  const {
    register,
    handleSubmit,
    formState: { errors },
  } = useForm<ConfigFormData>({
    resolver: zodResolver(configSchema),
    defaultValues: {
      market: 'kospi',
      filter_preset: 'conservative',
      rotation: 'monthly',
      selection: 'momentum',
      entry: 'day1',
    },
  });
  
  const onSubmit = async (data: ConfigFormData) => {
    try {
      const result = await mutation.mutateAsync(data);
      setJobId(result.job_id);
    } catch (error) {
      console.error('Failed to start backtest:', error);
    }
  };
  
  const isRunning = progress?.status === 'running' || progress?.status === 'pending';
  const isCompleted = progress?.status === 'completed';
  
  return (
    <div className="max-w-2xl mx-auto p-6 bg-white rounded-lg shadow">
      <h2 className="text-2xl font-bold mb-6">커스텀 백테스트 설정</h2>
      
      <form onSubmit={handleSubmit(onSubmit)} className="space-y-6">
        <div>
          <label className="block text-sm font-medium mb-2">시장 선택</label>
          <div className="flex gap-2">
            {FIELD_OPTIONS.market.map(opt => (
              <label key={opt.value} className="flex items-center">
                <input
                  type="radio"
                  value={opt.value}
                  {...register('market')}
                  className="mr-2"
                />
                {opt.label}
              </label>
            ))}
          </div>
        </div>
        
        <div>
          <label className="block text-sm font-medium mb-2">유동성 필터</label>
          <select {...register('filter_preset')} className="w-full p-2 border rounded">
            {FIELD_OPTIONS.filter_preset.map(opt => (
              <option key={opt.value} value={opt.value}>{opt.label}</option>
            ))}
          </select>
        </div>
        
        <div>
          <label className="block text-sm font-medium mb-2">리밸런싱 주기</label>
          <select {...register('rotation')} className="w-full p-2 border rounded">
            {FIELD_OPTIONS.rotation.map(opt => (
              <option key={opt.value} value={opt.value}>{opt.label}</option>
            ))}
          </select>
        </div>
        
        <div>
          <label className="block text-sm font-medium mb-2">종목 선정 방식</label>
          <select {...register('selection')} className="w-full p-2 border rounded">
            {FIELD_OPTIONS.selection.map(opt => (
              <option key={opt.value} value={opt.value}>{opt.label}</option>
            ))}
          </select>
        </div>
        
        <div>
          <label className="block text-sm font-medium mb-2">진입 타이밍</label>
          <select {...register('entry')} className="w-full p-2 border rounded">
            {FIELD_OPTIONS.entry.map(opt => (
              <option key={opt.value} value={opt.value}>{opt.label}</option>
            ))}
          </select>
        </div>
        
        <button
          type="submit"
          disabled={isRunning || mutation.isPending}
          className="w-full py-3 bg-blue-600 text-white rounded-lg font-medium hover:bg-blue-700 disabled:bg-gray-400 disabled:cursor-not-allowed transition-colors"
        >
          {isRunning ? '백테스트 실행 중...' : '백테스트 실행'}
        </button>
      </form>
      
      {(isRunning || isCompleted) && progress && (
        <div className="mt-6">
          <ProgressBar progress={progress.progress} message={progress.message} />
          {isCompleted && (
            <div className="mt-4 p-4 bg-green-50 text-green-700 rounded">
              백테스트가 완료되었습니다! 결과를 확인하세요.
            </div>
          )}
        </div>
      )}
    </div>
  );
}
