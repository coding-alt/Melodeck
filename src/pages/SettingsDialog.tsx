import { useEffect, useState } from "react";
import {
  Captions,
  Check,
  ChevronRight,
  Database,
  Download,
  FolderOpen,
  HardDrive,
  Info,
  Monitor,
  Moon,
  Palette,
  RotateCcw,
  Search,
  ShieldCheck,
  Sun,
  Trash2,
  X,
} from "lucide-react";
import * as api from "../lib/api";
import { useAppStore } from "../store/appStore";
import type { SourceId, Settings } from "../types";

type SettingsTab = "search" | "download" | "playback" | "appearance" | "about";

const tabs: { id: SettingsTab; label: string; icon: React.ReactNode }[] = [
  { id: "search", label: "搜索与音源", icon: <Search size={17} /> },
  { id: "download", label: "下载与文件", icon: <Download size={17} /> },
  { id: "playback", label: "播放与歌词", icon: <Captions size={17} /> },
  { id: "appearance", label: "外观与数据", icon: <Palette size={17} /> },
  { id: "about", label: "关于音栈", icon: <Info size={17} /> },
];

export function SettingsDialog() {
  const open = useAppStore((state) => state.settingsOpen);
  const setOpen = useAppStore((state) => state.setSettingsOpen);
  const settings = useAppStore((state) => state.settings);
  const sources = useAppStore((state) => state.sources);
  const paths = useAppStore((state) => state.paths);
  const appVersion = useAppStore((state) => state.appVersion);
  const replaceSettings = useAppStore((state) => state.replaceSettings);
  const resetAllSettings = useAppStore((state) => state.resetAllSettings);
  const askConfirm = useAppStore((state) => state.askConfirm);
  const showSnackbar = useAppStore((state) => state.showSnackbar);

  const [tab, setTab] = useState<SettingsTab>("search");
  const [draft, setDraft] = useState<Settings>(settings);

  useEffect(() => {
    if (open) {
      setDraft(useAppStore.getState().settings);
      setTab("search");
    }
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, setOpen]);

  if (!open) return null;
  const patch = (next: Partial<Settings>) => setDraft((current) => ({ ...current, ...next }));
  const resolvedOut = draft.outdir || paths.defaultOutDir;
  const resolvedCache = draft.cachedir || paths.defaultCacheDir;

  const pickOutDir = async () => {
    const picked = await api.pickDirectory(resolvedOut);
    if (picked) patch({ outdir: picked });
  };
  const pickCacheDir = async () => {
    const picked = await api.pickDirectory(resolvedCache);
    if (picked) patch({ cachedir: picked });
  };

  const toggleSource = (id: SourceId) => {
    patch({
      sources: draft.sources.includes(id) ? draft.sources.filter((source) => source !== id) : [...draft.sources, id],
      sourcesSet: true,
    });
  };

  const resetDraft = () => {
    askConfirm({
      title: "恢复默认设置",
      body: "下载目录、主题、音源选择、并行数和歌词设置都会恢复默认；本地历史与已下载文件不会删除。",
      confirmLabel: "恢复默认",
      danger: true,
      onConfirm: async () => {
        await resetAllSettings();
        setDraft(useAppStore.getState().settings);
      },
    });
  };

  const clearCache = () => {
    askConfirm({
      title: "清空试听缓存",
      body: "会删除边下边播生成的目录和临时文件，不会影响手动下载的音乐。",
      confirmLabel: "清空缓存",
      danger: true,
      onConfirm: async () => {
        const removed = await api.clearCache();
        showSnackbar(`已清理 ${(removed / 1024 / 1024).toFixed(1)} MB 试听缓存`);
      },
    });
  };

  return (
    <div className="modal-layer settings-layer" role="presentation" onMouseDown={(event) => event.target === event.currentTarget && setOpen(false)}>
      <section className="settings-dialog" role="dialog" aria-modal="true" aria-labelledby="settings-title">
        <header className="settings-dialog__header">
          <div>
            <span className="section-kicker">PREFERENCES</span>
            <h2 id="settings-title">设置</h2>
          </div>
          <button type="button" className="drawer-close" onClick={() => setOpen(false)} aria-label="关闭设置">
            <X size={20} />
          </button>
        </header>

        <div className="settings-dialog__body">
          <nav className="settings-nav" aria-label="设置分类">
            {tabs.map((item) => (
              <button key={item.id} type="button" className={tab === item.id ? "is-active" : ""} onClick={() => setTab(item.id)}>
                {item.icon}
                <span>{item.label}</span>
                <ChevronRight size={15} />
              </button>
            ))}
          </nav>

          <div className="settings-content">
            {tab === "search" && (
              <>
                <SettingsHeading title="默认音源" description="每次启动后默认参与聚合搜索的来源。" />
                <div className="settings-source-grid">
                  {sources.map((source) => {
                    const checked = draft.sources.includes(source.id);
                    return (
                      <button
                        key={source.id}
                        type="button"
                        className={`settings-source ${checked ? "is-checked" : ""}`}
                        onClick={() => source.available && toggleSource(source.id)}
                        disabled={!source.available}
                      >
                        <span className="settings-source__check">{checked ? <Check size={14} strokeWidth={3} /> : null}</span>
                        <span>
                          <strong>{source.name}</strong>
                          <small>{source.description}</small>
                        </span>
                      </button>
                    );
                  })}
                </div>

                <SettingsHeading title="搜索行为" description="每源条数与结果格式偏好会随设置保存。" />
                <SettingRow label="每源条数" description="范围 5–50，步进 5">
                  <Stepper value={draft.limit} min={5} max={50} step={5} suffix="首" onChange={(limit) => patch({ limit })} />
                </SettingRow>
                <SettingRow label="默认格式" description="仍可在搜索页随时切换">
                  <Select
                    value={draft.fmt}
                    onChange={(fmt) => patch({ fmt })}
                    options={[
                      ["", "全部格式"],
                      ["flac", "FLAC 无损"],
                      ["mp3", "MP3"],
                      ["m4a", "M4A"],
                      ["ogg", "OGG"],
                      ["ape", "APE"],
                    ]}
                  />
                </SettingRow>
              </>
            )}

            {tab === "download" && (
              <>
                <SettingsHeading title="下载引擎" description="使用 Range 分片、最多三次重试和原子落盘。" />
                <SettingRow label="并行下载数" description="同时下载的歌曲数量，1–16，默认 4">
                  <Stepper value={draft.workers} min={1} max={16} step={1} suffix="路" onChange={(workers) => patch({ workers })} />
                </SettingRow>
                <SettingRow label="下载时附带歌词" description="保存干净的 .lrc，逐字时间另存 .lrcx">
                  <Toggle checked={draft.lyric} onChange={(lyric) => patch({ lyric })} label="默认下载歌词" />
                </SettingRow>
                <SettingRow label="下载同名封面" description="从音源获取专辑封面，失败不影响音频">
                  <Toggle checked={draft.cover} onChange={(cover) => patch({ cover })} label="保存封面" />
                </SettingRow>
                <SettingRow label="内嵌封面与歌词" description="改写 MP3 的 ID3v2 或 FLAC 标签，其它格式跳过">
                  <Toggle checked={draft.embed} onChange={(embed) => patch({ embed })} label="内嵌标签" />
                </SettingRow>

                <SettingsHeading title="文件命名" description="只影响之后的新下载；历史文件可在下载中心批量改名。" />
                <SettingRow label="文件名顺序">
                  <Segmented
                    value={draft.nameOrder}
                    onChange={(nameOrder) => patch({ nameOrder: nameOrder as Settings["nameOrder"] })}
                    options={[
                      ["name_artist", "歌名 - 歌手"],
                      ["artist_name", "歌手 - 歌名"],
                    ]}
                  />
                </SettingRow>

                <SettingsHeading title="目录" description="输出目录与试听缓存可分别存放。" />
                <PathRow label="下载目录" value={resolvedOut} onPick={() => void pickOutDir()} onOpen={() => void api.openFolder(resolvedOut).catch(() => showSnackbar("无法打开下载目录"))} />
                <PathRow
                  label="试听缓存"
                  value={resolvedCache}
                  onPick={() => void pickCacheDir()}
                  onOpen={() => void api.openFolder(resolvedCache).catch(() => showSnackbar("无法打开缓存目录"))}
                  extra={
                    <>
                      <button type="button" onClick={() => patch({ cachedir: "" })}>恢复默认</button>
                      <button type="button" onClick={clearCache} className="is-danger">
                        <Trash2 size={14} />
                        清空
                      </button>
                    </>
                  }
                />
              </>
            )}

            {tab === "playback" && (
              <>
                <SettingsHeading title="播放器" description="音量和循环模式会随当前使用状态实时保存。" />
                <SettingRow label="当前音量" description={`${draft.volume}%`}>
                  <input className="settings-range" type="range" min={0} max={100} value={draft.volume} onChange={(event) => patch({ volume: Number(event.target.value) })} />
                </SettingRow>
                <SettingRow label="循环模式">
                  <Segmented
                    value={String(draft.loopMode)}
                    onChange={(value) => patch({ loopMode: Number(value) as Settings["loopMode"] })}
                    options={[
                      ["0", "关闭"],
                      ["1", "列表"],
                      ["2", "单曲"],
                    ]}
                  />
                </SettingRow>

                <SettingsHeading title="歌词" description="源歌词存在翻译时按该模式保存与显示。" />
                <SettingRow label="歌词保存方式" description="没有译文时自动回退原文">
                  <Segmented
                    value={draft.lyricMode}
                    onChange={(lyricMode) => patch({ lyricMode: lyricMode as Settings["lyricMode"] })}
                    options={[
                      ["both", "双语"],
                      ["orig", "仅原文"],
                      ["trans", "仅译文"],
                    ]}
                  />
                </SettingRow>
                <div className="settings-note">
                  <Captions size={18} />
                  <p>酷我与部分聚合源提供逐字歌词；本应用会把可播放的逐字时间保存到 `.lrcx`，并给其它播放器保留干净的 `.lrc`。</p>
                </div>
              </>
            )}

            {tab === "appearance" && (
              <>
                <SettingsHeading title="外观" description="界面采用 Material 3 色彩、状态层与层级规范。" />
                <SettingRow label="主题">
                  <Segmented
                    value={draft.theme}
                    onChange={(theme) => patch({ theme: theme as Settings["theme"] })}
                    options={[
                      ["system", "跟随系统", <Monitor size={15} />],
                      ["light", "浅色", <Sun size={15} />],
                      ["dark", "深色", <Moon size={15} />],
                    ]}
                  />
                </SettingRow>
                <SettingRow label="界面字号" description="80%–120%，默认 100%">
                  <Select
                    value={String(draft.fontScale)}
                    onChange={(value) => patch({ fontScale: Number(value) })}
                    options={[
                      ["80", "紧凑 80%"],
                      ["90", "偏小 90%"],
                      ["100", "标准 100%"],
                      ["110", "偏大 110%"],
                      ["120", "大号 120%"],
                    ]}
                  />
                </SettingRow>

                <SettingsHeading title="本地数据" description="所有设置、历史与缓存都保存在这台电脑，不上传云端。" />
                <div className="data-location-card">
                  <Database size={19} />
                  <div>
                    <strong>配置文件</strong>
                    <span>{paths.configDir}</span>
                  </div>
                </div>
                <div className="data-location-card">
                  <HardDrive size={19} />
                  <div>
                    <strong>下载目录</strong>
                    <span>{resolvedOut}</span>
                  </div>
                </div>
                <div className="data-location-card">
                  <Database size={19} />
                  <div>
                    <strong>试听缓存</strong>
                    <span>{resolvedCache}</span>
                  </div>
                </div>
              </>
            )}

            {tab === "about" && (
              <div className="about-panel">
                <div className="about-hero">
                  <img src="/melodeck.svg" alt="音栈 Melodeck" />
                  <div>
                    <span className="section-kicker">LOCAL-FIRST MUSIC DESK</span>
                    <h2>音栈 Melodeck</h2>
                    <p>版本 {appVersion} · 桌面端音乐搜索、下载与播放器</p>
                  </div>
                </div>
                <div className="about-grid">
                  <div className="about-card">
                    <ShieldCheck size={20} />
                    <strong>本地优先</strong>
                    <p>设置、历史与缓存仅保存在本机，不依赖云端服务。</p>
                  </div>
                  <div className="about-card">
                    <Download size={21} />
                    <strong>五音源聚合</strong>
                    <p>酷我、网易云、酷狗、QQ 音乐与音乐库，各源独立失败降级。</p>
                  </div>
                  <div className="about-card">
                    <FolderOpen size={20} />
                    <strong>开源致谢</strong>
                    <p>功能与协议参考 LenoMusic（Apache-2.0）与 LenoLang（MIT）。</p>
                  </div>
                </div>
                <div className="about-legal">
                  <strong>使用说明与许可</strong>
                  <p>本项目仅用于按用户请求获取公开可访问的音频直链并保存到本地，不提供内容分发，不绕过 DRM、付费或登录权限。音频版权归各平台及权利人所有，请遵守平台服务条款并仅用于个人合法用途。</p>
                  <p>Melodeck 自身以 Apache-2.0 许可发布；参考项目与第三方依赖的声明随源码和发行包保留。</p>
                </div>
              </div>
            )}
          </div>
        </div>

        <footer className="settings-dialog__footer">
          <button type="button" className="m3-button m3-button--text" onClick={resetDraft}>
            <RotateCcw size={16} />
            恢复默认
          </button>
          <div className="settings-dialog__footer-actions">
            <button type="button" className="m3-button m3-button--text" onClick={() => setOpen(false)}>
              取消
            </button>
            <button
              type="button"
              className="m3-button m3-button--filled"
              onClick={() => {
                void replaceSettings(draft).then(() => setOpen(false));
              }}
            >
              保存设置
            </button>
          </div>
        </footer>
      </section>
    </div>
  );
}

function SettingsHeading({ title, description }: { title: string; description: string }) {
  return (
    <div className="settings-heading">
      <h3>{title}</h3>
      <p>{description}</p>
    </div>
  );
}

function SettingRow({ label, description, children }: { label: string; description?: string; children: React.ReactNode }) {
  return (
    <div className="setting-row">
      <div>
        <strong>{label}</strong>
        {description && <span>{description}</span>}
      </div>
      <div className="setting-row__control">{children}</div>
    </div>
  );
}

function Stepper({
  value,
  min,
  max,
  step,
  suffix,
  onChange,
}: {
  value: number;
  min: number;
  max: number;
  step: number;
  suffix?: string;
  onChange: (value: number) => void;
}) {
  return (
    <div className="stepper">
      <button type="button" onClick={() => onChange(Math.max(min, value - step))} disabled={value <= min} aria-label="减少">−</button>
      <strong>
        {value}
        {suffix && <small>{suffix}</small>}
      </strong>
      <button type="button" onClick={() => onChange(Math.min(max, value + step))} disabled={value >= max} aria-label="增加">+</button>
    </div>
  );
}

function Select({ value, options, onChange }: { value: string; options: [string, string][]; onChange: (value: string) => void }) {
  return (
    <span className="settings-select">
      <select value={value} onChange={(event) => onChange(event.target.value)}>
        {options.map(([optionValue, label]) => (
          <option key={optionValue} value={optionValue}>
            {label}
          </option>
        ))}
      </select>
      <ChevronRight size={15} />
    </span>
  );
}

function Toggle({ checked, onChange, label }: { checked: boolean; onChange: (checked: boolean) => void; label: string }) {
  return (
    <button type="button" role="switch" aria-checked={checked} aria-label={label} className={`m3-switch ${checked ? "is-checked" : ""}`} onClick={() => onChange(!checked)}>
      <span />
    </button>
  );
}

function Segmented({
  value,
  options,
  onChange,
}: {
  value: string;
  options: [string, string, React.ReactNode?][];
  onChange: (value: string) => void;
}) {
  return (
    <div className="segmented" role="group">
      {options.map(([optionValue, label, icon]) => (
        <button key={optionValue} type="button" className={value === optionValue ? "is-active" : ""} onClick={() => onChange(optionValue)}>
          {icon}
          {label}
        </button>
      ))}
    </div>
  );
}

function PathRow({
  label,
  value,
  onPick,
  onOpen,
  extra,
}: {
  label: string;
  value: string;
  onPick: () => void;
  onOpen: () => void;
  extra?: React.ReactNode;
}) {
  return (
    <div className="path-row">
      <div className="path-row__label">{label}</div>
      <div className="path-row__value" title={value}>
        <span>{value}</span>
        <div className="path-row__actions">
          <button type="button" onClick={onPick}>选择…</button>
          <button type="button" onClick={onOpen}>
            <FolderOpen size={14} />
            打开
          </button>
          {extra}
        </div>
      </div>
    </div>
  );
}
