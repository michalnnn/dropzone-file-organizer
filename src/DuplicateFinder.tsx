import { useId, useMemo, useState } from 'react';
import { ChevronDown, Copy, FolderOpen, LoaderCircle, Search, X } from 'lucide-react';
import type { DuplicateGroup, DuplicateProgress } from './duplicateTypes';
import type { DuplicateFinderState } from './useDuplicateFinder';
import { formatBytes } from './types';

const stageLabels: Record<DuplicateProgress['stage'], string> = {
  discovering: 'Discovering files', grouping: 'Grouping by size', hashing: 'Hashing candidates',
  comparing: 'Comparing hashes', completed: 'Completed', cancelled: 'Cancelled',
};

function GroupCard({ group }: { group: DuplicateGroup }) {
  const [expanded, setExpanded] = useState(false);
  const [limit, setLimit] = useState(200);
  const id = useId();
  const firstName = group.files[0]?.name ?? 'Duplicate files';
  return <article className="duplicate-card">
    <button className="duplicate-card-toggle" aria-expanded={expanded} aria-controls={id} onClick={() => setExpanded(!expanded)}>
      <span className="duplicate-icon"><Copy size={18}/></span>
      <span className="duplicate-card-title"><strong>{firstName}</strong>
        <span>{formatBytes(group.size)} each · {group.copyCount.toLocaleString()} copies</span></span>
      <ChevronDown size={18} className={expanded ? 'chevron-open' : ''}/>
    </button>
    {expanded && <div className="duplicate-card-body" id={id}>
      <div className="fingerprint"><span>SHA-256</span><code>{group.sha256}</code></div>
      <p className="duplicate-path-heading">File paths</p>
      <ul className="duplicate-paths">{group.files.slice(0, limit).map((file, i) =>
        <li key={file.path + ':' + i}><strong>{file.name}</strong><span>{file.path}</span></li>)}</ul>
      {limit < group.files.length && <button className="outline-button" onClick={() => setLimit(n => n + 200)}>Show more paths</button>}
    </div>}
  </article>;
}

function ProgressPanel({ progress, cancel }: { progress: DuplicateProgress | null; cancel: () => void }) {
  const hashing = progress?.stage === 'hashing';
  const total = progress?.totalBytesToHash || progress?.candidateFiles || 0;
  const done = progress?.totalBytesToHash ? progress.bytesHashed : progress?.filesHashed ?? 0;
  return <section className="panel duplicate-progress" aria-label="Duplicate scan progress">
    <div className="panel-heading"><div><h2 role="status">{progress ? stageLabels[progress.stage] : 'Starting scan'}</h2>
      <p>Files are read locally. You can cancel at any time.</p></div>
      <button className="outline-button" onClick={cancel} disabled={!progress || progress.stage === 'completed' || progress.stage === 'cancelled'}><X size={16}/> Cancel</button></div>
    <progress aria-label="Hashing progress" max={hashing && total ? total : 1}
      value={hashing && total ? Math.min(done, total) : undefined}/>
    <div className="progress-metrics">
      <span>Discovered <strong>{(progress?.filesDiscovered ?? 0).toLocaleString()}</strong></span>
      <span>Hashed <strong>{(progress?.filesHashed ?? 0).toLocaleString()} / {(progress?.candidateFiles ?? 0).toLocaleString()}</strong></span>
      <span>Data read <strong>{formatBytes(progress?.bytesHashed ?? 0)} / {formatBytes(progress?.totalBytesToHash ?? 0)}</strong></span>
      <span>Skipped <strong>{(progress?.filesSkipped ?? 0).toLocaleString()}</strong></span>
    </div>
    <p className="current-file" title={progress?.currentFile ?? undefined}>{progress?.currentFile ?? ' '}</p>
  </section>;
}

export function DuplicateFinder({ folder, sample, incomplete, finder, overview, desktop, folderBusy }: {
  folder: string | null; sample: boolean; incomplete: boolean; finder: DuplicateFinderState;
  overview: () => void; desktop: boolean; folderBusy: boolean;
}) {
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState<'size' | 'copies'>('size');
  const [minCopies, setMinCopies] = useState(2);
  const [largeFiles, setLargeFiles] = useState(false);
  const [limit, setLimit] = useState(50);
  const groups = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    return (finder.result?.groups ?? []).filter(group =>
      group.copyCount >= minCopies && (!largeFiles || group.size >= 100 * 1024 * 1024) &&
      (!needle || group.files.some(file => file.name.toLocaleLowerCase().includes(needle) || file.path.toLocaleLowerCase().includes(needle)))
    ).sort((a, b) => sort === 'size' ? b.size - a.size || b.copyCount - a.copyCount : b.copyCount - a.copyCount || b.size - a.size);
  }, [finder.result, query, sort, minCopies, largeFiles]);

  if (!folder || sample || incomplete || !desktop) return <section className="panel feature-panel">
    <div className="feature-icon"><FolderOpen size={24}/></div>
    <h2>{sample ? 'Sample data cannot be hashed' : incomplete ? 'Folder analysis was stopped' : 'Analyze a folder first'}</h2>
    <p>{sample ? 'Explore sample contains example metadata only. Choose a real folder in Overview to find duplicates.' :
      'Choose and analyze a real folder in Overview before starting Duplicate Finder.'}</p>
    <button className="outline-button" onClick={overview}>Go to Overview</button>
  </section>;

  const result = finder.result;
  return <>
    <section className="panel duplicate-header">
      <div><h2>Selected folder</h2><p className="selected-path" title={folder}>{folder}</p></div>
      <button className="primary-button" disabled={finder.phase === 'scanning' || folderBusy} onClick={() => { setLimit(50); void finder.start(); }}>
        {finder.phase === 'scanning' ? <LoaderCircle className="spin" size={16}/> : <Search size={16}/>}
        {finder.phase === 'scanning' ? 'Scanning' : 'Start scan'}
      </button>
    </section>
    {finder.phase === 'scanning' && <ProgressPanel progress={finder.progress} cancel={() => void finder.cancel()}/>}
    {finder.error && <div className="notice" role="alert">{finder.error}</div>}
    {finder.phase === 'cancelled' && <div className="panel empty-message" role="status">Scan cancelled. Start a new scan to see complete results.</div>}
    {finder.phase === 'failed' && <div className="panel empty-message">Scan failed. Check the message above and try again.</div>}
    {finder.phase === 'idle' && <div className="panel empty-message">Start a scan to compare file contents in this folder.</div>}
    {finder.phase === 'completed' && result && <>
      <div className="section-title"><h2>Results overview</h2><span>Latest duplicate scan</span></div>
      <div className="stats-grid">{[
        ['Duplicate groups', result.groups.length.toLocaleString()],
        ['Files in groups', result.duplicateFiles.toLocaleString()],
        ['Potential duplicate bytes', formatBytes(result.potentialDuplicateBytes)],
        ['Skipped items', result.filesSkipped.toLocaleString()],
      ].map(([label, value]) => <article className="stat-card" key={label}>
        <div className="stat-label">{label}</div><div className="stat-value">{value}</div>
      </article>)}</div>
      <p className="duplicate-note">Potential duplicate bytes count all but one copy per group. Actual recoverable space may differ.</p>
      {result.groups.length === 0 ? <div className="panel empty-message">No matching duplicate files were found in the readable, stable files.</div> :
        <section className="panel duplicate-results">
          <div className="panel-heading"><div><h2>Duplicate groups</h2><p>Expand a group to review its fingerprint and paths.</p></div></div>
          <div className="filters duplicate-filters">
            <label className="search-field"><Search size={17}/><input aria-label="Search names or paths" placeholder="Search names or paths" value={query} onChange={e => { setQuery(e.target.value); setLimit(50); }}/></label>
            <select aria-label="Sort groups" value={sort} onChange={e => setSort(e.target.value as 'size' | 'copies')}>
              <option value="size">File size</option><option value="copies">Copy count</option>
            </select>
            <select aria-label="Minimum copies" value={minCopies} onChange={e => { setMinCopies(Number(e.target.value)); setLimit(50); }}>
              <option value={2}>2+ copies</option><option value={3}>3+ copies</option><option value={5}>5+ copies</option><option value={10}>10+ copies</option>
            </select>
            <label className="large-filter"><input type="checkbox" checked={largeFiles} onChange={e => { setLargeFiles(e.target.checked); setLimit(50); }}/> 100 MB+</label>
          </div>
          <div className="duplicate-groups">{groups.slice(0, limit).map(group => <GroupCard key={group.sha256 + ':' + group.size} group={group}/>)}</div>
          {!groups.length && <div className="empty-message">No groups match these filters.</div>}
          {limit < groups.length && <button className="outline-button" onClick={() => setLimit(n => n + 50)}>Show more groups</button>}
        </section>}
    </>}
  </>;
}
