export type Category = 'Documents' | 'Images' | 'Videos' | 'Audio' | 'Archives' | 'Installers' | 'Other';
export interface ScannedFile {
  name: string;
  path: string;
  size: number;
  modified: number | null;
  category: Category;
}
export interface ScanResult {
  root: string;
  files: ScannedFile[];
  totalBytes: number;
  skipped: number;
  cancelled: boolean;
  elapsedMs: number;
}
export interface ScanProgress { count: number; bytes: number }
export const categories: Category[] = ['Documents', 'Images', 'Videos', 'Audio', 'Archives', 'Installers', 'Other'];
export const categoryColors: Record<Category, string> = {
  Documents: '#64a8f4', Images: '#ab8bea', Videos: '#e591b7', Audio: '#eab66c',
  Archives: '#58c5b1', Installers: '#89a0b7', Other: '#667781',
};
export function formatBytes(bytes: number): string {
  if (!bytes) return '0 B';
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), 4);
  return `${(bytes / 1024 ** index).toLocaleString('en-US', { maximumFractionDigits: index ? 1 : 0 })} ${['B', 'KB', 'MB', 'GB', 'TB'][index]}`;
}
