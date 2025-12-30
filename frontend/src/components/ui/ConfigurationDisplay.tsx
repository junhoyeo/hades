'use client';

import React from 'react';
import { CustomFilterConfig, SelectionConfig, FILTER_PRESETS, FilterPresetType } from '@/lib/types';

interface ConfigurationDisplayProps {
  filterPreset: FilterPresetType | string;
  customFilter?: CustomFilterConfig;
  selectionConfig?: SelectionConfig;
  selection: string;
}

const PRESET_LABELS: Record<string, { name: string; description: string }> = {
  conservative: { name: '보수적', description: '시총 상위 500, 거래대금 10억+, 상장 13개월+' },
  moderate: { name: '중립', description: '시총 상위 1000, 거래대금 5억+, 상장 6개월+' },
  aggressive: { name: '공격적', description: '전체 종목, 거래대금 1억+, 상장 3개월+' },
};

const METHOD_LABELS: Record<string, string> = {
  momentum: '모멘텀',
  volume_breakout: '거래량 돌파',
  foreign_flow: '외국인 수급',
  random: '랜덤',
};

function formatCurrency(value: number): string {
  if (value >= 10000) {
    return `${(value / 10000).toFixed(0)}조`;
  }
  if (value >= 100) {
    return `${(value / 100).toFixed(0)}백억`;
  }
  return `${value}억`;
}

function getFilterDescription(filter: CustomFilterConfig): string {
  const parts: string[] = [];
  
  if (filter.market_cap_top_n) {
    parts.push(`시총 상위 ${filter.market_cap_top_n}위`);
  }
  if (filter.min_avg_trading_value) {
    parts.push(`거래대금 ${formatCurrency(filter.min_avg_trading_value)}+`);
  }
  if (filter.min_listing_months) {
    parts.push(`상장 ${filter.min_listing_months}개월+`);
  }
  
  return parts.length > 0 ? parts.join(', ') : '필터 없음';
}

function isCustomFilter(filter: CustomFilterConfig, preset: string): boolean {
  const presetConfig = FILTER_PRESETS[preset as FilterPresetType];
  if (!presetConfig) return true;
  
  return (
    filter.market_cap_top_n !== presetConfig.market_cap_top_n ||
    filter.min_avg_trading_value !== presetConfig.min_avg_trading_value ||
    filter.min_listing_months !== presetConfig.min_listing_months
  );
}

export function ConfigurationDisplay({
  filterPreset,
  customFilter,
  selectionConfig,
  selection,
}: ConfigurationDisplayProps) {
  const hasCustomFilter = customFilter && isCustomFilter(customFilter, filterPreset);
  const presetInfo = PRESET_LABELS[filterPreset];
  
  const isEnsemble = selectionConfig?.type === 'ensemble' && selectionConfig.ensemble_methods;
  const singleMethod = selectionConfig?.type === 'single' 
    ? selectionConfig.single_method 
    : selection;

  return (
    <div className="bg-white p-4 rounded-lg shadow">
      <h3 className="text-lg font-semibold mb-3 text-gray-900">설정 정보</h3>
      
      <div className="space-y-3">
        <div>
          <span className="text-sm font-medium text-gray-500">유니버스 필터</span>
          <div className="mt-1">
            {hasCustomFilter ? (
              <div className="flex items-start gap-2">
                <span className="inline-flex items-center px-2 py-0.5 rounded text-xs font-medium bg-purple-100 text-purple-800">
                  커스텀
                </span>
                <span className="text-sm text-gray-700">
                  {getFilterDescription(customFilter!)}
                </span>
              </div>
            ) : (
              <div className="flex items-start gap-2">
                <span className={`inline-flex items-center px-2 py-0.5 rounded text-xs font-medium ${
                  filterPreset === 'conservative' ? 'bg-blue-100 text-blue-800' :
                  filterPreset === 'moderate' ? 'bg-yellow-100 text-yellow-800' :
                  'bg-red-100 text-red-800'
                }`}>
                  {presetInfo?.name || filterPreset}
                </span>
                <span className="text-sm text-gray-700">
                  {presetInfo?.description || ''}
                </span>
              </div>
            )}
          </div>
        </div>
        
        <div className="border-t border-gray-100 pt-3">
          <span className="text-sm font-medium text-gray-500">종목 선정 방식</span>
          <div className="mt-1">
            {isEnsemble ? (
              <div className="space-y-2">
                <span className="inline-flex items-center px-2 py-0.5 rounded text-xs font-medium bg-green-100 text-green-800">
                  앙상블
                </span>
                <div className="flex flex-wrap gap-2 mt-2">
                  {selectionConfig!.ensemble_methods!.map((method, index) => (
                    <div
                      key={index}
                      className="inline-flex items-center gap-1 px-2 py-1 bg-gray-100 rounded text-sm"
                    >
                      <span className="font-medium text-gray-700">
                        {METHOD_LABELS[method.method] || method.method}
                      </span>
                      <span className="text-gray-500">
                        {Math.round(method.weight * 100)}%
                      </span>
                    </div>
                  ))}
                </div>
                <div className="h-2 w-full bg-gray-200 rounded-full overflow-hidden flex mt-2">
                  {selectionConfig!.ensemble_methods!.map((method, index) => {
                    const colors = ['#3b82f6', '#10b981', '#f59e0b', '#ef4444'];
                    return (
                      <div
                        key={index}
                        className="h-full"
                        style={{
                          width: `${method.weight * 100}%`,
                          backgroundColor: colors[index % colors.length],
                        }}
                        title={`${METHOD_LABELS[method.method]}: ${Math.round(method.weight * 100)}%`}
                      />
                    );
                  })}
                </div>
              </div>
            ) : (
              <div className="flex items-center gap-2">
                <span className="inline-flex items-center px-2 py-0.5 rounded text-xs font-medium bg-blue-100 text-blue-800">
                  단일
                </span>
                <span className="text-sm text-gray-700">
                  {METHOD_LABELS[singleMethod || selection] || singleMethod || selection}
                </span>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

export default ConfigurationDisplay;
