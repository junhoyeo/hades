import { useEffect, useRef, useState } from 'react';

interface BacktestProgress {
  job_id?: string;
  status: 'pending' | 'running' | 'completed' | 'failed';
  progress: number;
  message?: string;
}

// WebSocket message wrapper format from backend
interface WebSocketMessage {
  type: 'connected' | 'progress' | 'complete' | 'error';
  job_id: string;
  data?: BacktestProgress;
  error?: string;  // Some error responses use top-level error field
}

function getWebSocketUrl(jobId: string): string {
  const apiBase = process.env.NEXT_PUBLIC_API_URL || 'http://localhost:3001';
  const url = new URL(apiBase);
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
  // Append to existing path, don't overwrite
  const basePath = url.pathname.replace(/\/$/, '');  // Remove trailing slash if any
  url.pathname = `${basePath}/ws/backtest/${jobId}`;
  return url.toString();
}

export function useBacktestWebSocket(jobId: string | null) {
  const [progress, setProgress] = useState<BacktestProgress | null>(null);
  const [isConnected, setIsConnected] = useState(false);
  const wsRef = useRef<WebSocket | null>(null);
  
  useEffect(() => {
    if (!jobId) return;
    
    let isActive = true;
    
    const resetStateForNewJob = () => {
      setProgress(null);
      setIsConnected(false);
    };
    
    queueMicrotask(resetStateForNewJob);
    
    const wsUrl = getWebSocketUrl(jobId);
    const ws = new WebSocket(wsUrl);
    wsRef.current = ws;
    
    ws.onopen = () => {
      if (isActive) setIsConnected(true);
    };
    
    ws.onmessage = (event) => {
      if (!isActive) return;
      try {
        const message: WebSocketMessage = JSON.parse(event.data);
        
        switch (message.type) {
          case 'connected':
            console.log('WebSocket connected for job:', message.job_id);
            break;
          case 'progress':
            if (message.data && message.job_id === jobId) {
              setProgress(message.data);
            }
            break;
          case 'complete':
            if (message.data && message.job_id === jobId) {
              setProgress({ ...message.data, status: 'completed' });
            }
            break;
          case 'error': {
            if (message.job_id !== jobId) break;
            const errorMessage = message.data?.message || message.error || 'Unknown error';
            console.error('Backtest error:', errorMessage);
            setProgress({
              status: 'failed',
              progress: 0,
              message: errorMessage
            });
            break;
          }
        }
      } catch (e) {
        console.error('Failed to parse WebSocket message:', e);
        if (isActive) {
          setProgress({
            status: 'failed',
            progress: 0,
            message: '서버 응답 파싱 실패'
          });
        }
      }
    };
    
    ws.onclose = () => {
      if (isActive) setIsConnected(false);
    };
    
    ws.onerror = (error) => {
      console.error('WebSocket error:', error);
      if (isActive) setIsConnected(false);
    };
    
    return () => {
      isActive = false;  // Prevent setState after unmount
      ws.close();
    };
  }, [jobId]);
  
  return { progress, isConnected };
}
