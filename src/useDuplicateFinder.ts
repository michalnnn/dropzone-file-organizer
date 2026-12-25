import { useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { DuplicateProgress, DuplicateResult } from './duplicateTypes';

type Phase = 'idle' | 'scanning' | 'completed' | 'cancelled' | 'failed';
export function useDuplicateFinder() {
  const [phase, setPhase] = useState<Phase>('idle');
  const [progress, setProgress] = useState<DuplicateProgress | null>(null);
  const [result, setResult] = useState<DuplicateResult | null>(null);
  const [error, setError] = useState('');
  const active = useRef(false);

  function reset() {
    if (active.current) return;
    setPhase('idle'); setProgress(null); setResult(null); setError('');
  }
  async function start() {
    if (active.current) return;
    active.current = true;
    setPhase('scanning'); setProgress(null); setResult(null); setError('');
    let unlisten: (() => void) | undefined;
    try {
      // Subscribe before invoking so even very short scans have progress events.
      unlisten = await listen<DuplicateProgress>('duplicate-progress', event => setProgress(event.payload));
      const data = await invoke<DuplicateResult>('find_duplicates');
      setResult(data);
      setPhase(data.cancelled ? 'cancelled' : 'completed');
    } catch (e) {
      setError(String(e)); setPhase('failed');
    } finally {
      unlisten?.(); active.current = false;
    }
  }
  async function cancel() {
    if (!active.current) return;
    try { await invoke('cancel_duplicate_scan'); }
    catch (e) { setError(String(e)); }
  }
  return { phase, progress, result, error, start, cancel, reset };
}
export type DuplicateFinderState = ReturnType<typeof useDuplicateFinder>;
