'use client';

import React, { useState, useEffect } from 'react';
import { CustomFilterConfig, FilterPresetType, FILTER_PRESETS } from '@/lib/types';

interface AdvancedFilterFormProps {
  value: CustomFilterConfig;
  onChange: (config: CustomFilterConfig) => void;
  defaultExpanded?: boolean;
}

function getMatchingPreset(config: CustomFilterConfig): FilterPresetType {
  const presetKeys: FilterPresetType[] = ['conservative', 'moderate', 'aggressive'];
  for (const key of presetKeys) {
    const preset = FILTER_PRESETS[key];
    if (
      config.market_cap_top_n === preset.market_cap_top_n &&
      config.min_avg_trading_value === preset.min_avg_trading_value &&
      config.min_listing_months === preset.min_listing_months
    ) {
      return key;
    }
  }
  return 'custom';
}

export function AdvancedFilterForm({ 
  value, 
  onChange, 
  defaultExpanded = false 
}: AdvancedFilterFormProps) {
  const [isExpanded, setIsExpanded] = useState(defaultExpanded);
  const [activePreset, setActivePreset] = useState<FilterPresetType>(() => getMatchingPreset(value));

  useEffect(() => {
    setActivePreset(getMatchingPreset(value));
  }, [value]);

  const handlePresetClick = (preset: FilterPresetType) => {
    setActivePreset(preset);
    if (preset !== 'custom') {
      onChange(FILTER_PRESETS[preset]);
    }
  };

  const handleFieldChange = (field: keyof CustomFilterConfig, rawValue: string) => {
    if (rawValue === '') {
      const newConfig = { ...value, [field]: undefined };
      setActivePreset(getMatchingPreset(newConfig));
      onChange(newConfig);
      return;
    }

    const numValue = Number(rawValue);
    if (Number.isFinite(numValue)) {
      const newConfig = { ...value, [field]: numValue };
      setActivePreset(getMatchingPreset(newConfig));
      onChange(newConfig);
    }
  };

  const presets: { key: FilterPresetType; label: string; description: string }[] = [
    { key: 'conservative', label: '보수적', description: 'Top 500, 10억+, 13개월+' },
    { key: 'moderate', label: '중립', description: 'Top 1000, 5억+, 6개월+' },
    { key: 'aggressive', label: '공격적', description: '전체, 1억+, 3개월+' },
    { key: 'custom', label: '사용자 정의', description: '직접 설정한 필터' },
  ];

  return (
    <div className="border border-gray-200 rounded-lg overflow-hidden">
      <button
        type="button"
        onClick={() => setIsExpanded(!isExpanded)}
        className="w-full px-4 py-3 bg-gray-50 flex items-center justify-between hover:bg-gray-100 transition-colors"
      >
        <span className="font-medium text-gray-700">고급 필터</span>
        <span className="text-gray-400">{isExpanded ? '▲' : '▼'}</span>
      </button>

      {isExpanded && (
        <div className="p-4 space-y-6">
          <div className="space-y-2">
            <label className="block text-sm font-medium text-gray-700">
              필터 프리셋
            </label>
            <div className="flex gap-2">
              {presets.map((preset) => (
                <button
                  key={preset.key}
                  type="button"
                  onClick={() => handlePresetClick(preset.key)}
                  className={`px-4 py-2 rounded-lg text-sm font-medium transition-colors ${
                    activePreset === preset.key
                      ? 'bg-blue-600 text-white'
                      : 'bg-gray-100 text-gray-700 hover:bg-gray-200'
                  }`}
                  title={preset.description}
                >
                  {preset.label}
                </button>
              ))}
            </div>
            {activePreset !== 'custom' && (
              <p className="text-xs text-gray-500 mt-1">
                {presets.find(p => p.key === activePreset)?.description}
              </p>
            )}
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div className="space-y-1">
              <label className="block text-sm font-medium text-gray-700">
                시가총액 순위
              </label>
              <div className="relative">
                <input
                  type="number"
                  min="1"
                  placeholder="예: 500"
                  value={value.market_cap_top_n ?? ''}
                  onChange={(e) => handleFieldChange('market_cap_top_n', e.target.value)}
                  className="w-full px-3 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                />
                <span className="absolute right-3 top-1/2 -translate-y-1/2 text-sm text-gray-400">
                  위
                </span>
              </div>
              <p className="text-xs text-gray-500">상위 N개 종목만 (비우면 전체)</p>
            </div>

            <div className="space-y-1">
              <label className="block text-sm font-medium text-gray-700">
                20일 평균거래대금
              </label>
              <div className="relative">
                <input
                  type="number"
                  min="0"
                  step="1"
                  placeholder="예: 10"
                  value={value.min_avg_trading_value ?? ''}
                  onChange={(e) => handleFieldChange('min_avg_trading_value', e.target.value)}
                  className="w-full px-3 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                />
                <span className="absolute right-3 top-1/2 -translate-y-1/2 text-sm text-gray-400">
                  억원
                </span>
              </div>
              <p className="text-xs text-gray-500">최소 거래대금 (비우면 제한 없음)</p>
            </div>

            <div className="space-y-1">
              <label className="block text-sm font-medium text-gray-700">
                상장 기간
              </label>
              <div className="relative">
                <input
                  type="number"
                  min="0"
                  placeholder="예: 13"
                  value={value.min_listing_months ?? ''}
                  onChange={(e) => handleFieldChange('min_listing_months', e.target.value)}
                  className="w-full px-3 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                />
                <span className="absolute right-3 top-1/2 -translate-y-1/2 text-sm text-gray-400">
                  개월
                </span>
              </div>
              <p className="text-xs text-gray-500">최소 상장 기간 (비우면 제한 없음)</p>
            </div>
          </div>

          <div className="p-3 bg-blue-50 rounded-lg">
            <p className="text-sm text-blue-800">
              <span className="font-medium">적용 필터: </span>
              {value.market_cap_top_n ? `시총 상위 ${value.market_cap_top_n}위` : '시총 전체'}
              {' · '}
              {value.min_avg_trading_value ? `거래대금 ${value.min_avg_trading_value}억+` : '거래대금 전체'}
              {' · '}
              {value.min_listing_months ? `상장 ${value.min_listing_months}개월+` : '상장 전체'}
            </p>
          </div>
        </div>
      )}
    </div>
  );
}

export default AdvancedFilterForm;
