'use client';

import React, { useState, useCallback, useMemo } from 'react';
import { SelectionConfig, EnsembleMethod, ForeignFlowParams } from '@/lib/types';
import { WeightSlider, WeightBar } from '@/components/ui';

interface EnsembleSelectorProps {
  value: SelectionConfig;
  onChange: (config: SelectionConfig) => void;
}

type SelectionMethodType = 'momentum' | 'volume_breakout' | 'foreign_flow' | 'random' | 'mean_reversion' | 'low_volatility';

interface MethodInfo {
  key: SelectionMethodType;
  label: string;
  description: string;
  color: string;
}

const METHODS: MethodInfo[] = [
  { key: 'momentum', label: '모멘텀', description: '최근 수익률 기준', color: '#3b82f6' },
  { key: 'volume_breakout', label: '거래량 돌파', description: '거래량 급증 종목', color: '#10b981' },
  { key: 'foreign_flow', label: '외국인 수급', description: '외국인 순매수 기준', color: '#f59e0b' },
  { key: 'mean_reversion', label: '평균회귀', description: '평균 회귀 전략', color: '#8b5cf6' },
  { key: 'low_volatility', label: '저변동성', description: '변동성 낮은 종목', color: '#ec4899' },
];

const DEFAULT_FOREIGN_PARAMS: ForeignFlowParams = {
  lookback_days: 10,
  metric: 'net_buy_value',
  top_n: 10,
};

export function EnsembleSelector({ value, onChange }: EnsembleSelectorProps) {
  const [enabledMethods, setEnabledMethods] = useState<Set<SelectionMethodType>>(() => {
    if (value.type === 'ensemble' && value.methods) {
      return new Set(value.methods.map(m => m.method));
    }
    return new Set(['momentum']);
  });

  const [weights, setWeights] = useState<Record<SelectionMethodType, number>>(() => {
    const initial: Record<SelectionMethodType, number> = {
      momentum: 0,
      volume_breakout: 0,
      foreign_flow: 0,
      random: 0,
      mean_reversion: 0,
      low_volatility: 0,
    };
    if (value.type === 'ensemble' && value.methods) {
      value.methods.forEach(m => {
        initial[m.method] = Math.round(m.weight * 100);
      });
    } else {
      initial.momentum = 100;
    }
    return initial;
  });

  const totalWeight = useMemo(() => {
    return METHODS.filter(m => enabledMethods.has(m.key))
      .reduce((sum, m) => sum + weights[m.key], 0);
  }, [weights, enabledMethods]);

  const buildEnsembleMethods = useCallback((
    methodSet: Set<SelectionMethodType>,
    weightValues: Record<SelectionMethodType, number>
  ): EnsembleMethod[] => {
    return METHODS
      .filter(m => methodSet.has(m.key))
      .map(m => ({
        method: m.key,
        weight: weightValues[m.key] / 100,
        ...(m.key === 'foreign_flow' ? { params: DEFAULT_FOREIGN_PARAMS } : {}),
      }));
  }, []);

  const handleTypeChange = useCallback((type: 'single' | 'ensemble') => {
    if (type === 'single') {
      onChange({
        type: 'single',
        method: 'momentum',
      });
    } else {
      onChange({
        type: 'ensemble',
        methods: buildEnsembleMethods(enabledMethods, weights),
      });
    }
  }, [onChange, enabledMethods, weights, buildEnsembleMethods]);

  const handleMethodToggle = useCallback((method: SelectionMethodType) => {
    const newEnabled = new Set(enabledMethods);
    const newWeights = { ...weights };

    if (newEnabled.has(method)) {
      if (newEnabled.size > 1) {
        newEnabled.delete(method);
        newWeights[method] = 0;
      }
    } else {
      newEnabled.add(method);
      const equalWeight = Math.floor(100 / newEnabled.size);
      newEnabled.forEach(m => {
        newWeights[m] = equalWeight;
      });
    }

    setEnabledMethods(newEnabled);
    setWeights(newWeights);
    onChange({
      type: 'ensemble',
      methods: buildEnsembleMethods(newEnabled, newWeights),
    });
  }, [enabledMethods, weights, onChange, buildEnsembleMethods]);

  const handleWeightChange = useCallback((method: SelectionMethodType, newWeight: number) => {
    const newWeights = { ...weights, [method]: newWeight };
    setWeights(newWeights);
    onChange({
      type: 'ensemble',
      methods: buildEnsembleMethods(enabledMethods, newWeights),
    });
  }, [weights, enabledMethods, onChange, buildEnsembleMethods]);

  const normalizeWeights = useCallback(() => {
    if (totalWeight === 0) return;
    
    const factor = 100 / totalWeight;
    const newWeights = { ...weights };
    METHODS.filter(m => enabledMethods.has(m.key)).forEach(m => {
      newWeights[m.key] = Math.round(weights[m.key] * factor);
    });
    setWeights(newWeights);
    onChange({
      type: 'ensemble',
      methods: buildEnsembleMethods(enabledMethods, newWeights),
    });
  }, [totalWeight, weights, enabledMethods, onChange, buildEnsembleMethods]);

  const handleSingleMethodChange = useCallback((method: SelectionMethodType) => {
    onChange({
      type: 'single',
      method: method,
    });
  }, [onChange]);

  const weightBarData = useMemo(() => {
    return METHODS
      .filter(m => enabledMethods.has(m.key))
      .map(m => ({
        label: m.label,
        value: weights[m.key],
        color: m.color,
      }));
  }, [weights, enabledMethods]);

  return (
    <div className="space-y-4">
      <label className="block text-sm font-medium text-gray-700">
        종목 선정 방식
      </label>

      <div className="flex rounded-lg overflow-hidden border border-gray-300">
        <button
          type="button"
          onClick={() => handleTypeChange('single')}
          className={`flex-1 px-4 py-2 text-sm font-medium transition-colors ${
            value.type === 'single'
              ? 'bg-blue-600 text-white'
              : 'bg-white text-gray-700 hover:bg-gray-50'
          }`}
        >
          단일 방식
        </button>
        <button
          type="button"
          onClick={() => handleTypeChange('ensemble')}
          className={`flex-1 px-4 py-2 text-sm font-medium transition-colors ${
            value.type === 'ensemble'
              ? 'bg-blue-600 text-white'
              : 'bg-white text-gray-700 hover:bg-gray-50'
          }`}
        >
          앙상블
        </button>
      </div>

      {value.type === 'single' && (
        <div className="space-y-2">
          {METHODS.map((method) => (
            <label
              key={method.key}
              className="flex items-center gap-3 p-3 rounded-lg border border-gray-200 cursor-pointer hover:bg-gray-50"
            >
              <input
                type="radio"
                name="method"
                value={method.key}
                checked={value.method === method.key}
                onChange={() => handleSingleMethodChange(method.key)}
                className="w-4 h-4 text-blue-600"
              />
              <div>
                <span className="font-medium text-gray-900">{method.label}</span>
                <span className="ml-2 text-sm text-gray-500">{method.description}</span>
              </div>
            </label>
          ))}
        </div>
      )}

      {value.type === 'ensemble' && (
        <div className="space-y-4">
          {METHODS.map((method) => (
            <div key={method.key} className="space-y-2">
              <div className="flex items-center gap-3">
                <input
                  type="checkbox"
                  id={`method-${method.key}`}
                  checked={enabledMethods.has(method.key)}
                  onChange={() => handleMethodToggle(method.key)}
                  className="w-4 h-4 text-blue-600 rounded"
                />
                <label 
                  htmlFor={`method-${method.key}`}
                  className="text-sm font-medium text-gray-700 cursor-pointer"
                >
                  {method.label}
                </label>
                <span className="text-xs text-gray-500">{method.description}</span>
              </div>
              
              {enabledMethods.has(method.key) && (
                <div className="ml-7">
                  <WeightSlider
                    label=""
                    value={weights[method.key]}
                    onChange={(v) => handleWeightChange(method.key, v)}
                    color={method.color}
                  />
                </div>
              )}
            </div>
          ))}

          <div className="pt-4 border-t border-gray-200">
            <WeightBar weights={weightBarData} />
          </div>

          {totalWeight !== 100 && totalWeight > 0 && (
            <button
              type="button"
              onClick={normalizeWeights}
              className="text-sm text-blue-600 hover:text-blue-800 underline"
            >
              가중치 자동 조정 (100%로)
            </button>
          )}
        </div>
      )}
    </div>
  );
}

export default EnsembleSelector;
