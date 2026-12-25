export type DuplicateStage = 'discovering' | 'grouping' | 'hashing' | 'comparing' | 'completed' | 'cancelled';
export interface DuplicateProgress {
  filesDiscovered: number;
  candidateFiles: number;
  filesHashed: number;
  filesSkipped: number;
  bytesHashed: number;
  totalBytesToHash: number;
  currentFile: string | null;
  stage: DuplicateStage;
}
export interface DuplicateFile { name: string; path: string }
export interface DuplicateGroup {
  sha256: string;
  size: number;
  copyCount: number;
  files: DuplicateFile[];
  potentialDuplicateBytes: number;
}
export interface DuplicateResult {
  groups: DuplicateGroup[];
  duplicateFiles: number;
  potentialDuplicateBytes: number;
  filesSkipped: number;
  cancelled: boolean;
}
