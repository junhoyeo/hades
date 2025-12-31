'use client';

import { useState, useEffect, useCallback } from 'react';
import { BacktestConfig } from '@/lib/types';

const STORAGE_KEY = 'hades_saved_configs';

export interface SavedConfig {
  name: string;
  config: BacktestConfig;
  createdAt: string;
}

interface SavedConfigsMap {
  [name: string]: SavedConfig;
}

export function useConfigStorage() {
  const [savedConfigs, setSavedConfigs] = useState<SavedConfig[]>([]);

  useEffect(() => {
    try {
      const stored = localStorage.getItem(STORAGE_KEY);
      if (stored) {
        const configsMap: SavedConfigsMap = JSON.parse(stored);
        const configs = Object.values(configsMap).sort(
          (a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
        );
        setSavedConfigs(configs);
      }
    } catch (error) {
      console.error('Failed to load saved configs:', error);
    }
  }, []);

  const saveConfig = useCallback((name: string, config: BacktestConfig) => {
    if (typeof window === 'undefined') return;
    
    if (!name.trim()) {
      throw new Error('Config name cannot be empty');
    }

    try {
      const stored = localStorage.getItem(STORAGE_KEY);
      const configsMap: SavedConfigsMap = stored ? JSON.parse(stored) : {};

      const newConfig: SavedConfig = {
        name: name.trim(),
        config,
        createdAt: new Date().toISOString(),
      };

      configsMap[name.trim()] = newConfig;
      localStorage.setItem(STORAGE_KEY, JSON.stringify(configsMap));

      const configs = Object.values(configsMap).sort(
        (a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
      );
      setSavedConfigs(configs);
    } catch (error) {
      console.error('Failed to save config:', error);
      throw error;
    }
  }, []);

  const loadConfig = useCallback((name: string): BacktestConfig | undefined => {
    try {
      const stored = localStorage.getItem(STORAGE_KEY);
      if (!stored) return undefined;

      const configsMap: SavedConfigsMap = JSON.parse(stored);
      return configsMap[name]?.config;
    } catch (error) {
      console.error('Failed to load config:', error);
      return undefined;
    }
  }, []);

  const removeConfig = useCallback((name: string) => {
    if (typeof window === 'undefined') return;
    
    try {
      const stored = localStorage.getItem(STORAGE_KEY);
      if (!stored) return;

      const configsMap: SavedConfigsMap = JSON.parse(stored);
      delete configsMap[name];
      localStorage.setItem(STORAGE_KEY, JSON.stringify(configsMap));

      const configs = Object.values(configsMap).sort(
        (a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
      );
      setSavedConfigs(configs);
    } catch (error) {
      console.error('Failed to remove config:', error);
      throw error;
    }
  }, []);

  const exportAsJson = useCallback(() => {
    if (typeof window === 'undefined') return;
    
    try {
      const stored = localStorage.getItem(STORAGE_KEY);
      if (!stored) {
        alert('저장된 설정이 없습니다.');
        return;
      }

      const blob = new Blob([stored], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `hades-configs-${new Date().toISOString().split('T')[0]}.json`;
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
    } catch (error) {
      console.error('Failed to export configs:', error);
      alert('설정 내보내기에 실패했습니다.');
    }
  }, []);

  const importFromJson = useCallback(async (file: File): Promise<void> => {
    if (typeof window === 'undefined') return;
    
    try {
      const text = await file.text();
      const importedMap: SavedConfigsMap = JSON.parse(text);

      if (typeof importedMap !== 'object' || importedMap === null) {
        throw new Error('Invalid config file format');
      }

      const stored = localStorage.getItem(STORAGE_KEY);
      const existingMap: SavedConfigsMap = stored ? JSON.parse(stored) : {};
      const mergedMap = { ...existingMap, ...importedMap };

      localStorage.setItem(STORAGE_KEY, JSON.stringify(mergedMap));

      const configs = Object.values(mergedMap).sort(
        (a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
      );
      setSavedConfigs(configs);

      alert(`${Object.keys(importedMap).length}개의 설정을 불러왔습니다.`);
    } catch (error) {
      console.error('Failed to import configs:', error);
      alert('설정 가져오기에 실패했습니다. 파일 형식을 확인해주세요.');
      throw error;
    }
  }, []);

  return {
    savedConfigs,
    saveConfig,
    loadConfig,
    removeConfig,
    exportAsJson,
    importFromJson,
  };
}
