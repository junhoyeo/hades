'use client';

import React from 'react';

interface WeightSliderProps {
  label: string;
  value: number;        // 0-100
  onChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  color?: string;       // Optional custom color
}

export function WeightSlider({
  label,
  value,
  onChange,
  min = 0,
  max = 100,
  step = 5,
  disabled = false,
  color,
}: WeightSliderProps) {
  const getColor = () => {
    if (color) return color;
    if (value === 0) return '#9ca3af'; // gray-400
    if (value < 30) return '#60a5fa'; // blue-400
    if (value < 60) return '#3b82f6'; // blue-500
    return '#2563eb'; // blue-600
  };

  const handleSliderChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    onChange(Number(e.target.value));
  };

  const handleInputChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const newValue = Math.min(max, Math.max(min, Number(e.target.value) || 0));
    onChange(newValue);
  };

  return (
    <div className="flex items-center gap-4 py-2">
      <span className="w-24 text-sm font-medium text-gray-700">
        {label}
      </span>
      
      <div className="flex-1 relative">
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={handleSliderChange}
          disabled={disabled}
          className="w-full h-2 bg-gray-200 rounded-lg appearance-none cursor-pointer disabled:cursor-not-allowed disabled:opacity-50"
          style={{
            background: `linear-gradient(to right, ${getColor()} 0%, ${getColor()} ${value}%, #e5e7eb ${value}%, #e5e7eb 100%)`,
          }}
        />
        <div 
          className="absolute -top-6 text-xs text-gray-500 transform -translate-x-1/2 pointer-events-none"
          style={{ left: `${value}%` }}
        >
          {value}%
        </div>
      </div>
      
      <div className="flex items-center gap-1">
        <input
          type="number"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={handleInputChange}
          disabled={disabled}
          className="w-16 px-2 py-1 text-sm text-center border border-gray-300 rounded-md focus:outline-none focus:ring-2 focus:ring-blue-500 disabled:bg-gray-100 disabled:cursor-not-allowed"
        />
        <span className="text-sm text-gray-500">%</span>
      </div>
    </div>
  );
}

interface WeightBarProps {
  weights: { label: string; value: number; color?: string }[];
}

export function WeightBar({ weights }: WeightBarProps) {
  const total = weights.reduce((sum, w) => sum + w.value, 0);
  
  const colors = [
    '#3b82f6', // blue-500
    '#10b981', // emerald-500
    '#f59e0b', // amber-500
    '#ef4444', // red-500
    '#8b5cf6', // violet-500
  ];

  return (
    <div className="space-y-2">
      <div className="h-4 w-full bg-gray-200 rounded-full overflow-hidden flex">
        {weights.map((w, i) => (
          <div
            key={w.label}
            className="h-full transition-all duration-200"
            style={{
              width: `${w.value}%`,
              backgroundColor: w.color || colors[i % colors.length],
            }}
            title={`${w.label}: ${w.value}%`}
          />
        ))}
      </div>
      
      <div className="flex flex-wrap gap-4 text-xs">
        {weights.map((w, i) => (
          <div key={w.label} className="flex items-center gap-1">
            <div
              className="w-3 h-3 rounded"
              style={{ backgroundColor: w.color || colors[i % colors.length] }}
            />
            <span>{w.label}: {w.value}%</span>
          </div>
        ))}
        <span className={`ml-auto font-medium ${total !== 100 ? 'text-amber-600' : 'text-green-600'}`}>
          합계: {total}% {total !== 100 && '⚠️'}
        </span>
      </div>
    </div>
  );
}

export default WeightSlider;
