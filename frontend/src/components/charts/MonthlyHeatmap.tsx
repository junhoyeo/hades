'use client';

interface MonthlyReturn {
  year: number;
  month: number; // 1-12
  return: number; // decimal, e.g., 0.05 = 5%
}

interface MonthlyHeatmapProps {
  data: MonthlyReturn[];
}

const MONTH_LABELS = [
  '1월', '2월', '3월', '4월', '5월', '6월',
  '7월', '8월', '9월', '10월', '11월', '12월'
];

function getColorForReturn(returnValue: number): { bg: string; text: string } {
  if (returnValue === 0) {
    return { bg: 'bg-gray-50', text: 'text-gray-600' };
  }

  const absReturn = Math.abs(returnValue);
  const isPositive = returnValue > 0;

  if (absReturn < 0.02) {
    return {
      bg: isPositive ? 'bg-green-50' : 'bg-red-50',
      text: isPositive ? 'text-green-600' : 'text-red-600'
    };
  } else if (absReturn < 0.05) {
    return {
      bg: isPositive ? 'bg-green-100' : 'bg-red-100',
      text: isPositive ? 'text-green-600' : 'text-red-600'
    };
  } else if (absReturn < 0.10) {
    return {
      bg: isPositive ? 'bg-green-200' : 'bg-red-200',
      text: isPositive ? 'text-green-700' : 'text-red-700'
    };
  } else if (absReturn < 0.15) {
    return {
      bg: isPositive ? 'bg-green-300' : 'bg-red-300',
      text: isPositive ? 'text-green-800' : 'text-red-800'
    };
  } else {
    return {
      bg: isPositive ? 'bg-green-400' : 'bg-red-400',
      text: isPositive ? 'text-green-900' : 'text-red-900'
    };
  }
}

function formatReturn(value: number): string {
  return `${(value * 100).toFixed(1)}%`;
}

export function MonthlyHeatmap({ data }: MonthlyHeatmapProps) {
  if (!data || data.length === 0) {
    return (
      <div className="w-full p-8 text-center text-gray-500">
        No monthly return data available
      </div>
    );
  }

  const years = Array.from(new Set(data.map(d => d.year))).sort((a, b) => a - b);

  const returnMap = new Map<string, number>();
  data.forEach(item => {
    returnMap.set(`${item.year}-${item.month}`, item.return);
  });

  const yearlyTotals = new Map<number, number>();
  years.forEach(year => {
    let yearTotal = 1.0; // Compound returns multiplicatively
    for (let month = 1; month <= 12; month++) {
      const monthReturn = returnMap.get(`${year}-${month}`);
      if (monthReturn !== undefined) {
        yearTotal *= (1 + monthReturn);
      }
    }
    yearlyTotals.set(year, yearTotal - 1);
  });

  return (
    <div className="w-full overflow-x-auto">
      <h3 className="text-lg font-semibold mb-4 text-gray-800">월별 수익률</h3>
      <table className="w-full border-collapse">
        <thead>
          <tr>
            <th className="border border-gray-300 bg-gray-100 px-3 py-2 text-sm font-semibold text-gray-700">
              월
            </th>
            {years.map(year => (
              <th
                key={year}
                className="border border-gray-300 bg-gray-100 px-3 py-2 text-sm font-semibold text-gray-700"
              >
                {year}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {MONTH_LABELS.map((label, index) => {
            const month = index + 1;
            return (
              <tr key={month}>
                <td className="border border-gray-300 bg-gray-50 px-3 py-2 text-sm font-medium text-gray-700">
                  {label}
                </td>
                {years.map(year => {
                  const returnValue = returnMap.get(`${year}-${month}`);
                  if (returnValue === undefined) {
                    return (
                      <td
                        key={`${year}-${month}`}
                        className="border border-gray-300 bg-white px-3 py-2 text-center text-sm text-gray-400"
                      >
                        -
                      </td>
                    );
                  }

                  const { bg, text } = getColorForReturn(returnValue);
                  return (
                    <td
                      key={`${year}-${month}`}
                      className={`border border-gray-300 px-3 py-2 text-center text-sm font-medium ${bg} ${text} transition-colors hover:opacity-80 cursor-default`}
                      title={`${year}년 ${month}월: ${formatReturn(returnValue)}`}
                    >
                      {formatReturn(returnValue)}
                    </td>
                  );
                })}
              </tr>
            );
          })}
          <tr className="border-t-2 border-gray-400">
            <td className="border border-gray-300 bg-gray-200 px-3 py-2 text-sm font-bold text-gray-800">
              연간
            </td>
            {years.map(year => {
              const yearTotal = yearlyTotals.get(year);
              if (yearTotal === undefined) {
                return (
                  <td
                    key={`total-${year}`}
                    className="border border-gray-300 bg-gray-100 px-3 py-2 text-center text-sm text-gray-400"
                  >
                    -
                  </td>
                );
              }

              const { bg, text } = getColorForReturn(yearTotal);
              return (
                <td
                  key={`total-${year}`}
                  className={`border border-gray-300 px-3 py-2 text-center text-sm font-bold ${bg} ${text}`}
                  title={`${year}년 연간 수익률: ${formatReturn(yearTotal)}`}
                >
                  {formatReturn(yearTotal)}
                </td>
              );
            })}
          </tr>
        </tbody>
      </table>
    </div>
  );
}
