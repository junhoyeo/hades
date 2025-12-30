'use client';

import { useState } from 'react';
import { useForm } from 'react-hook-form';
import { zodResolver } from '@hookform/resolvers/zod';
import { z } from 'zod';
import Link from 'next/link';
import { useBacktestMutation } from '@/hooks/useBacktest';
import { useBacktestWebSocket } from '@/hooks/useWebSocket';
import { ProgressBar } from '@/components/ui/ProgressBar';
import { AdvancedFilterForm } from '@/components/forms/AdvancedFilterForm';
import { EnsembleSelector } from '@/components/forms/EnsembleSelector';
import { CustomFilterConfig, SelectionConfig, FILTER_PRESETS } from '@/lib/types';

const configSchema = z.object({
  market: z.enum(['all', 'kospi', 'kosdaq']),
  filter_preset: z.enum(['conservative', 'moderate', 'aggressive']),
  rotation: z.enum(['weekly', 'monthly']),
  selection: z.enum(['momentum', 'volume_breakout', 'foreign_flow', 'random']),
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
    { value: 'volume_breakout', label: '거래량 돌파 (Volume Breakout)' },
    { value: 'foreign_flow', label: '외국인 수급 (Foreign Flow)' },
    { value: 'random', label: '랜덤 (Random)' },
  ],
  entry: [
    { value: 'day1', label: '첫날 시가 (Day 1)' },
    { value: 'gap_down', label: '갭하락 대기 (Gap Down)' },
  ],
};

export function BacktestConfigForm() {
  const [jobId, setJobId] = useState<string | null>(null);
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [customFilter, setCustomFilter] = useState<CustomFilterConfig>(FILTER_PRESETS.conservative);
  const [selectionConfig, setSelectionConfig] = useState<SelectionConfig>({
    type: 'single',
    method: 'momentum',
  });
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
    setSubmitError(null);
    try {
      const result = await mutation.mutateAsync({
        ...data,
        custom_filter: customFilter,
        selection_config: selectionConfig,
      });
      setJobId(result.job_id);
    } catch (error) {
      console.error('Failed to start backtest:', error);
      setSubmitError(error instanceof Error ? error.message : '백테스트 시작에 실패했습니다');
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

        <AdvancedFilterForm
          value={customFilter}
          onChange={setCustomFilter}
        />

        <EnsembleSelector
          value={selectionConfig}
          onChange={setSelectionConfig}
        />
        
        <button
          type="submit"
          disabled={isRunning || mutation.isPending}
          className="w-full py-3 bg-blue-600 text-white rounded-lg font-medium hover:bg-blue-700 disabled:bg-gray-400 disabled:cursor-not-allowed transition-colors"
        >
          {isRunning ? '백테스트 실행 중...' : '백테스트 실행'}
        </button>
      </form>
      
      {Object.keys(errors).length > 0 && (
        <div className="mt-4 p-4 bg-red-50 text-red-700 rounded">
          <p className="font-medium">입력 오류:</p>
          <ul className="list-disc list-inside">
            {Object.entries(errors).map(([field, error]) => (
              <li key={field}>{field}: {error?.message || '유효하지 않은 값'}</li>
            ))}
          </ul>
        </div>
      )}

      {submitError && (
        <div className="mt-4 p-4 bg-red-50 text-red-700 rounded">
          <p className="font-medium">백테스트 시작 실패:</p>
          <p>{submitError}</p>
        </div>
      )}

      {(isRunning || isCompleted) && progress && (
        <div className="mt-6">
          {isRunning && (
            <div className={`mb-2 text-sm ${isConnected ? 'text-green-600' : 'text-yellow-600'}`}>
              {isConnected ? '🟢 실시간 연결됨' : '🟡 연결 중...'}
            </div>
          )}
          <ProgressBar progress={progress.progress} message={progress.message} />
          {isCompleted && jobId && (
            <div className="mt-4 p-4 bg-green-50 text-green-700 rounded">
              <p className="mb-3">백테스트가 완료되었습니다!</p>
              <Link
                href={`/strategies/${jobId}`}
                className="inline-block px-4 py-2 bg-green-600 text-white font-medium rounded-lg hover:bg-green-700 transition-colors"
              >
                상세 결과 보기 →
              </Link>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
