'use client';

import React from 'react';
import { CustomFilterConfig, SelectionConfig, FILTER_PRESETS, FilterPresetType, EnsembleMethod, ForeignFlowParams } from '@/lib/types';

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
  mean_reversion: '평균회귀',
  low_volatility: '저변동성',
};

const METHOD_DESCRIPTIONS: Record<string, string> = {
  momentum: '최근 수익률 기준 상위 종목 선정',
  volume_breakout: '거래량 급증 종목 선정',
  foreign_flow: '외국인 순매수 기준 상위 종목 선정',
  random: '무작위 종목 선정 (베이스라인)',
  mean_reversion: '평균 회귀 전략',
  low_volatility: '변동성 낮은 종목 선정',
};

const METRIC_LABELS: Record<string, string> = {
  net_buy_volume: '순매수량',
  net_buy_value: '순매수금액',
  consecutive_buy_days: '연속매수일',
};

const METHOD_COLORS: Record<string, string> = {
  momentum: '#3b82f6',
  volume_breakout: '#10b981',
  foreign_flow: '#f59e0b',
  random: '#6b7280',
  mean_reversion: '#8b5cf6',
  low_volatility: '#ec4899',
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

interface MethodDetailCardProps {
  method: EnsembleMethod;
}

function MethodDetailCard({ method }: MethodDetailCardProps) {
  const color = METHOD_COLORS[method.method] || '#6b7280';
  const weightPercent = Math.round(method.weight * 100);
  const params = method.params as ForeignFlowParams | undefined;
  
  return (
    <div className="border border-gray-200 rounded-lg p-3 bg-gray-50">
      <div className="flex items-center justify-between mb-2">
        <div className="flex items-center gap-2">
          <div 
            className="w-3 h-3 rounded-full" 
            style={{ backgroundColor: color }}
          />
          <span className="font-medium text-gray-900">
            {METHOD_LABELS[method.method] || method.method}
          </span>
        </div>
        <span 
          className="text-sm font-semibold px-2 py-0.5 rounded"
          style={{ backgroundColor: `${color}20`, color }}
        >
          {weightPercent}%
        </span>
      </div>
      
      <div className="h-1.5 w-full bg-gray-200 rounded-full overflow-hidden mb-2">
        <div
          className="h-full rounded-full transition-all"
          style={{
            width: `${weightPercent}%`,
            backgroundColor: color,
          }}
        />
      </div>
      
      <p className="text-xs text-gray-500 mb-2">
        {METHOD_DESCRIPTIONS[method.method] || ''}
      </p>
      
      {params && (
        <div className="mt-2 pt-2 border-t border-gray-200">
          <span className="text-xs font-medium text-gray-500 block mb-1">파라미터</span>
          <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
            {params.lookback_days !== undefined && (
              <>
                <span className="text-gray-500">조회 기간</span>
                <span className="text-gray-700 font-medium">{params.lookback_days}일</span>
              </>
            )}
            {params.metric && (
              <>
                <span className="text-gray-500">기준 지표</span>
                <span className="text-gray-700 font-medium">
                  {METRIC_LABELS[params.metric] || params.metric}
                </span>
              </>
            )}
            {params.top_n !== undefined && (
              <>
                <span className="text-gray-500">선정 종목 수</span>
                <span className="text-gray-700 font-medium">{params.top_n}개</span>
              </>
            )}
          </div>
        </div>
      )}
    </div>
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
  
  const isEnsemble = selectionConfig?.type === 'ensemble' && selectionConfig.methods;
  const isEnsembleWithoutDetails = !isEnsemble && selection.toLowerCase() === 'ensemble';
  const singleMethod = selectionConfig?.type === 'single' 
    ? selectionConfig.method 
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
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <span className="inline-flex items-center px-2 py-0.5 rounded text-xs font-medium bg-green-100 text-green-800">
                    앙상블
                  </span>
                  <span className="text-xs text-gray-500">
                    {selectionConfig!.methods!.length}개 전략 조합
                  </span>
                </div>
                
                <div className="h-2.5 w-full bg-gray-200 rounded-full overflow-hidden flex">
                  {selectionConfig!.methods!.map((method, index) => {
                    const color = METHOD_COLORS[method.method] || '#6b7280';
                    return (
                      <div
                        key={index}
                        className="h-full first:rounded-l-full last:rounded-r-full"
                        style={{
                          width: `${method.weight * 100}%`,
                          backgroundColor: color,
                        }}
                        title={`${METHOD_LABELS[method.method]}: ${Math.round(method.weight * 100)}%`}
                      />
                    );
                  })}
                </div>

                <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                  {selectionConfig!.methods!.map((method, index) => (
                    <MethodDetailCard
                      key={index}
                      method={method}
                    />
                  ))}
                </div>
              </div>
            ) : isEnsembleWithoutDetails ? (
              <div className="space-y-2">
                <div className="flex items-center gap-2">
                  <span className="inline-flex items-center px-2 py-0.5 rounded text-xs font-medium bg-green-100 text-green-800">
                    앙상블
                  </span>
                  <span className="text-xs text-gray-500">
                    (상세 정보 없음 - 이전 버전에서 생성됨)
                  </span>
                </div>
              </div>
            ) : (
              <div className="space-y-2">
                <div className="flex items-center gap-2">
                  <span className="inline-flex items-center px-2 py-0.5 rounded text-xs font-medium bg-blue-100 text-blue-800">
                    단일
                  </span>
                </div>
                <div className="border border-gray-200 rounded-lg p-3 bg-gray-50">
                  <div className="flex items-center gap-2 mb-1">
                    <div 
                      className="w-3 h-3 rounded-full" 
                      style={{ backgroundColor: METHOD_COLORS[singleMethod || selection] || '#6b7280' }}
                    />
                    <span className="font-medium text-gray-900">
                      {METHOD_LABELS[singleMethod || selection] || singleMethod || selection}
                    </span>
                  </div>
                  <p className="text-xs text-gray-500">
                    {METHOD_DESCRIPTIONS[singleMethod || selection] || ''}
                  </p>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

export default ConfigurationDisplay;
