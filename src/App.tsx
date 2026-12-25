import { useEffect, useMemo, useState } from 'react';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import {
  Activity, Archive, ArrowDownToLine, ArrowRight, BarChart3, Check, ChevronRight,
  CircleHelp, Copy, File, FileAudio, FileText, Folder, FolderOpen, HardDrive,
  Image, Layers3, LayoutDashboard, LoaderCircle, LockKeyhole, Moon, Search,
  Settings as SettingsIcon, ShieldCheck, Sparkles, Sun, Video, WandSparkles, Workflow,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { categories, categoryColors, formatBytes } from './types';
import type { Category, ScanProgress, ScanResult, ScannedFile } from './types';
import { DuplicateFinder } from './DuplicateFinder';
import { useDuplicateFinder } from './useDuplicateFinder';

type Page = 'Overview' | 'My Files' | 'Smart Cleanup' | 'Duplicates' | 'Storage Map' | 'Automation' | 'Settings';
const navigation: { name: Page; icon: LucideIcon }[] = [
  { name: 'Overview', icon: LayoutDashboard }, { name: 'My Files', icon: Folder },
  { name: 'Smart Cleanup', icon: Sparkles }, { name: 'Duplicates', icon: Copy },
  { name: 'Storage Map', icon: BarChart3 }, { name: 'Automation', icon: Workflow },
  { name: 'Settings', icon: SettingsIcon },
];
const categoryIcons: Record<Category, LucideIcon> = {
  Documents: FileText, Images: Image, Videos: Video, Audio: FileAudio,
  Archives: Archive, Installers: ArrowDownToLine, Other: File,
};
const desktop = isTauri();
const sampleData: [string, Category, number][] = [
  ['Project notes.pdf', 'Documents', 2380000], ['Budget 2026.xlsx', 'Documents', 880000],
  ['Landscape.jpg', 'Images', 12400000], ['Design export.png', 'Images', 7800000],
  ['Demo reel.mp4', 'Videos', 84000000], ['Interview.wav', 'Audio', 18500000],
  ['Resources.zip', 'Archives', 16000000], ['Setup.msi', 'Installers', 21000000],
  ['Notes.txt', 'Documents', 17000], ['Screenshot.png', 'Images', 4200000],
];
function sampleResult(): ScanResult {
  const files: ScannedFile[] = sampleData.map(([name, category, size], i) => ({
    name, category, size, path: 'Sample workspace/' + name, modified: Date.now() - i * 86400000,
  }));
  return { root: 'Sample workspace', files, totalBytes: files.reduce((s, f) => s + f.size, 0), skipped: 0, cancelled: false, elapsedMs: 42 };
}
function FolderArt() {
  return <svg className="folder-art" viewBox="0 0 360 200" fill="none" aria-hidden="true">
    <defs>
      <linearGradient id="folderFront" x1="75" y1="80" x2="263" y2="175" gradientUnits="userSpaceOnUse"><stop stopColor="#92F6D3"/><stop offset="1" stopColor="#28AE83"/></linearGradient>
      <linearGradient id="folderBack" x1="90" y1="37" x2="244" y2="141" gradientUnits="userSpaceOnUse"><stop stopColor="#59D6AA"/><stop offset="1" stopColor="#168564"/></linearGradient>
      <linearGradient id="sheet" x1="132" y1="32" x2="224" y2="125" gradientUnits="userSpaceOnUse"><stop stopColor="#E1FFF3"/><stop offset="1" stopColor="#6FD8B1"/></linearGradient>
      <filter id="shadow" x="30" y="12" width="300" height="186" filterUnits="userSpaceOnUse"><feGaussianBlur stdDeviation="9"/></filter>
    </defs>
    <ellipse cx="187" cy="170" rx="112" ry="12" fill="#062C24" opacity=".45" filter="url(#shadow)"/>
    <g transform="rotate(-8 177 105)">
      <path d="M75 64c0-7 5-12 12-12h55l13 13h99c8 0 13 5 13 13v63c0 8-5 13-13 13H88c-8 0-13-5-13-13V64Z" fill="url(#folderBack)" stroke="#77E4BC" strokeWidth="1.5"/>
      <rect x="113" y="39" width="107" height="101" rx="8" fill="#42A783" transform="rotate(8 113 39)"/>
      <path d="M132 28h73l21 22v71a7 7 0 0 1-7 7h-87a7 7 0 0 1-7-7V35a7 7 0 0 1 7-7Z" fill="url(#sheet)" stroke="#C1FFE5"/>
      <path d="M205 28v16a6 6 0 0 0 6 6h15" fill="#59C69F"/>
      <path d="M142 62h55M142 73h63M142 84h45" stroke="#349C77" strokeWidth="4" strokeLinecap="round" opacity=".65"/>
      <path d="M70 95c-2-8 3-13 11-13h178c9 0 14 6 12 14l-11 53c-2 8-7 12-15 12H91c-8 0-13-5-15-13L70 95Z" fill="url(#folderFront)" stroke="#A3F8D8" strokeWidth="1.5"/>
      <path d="M84 94h166" stroke="#CAFFE9" strokeWidth="2" opacity=".55" strokeLinecap="round"/>
    </g>
    <g transform="translate(263 35) rotate(12)"><rect width="34" height="34" rx="10" fill="#1C7259" stroke="#66D7AE"/><path d="m10 17 5 5 10-11" stroke="#A4F5D4" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round"/></g>
    <path d="M56 58v10m-5-5h10M306 110v12m-6-6h12" stroke="#83E7BD" strokeWidth="2" strokeLinecap="round" opacity=".8"/>
    <circle cx="78" cy="36" r="2" fill="#91EBC6"/><circle cx="292" cy="151" r="2" fill="#91EBC6"/>
  </svg>;
}
function App() {
  const finder = useDuplicateFinder();
  const [page, setPage] = useState<Page>('Overview');
  const [result, setResult] = useState<ScanResult | null>(null);
  const [sample, setSample] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<ScanProgress>({ count: 0, bytes: 0 });
  const [error, setError] = useState('');
  const [theme, setTheme] = useState<'dark' | 'light'>(() => localStorage.getItem('dropzone-theme') === 'light' ? 'light' : 'dark');
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<Category | 'All'>('All');
  const [history, setHistory] = useState<{ root: string; date: number; count: number; sample: boolean }[]>([]);
  useEffect(() => { document.documentElement.dataset.theme = theme; localStorage.setItem('dropzone-theme', theme); }, [theme]);
  useEffect(() => {
    if (!desktop) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<ScanProgress>('scan-progress', e => setProgress(e.payload)).then(fn => {
      if (disposed) fn(); else unlisten = fn;
    });
    return () => { disposed = true; unlisten?.(); };
  }, []);
  function record(data: ScanResult, isSample: boolean) {
    finder.reset();
    setResult(data); setSample(isSample);
    setHistory(h => [{ root: data.root, date: Date.now(), count: data.files.length, sample: isSample }, ...h].slice(0, 10));
  }
  async function chooseFolder() {
    if (busy || finder.phase === 'scanning') return;
    setError('');
    if (!desktop) { setError('Folder scanning is available in the desktop app. You can explore the sample workspace here.'); return; }
    try {
      setBusy(true); setProgress({ count: 0, bytes: 0 });
      const data = await invoke<ScanResult | null>('scan_selected_folder');
      if (!data) return;
      record(data, false); setPage('Overview');
    } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  async function cancelScan() {
    try { await invoke('cancel_scan'); } catch (e) { setError(String(e)); }
  }
  function loadSample() { setError(''); record(sampleResult(), true); setPage('Overview'); }
  const distribution = useMemo(() => categories.map(category => {
    const files = result?.files.filter(f => f.category === category) ?? [];
    return { category, count: files.length, bytes: files.reduce((s, f) => s + f.size, 0) };
  }), [result]);
  const largest = useMemo(() => [...(result?.files ?? [])].sort((a, b) => b.size - a.size).slice(0, 5), [result]);
  const visibleFiles = useMemo(() => (result?.files ?? []).filter(f =>
    (filter === 'All' || f.category === filter) && f.name.toLowerCase().includes(query.toLowerCase())
  ), [result, filter, query]);
  let offset = 0;
  const gradient = distribution.filter(d => d.bytes > 0).map(d => {
    const start = offset; offset += d.bytes / (result?.totalBytes || 1) * 100;
    return `${categoryColors[d.category]} ${start}% ${offset}%`;
  }).join(', ');
  const stats = [
    { label: 'Files analyzed', value: result ? result.files.length.toLocaleString('en-US') : '—', icon: Layers3, tone: 'mint', hint: 'Across selected folder' },
    { label: 'Analyzed size', value: result ? formatBytes(result.totalBytes) : '—', icon: HardDrive, tone: 'blue', hint: 'Total file size' },
    { label: 'File categories', value: result ? String(distribution.filter(d => d.count).length) : '—', icon: Archive, tone: 'violet', hint: 'Detected file types' },
    { label: 'Scan time', value: result ? `${(result.elapsedMs / 1000).toFixed(1)} s` : '—', icon: Activity, tone: 'amber', hint: 'Last analysis' },
  ];
  const currentIcon = navigation.find(n => n.name === page)!.icon;
  const CurrentIcon = currentIcon;
  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><div className="brand-mark"><Layers3 size={23} strokeWidth={2.2}/></div><div><strong>DROPZONE</strong><span>File organizer</span></div></div>
      <div className="nav-caption">WORKSPACE</div>
      <nav aria-label="Main navigation">{navigation.map(({ name, icon: Icon }) =>
        <button key={name} className={page === name ? 'nav-item active' : 'nav-item'} onClick={() => { setPage(name); setError(''); }}>
          <Icon size={19} strokeWidth={1.8}/><span>{name}</span>{page === name && <ChevronRight className="nav-arrow" size={15}/>}
        </button>
      )}</nav>
      <div className="sidebar-bottom"><div className="privacy-card"><div className="privacy-icon"><ShieldCheck size={19}/></div><div><strong>Local processing</strong><span>Your files stay here</span></div></div>
        <div className="version"><span className="status-dot"/> DROPZONE v0.1.0</div></div>
    </aside>
    <main className="main">
      <header className="topbar"><div className="breadcrumb"><CurrentIcon size={17}/><span>Workspace</span><ChevronRight size={14}/><strong>{page}</strong></div>
        <div className="top-status"><span className="status-dot"/> Local workspace</div></header>
      <div className="content">
        <div className="page-heading"><div><div className="eyebrow">WORKSPACE / {page.toUpperCase()}</div><h1>{page === 'Duplicates' ? 'Duplicate Finder' : page}</h1>
          <p>{page === 'Overview' ? 'A clear view of your files and storage.' : page === 'My Files' ? 'Browse files from your latest analysis.' : page === 'Duplicates' ? 'Find files with matching content in your analyzed folder.' : page === 'Storage Map' ? 'Explore how your analyzed space is distributed.' : page === 'Settings' ? 'Manage your workspace preferences.' : 'Tools for a more organized workspace.'}</p></div>
          {page === 'Overview' && <button className="outline-button" disabled={busy || finder.phase === 'scanning'} onClick={chooseFolder}><FolderOpen size={17}/> Choose folder</button>}
        </div>
        {error && <div className="notice" role="alert">{error}</div>}
        {busy && <div className="scan-banner" role="status"><LoaderCircle className="spin" size={19}/><span>Scanning… {progress.count.toLocaleString()} files · {formatBytes(progress.bytes)}</span><button onClick={cancelScan}>Stop scan</button></div>}
        {finder.phase === 'scanning' && page !== 'Duplicates' && <div className="scan-banner" role="status"><LoaderCircle className="spin" size={19}/><span>Duplicate scan in progress</span><button onClick={() => setPage('Duplicates')}>View progress</button></div>}
        {sample && <div className="sample-banner">Sample workspace · Example data only <button onClick={() => { setResult(null); setSample(false); }}>Clear sample</button></div>}
        {result && !sample && (result.cancelled || result.skipped > 0) && <div className="notice">
          {result.cancelled ? 'Scan stopped. Showing the files found so far. ' : ''}
          {result.skipped > 0 ? `${result.skipped} entries could not be read.` : ''}
        </div>}
        {page === 'Overview' && <>
          <section className="hero"><div className="hero-grid"/><div className="hero-copy"><div className="hero-kicker"><span/> LOCAL FILE ANALYSIS</div>
            <h2>{result ? 'Your workspace at a glance.' : 'Your files, in focus.'}</h2>
            <p>{result ? 'Explore the results of your latest folder scan below.' : 'Select a folder to discover what’s taking up space on your computer.'}</p>
            <div className="hero-actions"><button className="primary-button" disabled={busy || finder.phase === 'scanning'} onClick={chooseFolder}><FolderOpen size={18}/>{result ? 'Scan another folder' : 'Analyze a folder'}<ArrowRight size={16}/></button>
              {!result && <button className="text-button" onClick={loadSample}>Explore sample <ArrowRight size={14}/></button>}</div></div><FolderArt/>
          </section>
          <div className="section-title"><h2>At a glance</h2><span>{result ? 'Latest analysis' : 'No scan yet'}</span></div>
          <div className="stats-grid">{stats.map(({ label, value, icon: Icon, tone, hint }) => <article className="stat-card" key={label}>
            <div className={`stat-icon ${tone}`}><Icon size={20}/></div><div className="stat-label">{label}</div><div className="stat-value">{value}</div><div className="stat-hint">{hint}</div>
          </article>)}</div>
          <div className="panels">
            <section className="panel distribution"><div className="panel-heading"><div><h2>File distribution</h2><p>Breakdown by file category</p></div><BarChart3 size={19}/></div>
              <div className="distribution-body"><div className="donut" style={{ background: gradient ? `conic-gradient(${gradient})` : undefined }}><div><strong>{result ? result.files.length.toLocaleString('en-US') : '—'}</strong><span>files</span></div></div>
                <div className="legend">{distribution.map(d => <div key={d.category}><span className="legend-dot" style={{ background: categoryColors[d.category] }}/><span>{d.category}</span><strong>{result ? d.count : '—'}</strong></div>)}</div></div>
            </section>
            <section className="panel activity"><div className="panel-heading"><div><h2>Recent activity</h2><p>Your current session</p></div><Activity size={19}/></div>
              {history.length ? <div className="activity-list">{history.slice(0, 3).map((h, i) => <div className="activity-row" key={h.date + ':' + i}><div className="activity-icon"><Check size={16}/></div><div><strong>{h.sample ? 'Sample loaded' : 'Analysis completed'}</strong><span title={h.root}>{h.root} · {h.count} files</span></div></div>)}</div> :
                <div className="empty-activity"><div className="empty-icon"><Activity size={22}/></div><strong>No activity yet</strong><span>Your completed scans will appear here.</span></div>}
            </section>
          </div>
        </>}
        {page === 'My Files' && <section className="panel full-panel">
          <div className="panel-heading"><div><h2>File browser</h2><p>{result ? result.root : 'Analyze a folder to browse its files.'}</p></div><button className="outline-button" onClick={chooseFolder} disabled={busy || finder.phase === 'scanning'}><FolderOpen size={16}/> Choose folder</button></div>
          <div className="filters"><label className="search-field"><Search size={17}/><input placeholder="Search file names" value={query} onChange={e => setQuery(e.target.value)}/></label>
            <select value={filter} onChange={e => setFilter(e.target.value as Category | 'All')}><option>All</option>{categories.map(c => <option key={c}>{c}</option>)}</select></div>
          <div className="file-table"><div className="table-head"><span>Name</span><span>Category</span><span>Size</span></div>
            {visibleFiles.slice(0, 1000).map(f => { const Icon = categoryIcons[f.category]; return <div className="file-row" key={f.path}><span title={f.path}><Icon size={17} style={{color: categoryColors[f.category]}}/>{f.name}</span><span>{f.category}</span><span>{formatBytes(f.size)}</span></div>; })}
            {!visibleFiles.length && <div className="empty-message">No matching files to display.</div>}
            {visibleFiles.length > 1000 && <div className="empty-message">Showing the first 1,000 matches. Narrow your search to see more.</div>}
          </div></section>}
        {page === 'Storage Map' && <section className="panel full-panel"><div className="panel-heading"><div><h2>Storage by category</h2><p>Share of analyzed file size</p></div><BarChart3 size={20}/></div>
          {result ? <><div className="storage-bar">{distribution.filter(d => d.bytes).map(d => <div key={d.category} title={d.category} style={{flex: d.bytes, background: categoryColors[d.category]}}/>)}</div>
            <div className="storage-list">{distribution.map(d => <div key={d.category}><span className="legend-dot" style={{background: categoryColors[d.category]}}/><span>{d.category}</span><strong>{formatBytes(d.bytes)}</strong></div>)}</div>
            <h2 className="subheading">Largest files</h2>{largest.map(f => <div className="largest-row" key={f.path}><File size={16}/><span title={f.path}>{f.name}</span><strong>{formatBytes(f.size)}</strong></div>)}</> :
            <div className="empty-message">Analyze a folder to view its storage breakdown. <button className="inline-link" onClick={chooseFolder}>Choose folder</button></div>}
        </section>}
        {page === 'Duplicates' && <DuplicateFinder folder={result?.root ?? null} sample={sample} incomplete={result?.cancelled ?? false}
          finder={finder} overview={() => setPage('Overview')} desktop={desktop} folderBusy={busy}/>}
        {(['Smart Cleanup', 'Automation'] as Page[]).includes(page) && <section className="panel feature-panel">
          <div className="feature-icon"><CurrentIcon size={27}/></div><div className="eyebrow">PLANNED FEATURE</div><h2>{page}</h2>
          <p>{page === 'Smart Cleanup' ? 'Reviewable organization suggestions are planned for a later milestone.' : 'Previewable file organization rules are planned for a later milestone.'}</p>
          <button className="outline-button" onClick={() => setPage('Overview')}>Back to overview <ArrowRight size={16}/></button>
        </section>}
        {page === 'Settings' && <section className="panel full-panel"><div className="panel-heading"><div><h2>Appearance</h2><p>Choose your preferred color theme.</p></div><SettingsIcon size={20}/></div>
          <div className="theme-options"><button className={theme === 'dark' ? 'theme-option selected' : 'theme-option'} onClick={() => setTheme('dark')}><Moon size={18}/> Dark {theme === 'dark' && <Check size={16}/>}</button>
          <button className={theme === 'light' ? 'theme-option selected' : 'theme-option'} onClick={() => setTheme('light')}><Sun size={18}/> Light {theme === 'light' && <Check size={16}/>}</button></div>
          <div className="settings-note"><LockKeyhole size={17}/> File analysis runs locally on your device.</div></section>}
        <footer><span><LockKeyhole size={14}/> Private by design</span><span><CircleHelp size={14}/> Prototype · Milestone 1</span></footer>
      </div>
    </main>
  </div>;
}
export default App;
