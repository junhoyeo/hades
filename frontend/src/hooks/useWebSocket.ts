import { useEffect, useRef, useState } from 'react';

interface BacktestProgress {
  job_id: string;
  status: string;
  progress: number;
  message?: string;
}

export function useBacktestWebSocket(jobId: string | null) {
  const [progress, setProgress] = useState<BacktestProgress | null>(null);
  const [isConnected, setIsConnected] = useState(false);
  const wsRef = useRef<WebSocket | null>(null);
  
  useEffect(() => {
    if (!jobId) return;
    
    const wsUrl = `ws://localhost:3001/ws/backtest/${jobId}`;
    const ws = new WebSocket(wsUrl);
    wsRef.current = ws;
    
    ws.onopen = () => {
      setIsConnected(true);
    };
    
    ws.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data) as BacktestProgress;
        setProgress(data);
      } catch (e) {
        console.error('Failed to parse WebSocket message:', e);
      }
    };
    
    ws.onclose = () => {
      setIsConnected(false);
    };
    
    ws.onerror = (error) => {
      console.error('WebSocket error:', error);
    };
    
    return () => {
      ws.close();
    };
  }, [jobId]);
  
  return { progress, isConnected };
}
