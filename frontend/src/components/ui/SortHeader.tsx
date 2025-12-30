'use client';

interface SortHeaderProps {
  label: string;
  sortKey: string;
  currentSort: string | null;
  currentOrder: 'asc' | 'desc' | null;
  onSort: (key: string) => void;
}

export function SortHeader({ label, sortKey, currentSort, currentOrder, onSort }: SortHeaderProps) {
  const isActive = currentSort === sortKey;
  
  return (
    <button
      onClick={() => onSort(sortKey)}
      className="flex items-center gap-1 font-semibold hover:text-blue-600 transition-colors"
    >
      {label}
      {isActive && (
        <span className="text-xs text-blue-600">
          {currentOrder === 'desc' ? '↓ 높은순' : '↑ 낮은순'}
        </span>
      )}
    </button>
  );
}
