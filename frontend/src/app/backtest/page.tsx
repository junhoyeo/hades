import { BacktestConfigForm } from '@/components/forms';

export default function BacktestPage() {
  return (
    <main className="min-h-screen p-8 bg-gray-50">
      <div className="max-w-4xl mx-auto">
        <h1 className="text-3xl font-bold mb-8">커스텀 백테스트</h1>
        <BacktestConfigForm />
      </div>
    </main>
  );
}
