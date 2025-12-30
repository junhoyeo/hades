'use client';

import { StrategiesTable } from '@/components/tables';

export default function Home() {
  return (
    <main className="min-h-screen p-8">
      <h1 className="text-3xl font-bold mb-8">Hades Backtest Dashboard</h1>
      <StrategiesTable />
    </main>
  );
}
