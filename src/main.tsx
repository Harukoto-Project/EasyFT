import '@fontsource/biz-udpgothic/400.css';
import '@fontsource/biz-udpgothic/700.css';
import React, { useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { invoke } from '@tauri-apps/api/core';
import { check, type Update as TauriUpdate } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import {
  Activity,
  Camera,
  Check,
  Download,
  Globe,
  RefreshCw,
  Settings2,
  SlidersHorizontal,
  Video,
  Wifi,
  X,
} from 'lucide-react';
import './style.css';

type Settings = {
  rtsp_url: string;
  rotation: string;
  flip_horizontal: boolean;
  low_latency: boolean;
  auto_reconnect: boolean;
  livelink_port: number;
  vrchat_osc_host: string;
  vrchat_osc_port: number;
  smoothing: number;
  expression_gains: Record<string, number>;
  calibration: Record<string, { neutral: number; min: number; max: number }>;
  setup_completed: boolean;
  language: string;
};
type Status = {
  rtsp_running: boolean;
  rtsp_error: string | null;
  livelink_running: boolean;
  livelink_listening: boolean;
  rtsp_fps: number;
  livelink_fps: number;
  osc_available: boolean;
  osc_error: string | null;
  sending_parameter_count: number;
  detected_parameter_count: number;
  supported_parameter_count: number;
  livelink_state: string;
  livelink_error: string | null;
  livelink_invalid_packets: number;
  livelink_last_received_age_ms: number | null;
  send_error: string | null;
  settings_error: string | null;
  avatar_change_error: string | null;
};
type AppError = { code: string; title: string; cause: string; action: string };
function statusError(code: string): AppError {
  const messages: Record<string, Omit<AppError, 'code'>> = {
    RtspConnectFailed: {
      title: 'RTSPに接続できません',
      cause: 'カメラから応答がないか、接続がタイムアウトしました。',
      action:
        'カメラとPCが同じネットワークにあること、URLとポートを確認してください。',
    },
    RtspInvalidUrl: {
      title: 'RTSP URLが不正です',
      cause: 'URLの形式またはホスト名を確認できません。',
      action: 'rtsp://またはrtsps://で始まるURLを入力してください。',
    },
    VirtualCamNotRegistered: {
      title: '仮想カメラが見つかりません',
      cause: 'OBS Virtual Cameraを利用できません。',
      action: 'OBSをインストールし、OBS Virtual Cameraを登録してください。',
    },
    VirtualCamInUse: {
      title: '仮想カメラを開始できません',
      cause: '仮想カメラが別のアプリで使用中です。',
      action: 'カメラを使用しているアプリを閉じて再試行してください。',
    },
    FfmpegNotFound: {
      title: 'FFmpegが見つかりません',
      cause: '同梱ファイルまたは実行ファイルを確認できません。',
      action: 'EasyFTを再インストールしてください。',
    },
    FfmpegCrashed: {
      title: 'FFmpegが停止しました',
      cause: '映像処理プロセスが異常終了しました。',
      action: 'RTSP接続を確認して再接続してください。',
    },
    LiveLinkNoData: {
      title: 'Live Linkデータがありません',
      cause: 'Live Link Faceのパケットを受信していません。',
      action: 'iPhoneとPCのネットワーク、送信先IPとポートを確認してください。',
    },
    LiveLinkPortInUse: {
      title: 'Live Linkポートを使用できません',
      cause: '指定したUDPポートはすでに使用中です。',
      action: '別のポート番号を設定してください。',
    },
    OscDisabledOrNoResponse: {
      title: 'VRChat OSCに応答がありません',
      cause: 'OSCQueryサービスを検出できないか、VRChatが応答していません。',
      action:
        'VRChatのOSCを有効にしてアバターを読み込み、再スキャンしてください。',
    },
    OscSendFailed: {
      title: 'VRChat OSCへの送信に失敗しました',
      cause: 'VRChatのOSCポートへ表情パラメータを送信できませんでした。',
      action: 'VRChatのOSC設定と接続先ポートを確認してください。',
    },
    AvatarChangePortUnavailable: {
      title: 'アバター変更を即時検出できません',
      cause: 'UDP 9001を別のアプリが使用中です。',
      action: '定期的なOSCQuery再検出は継続します。',
    },
  };
  return {
    code,
    ...(messages[code] ?? {
      title: '処理中にエラーが発生しました',
      cause: '処理を完了できませんでした。',
      action: '設定と接続状態を確認して再試行してください。',
    }),
  };
}
type Update = {
  version: string;
  release_url: string;
  notes: string;
  asset_name: string;
  download_url: string;
  sha256_url: string;
};
function toAppError(reason: unknown): AppError {
  let value: unknown = reason;
  if (typeof value === 'string') {
    try {
      value = JSON.parse(value);
    } catch {
      return {
        code: 'ActionError',
        title: '操作を完了できません',
        cause: String(value),
        action: '設定と接続状態を確認して再試行してください。',
      };
    }
  }
  if (
    value &&
    typeof value === 'object' &&
    'title' in value &&
    'cause' in value &&
    'action' in value
  ) {
    return value as AppError;
  }
  return {
    code: 'ActionError',
    title: '操作を完了できません',
    cause: String(reason),
    action: '設定と接続状態を確認して再試行してください。',
  };
}
function updateFailureMessage(reason: unknown) {
  const detail = String(reason).toLowerCase();
  return detail.includes('404') || detail.includes('not found')
    ? '公開済みの更新情報がありません。現在のバージョンを引き続き使用できます。'
    : '更新を確認できません。ネットワーク接続を確認して再試行してください。';
}
function liveLinkSummary(status: Status) {
  let summary = status.livelink_running
    ? `${status.livelink_fps.toFixed(0)}fps受信中`
    : status.livelink_state;
  if (status.livelink_invalid_packets > 0)
    summary += `・不正${status.livelink_invalid_packets}件`;
  if (status.livelink_last_received_age_ms !== null)
    summary += `・最終受信${Math.floor(status.livelink_last_received_age_ms / 1000)}秒前`;
  return summary;
}
const defaults: Settings = {
  rtsp_url: '',
  rotation: 'none',
  flip_horizontal: false,
  low_latency: true,
  auto_reconnect: true,
  livelink_port: 11111,
  vrchat_osc_host: '127.0.0.1',
  vrchat_osc_port: 9000,
  smoothing: 0,
  expression_gains: {},
  calibration: {},
  setup_completed: false,
  language: 'ja',
};
const groups: [string, string[]][] = [
  [
    '目',
    [
      'eyeBlinkLeft',
      'eyeLookDownLeft',
      'eyeLookInLeft',
      'eyeLookOutLeft',
      'eyeLookUpLeft',
      'eyeSquintLeft',
      'eyeWideLeft',
      'eyeBlinkRight',
      'eyeLookDownRight',
      'eyeLookInRight',
      'eyeLookOutRight',
      'eyeLookUpRight',
      'eyeSquintRight',
      'eyeWideRight',
    ],
  ],
  [
    '眉',
    [
      'browDownLeft',
      'browDownRight',
      'browInnerUp',
      'browOuterUpLeft',
      'browOuterUpRight',
    ],
  ],
  [
    '口',
    [
      'mouthClose',
      'mouthFunnel',
      'mouthPucker',
      'mouthRight',
      'mouthLeft',
      'mouthSmileLeft',
      'mouthSmileRight',
      'mouthFrownLeft',
      'mouthFrownRight',
      'mouthDimpleLeft',
      'mouthDimpleRight',
      'mouthStretchLeft',
      'mouthStretchRight',
      'mouthRollLower',
      'mouthRollUpper',
      'mouthShrugLower',
      'mouthShrugUpper',
      'mouthPressLeft',
      'mouthPressRight',
      'mouthLowerDownLeft',
      'mouthLowerDownRight',
      'mouthUpperUpLeft',
      'mouthUpperUpRight',
    ],
  ],
  [
    '頬と顎',
    [
      'cheekPuff',
      'cheekSquintLeft',
      'cheekSquintRight',
      'noseSneerLeft',
      'noseSneerRight',
      'jawForward',
      'jawRight',
      'jawLeft',
      'jawOpen',
    ],
  ],
  ['舌', ['tongueOut']],
];
const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
const mockMode = new URLSearchParams(window.location.search).get('mock');
const preview = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><rect width="640" height="360" fill="#242424"/><rect x="120" y="35" width="400" height="290" rx="8" fill="#353535"/><ellipse cx="320" cy="170" rx="90" ry="112" fill="#bda18b"/><path d="M230 142q90-120 180 0" fill="#282321"/><ellipse cx="285" cy="170" rx="8" ry="5" fill="#191919"/><ellipse cx="355" cy="170" rx="8" ry="5" fill="#191919"/><path d="M292 222q28 22 56 0" fill="none" stroke="#573c38" stroke-width="5"/></svg>')}`;
const mockStatus: Status = {
  rtsp_running: mockMode === 'normal',
  rtsp_error: null,
  livelink_running: mockMode === 'normal',
  livelink_listening: mockMode === 'normal',
  rtsp_fps: mockMode === 'normal' ? 30 : 0,
  livelink_fps: mockMode === 'normal' ? 60 : 0,
  osc_available: mockMode === 'normal',
  osc_error: null,
  sending_parameter_count: mockMode === 'normal' ? 42 : 0,
  detected_parameter_count: mockMode === 'normal' ? 42 : 0,
  supported_parameter_count: mockMode === 'normal' ? 42 : 0,
  livelink_state: mockMode === 'error' ? 'データ未受信' : '停止中',
  livelink_error: mockMode === 'error' ? 'LiveLinkNoData' : null,
  livelink_invalid_packets: 0,
  livelink_last_received_age_ms: null,
  send_error: null,
  settings_error: null,
  avatar_change_error: null,
};
function App() {
  const [settings, setSettings] = useState(defaults);
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const settingsLoadedRef = useRef(false);
  const [status, setStatus] = useState<Status>({
    rtsp_running: false,
    rtsp_error: null,
    livelink_running: false,
    livelink_listening: false,
    rtsp_fps: 0,
    livelink_fps: 0,
    osc_available: false,
    osc_error: null,
    sending_parameter_count: 0,
    detected_parameter_count: 0,
    supported_parameter_count: 0,
    livelink_state: '停止中',
    livelink_error: null,
    livelink_invalid_packets: 0,
    livelink_last_received_age_ms: null,
    send_error: null,
    settings_error: null,
    avatar_change_error: null,
  });
  const [page, setPage] = useState('概要');
  const [error, setError] = useState<AppError | null>(null);
  const [ip, setIp] = useState('');
  const [previewSrc, setPreviewSrc] = useState('');
  const [update, setUpdate] = useState<Update | null>(null);
  const [pendingUpdate, setPendingUpdate] = useState<TauriUpdate | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const [recording, setRecording] = useState(false);
  const settingsRef = useRef(settings);
  const saveQueue = useRef(Promise.resolve());
  const saveTimer = useRef<number | undefined>(undefined);
  const call = useCallback(
    async <T,>(command: string, args?: Record<string, unknown>): Promise<T> =>
      invoke<T>(command, args),
    [],
  );
  const refresh = useCallback(async () => {
    if (!isTauri) {
      setStatus(mockStatus);
      if (mockMode === 'error')
        setError({
          code: 'RtspConnectFailed',
          title: 'RTSPに接続できません',
          cause:
            'iPhoneから映像を受信できません。OBS Virtual Cameraは別のアプリで使用中です。',
          action:
            'IP Camera Liteの配信状態とRTSP URLを確認し、仮想カメラを使用中のアプリを閉じてください。',
        });
      return;
    }
    try {
      setStatus(await call<Status>('get_status'));
      if (!settingsLoadedRef.current) {
        const loaded = await call<Settings>('get_settings');
        settingsRef.current = loaded;
        setSettings(loaded);
        settingsLoadedRef.current = true;
        setSettingsLoaded(true);
      }
      setPreviewSrc((await call<string | null>('get_preview_frame')) ?? '');
    } catch (reason) {
      setMessage(String(reason));
    }
  }, [call]);
  useEffect(() => {
    void refresh();
    if (!isTauri) {
      if (mockMode === 'setup') setPage('セットアップ');
      if (mockMode === 'normal')
        setSettings((v) => ({
          ...v,
          setup_completed: true,
          rtsp_url: 'rtsp://192.168.1.42:8554/live',
        }));
      if (mockMode === 'error')
        setSettings((v) => ({ ...v, setup_completed: true }));
      setSettingsLoaded(true);
      return;
    }
    const timer = window.setInterval(() => {
      void refresh();
    }, 1500);
    void call<string>('get_local_ip')
      .then(setIp)
      .catch((reason) => setError(toAppError(reason)));
    void check()
      .then((found) => {
        setPendingUpdate(found);
        setUpdate(
          found
            ? {
                version: found.version,
                release_url: `https://github.com/Harukoto-Project/EasyFT/releases/tag/v${found.version}`,
                notes: found.body ?? '',
                asset_name: '',
                download_url: '',
                sha256_url: '',
              }
            : null,
        );
      })
      .catch((reason) => setMessage(updateFailureMessage(reason)));
    return () => window.clearInterval(timer);
  }, [call, refresh]);
  useEffect(() => {
    if (!isTauri || page !== '概要') return;
    void call<string | null>('get_preview_frame')
      .then((value) => setPreviewSrc(value ?? ''))
      .catch(() => undefined);
  }, [call, page, status.rtsp_running]);
  useEffect(() => {
    if (settingsLoaded && !settings.setup_completed && page === '概要')
      setPage('セットアップ');
  }, [settings.setup_completed, settingsLoaded, page]);
  const save = async (next: Settings, debounce = false) => {
    settingsRef.current = next;
    setSettings(next);
    if (isTauri) {
      if (debounce) {
        if (saveTimer.current !== undefined)
          window.clearTimeout(saveTimer.current);
        saveTimer.current = window.setTimeout(() => {
          void save(settingsRef.current);
        }, 300);
        return;
      }
      if (saveTimer.current !== undefined) {
        window.clearTimeout(saveTimer.current);
        saveTimer.current = undefined;
      }
      const task = saveQueue.current.then(() =>
        call<void>('save_settings', { value: settingsRef.current }),
      );
      saveQueue.current = task.catch(() => undefined);
      try {
        await task;
      } catch (reason) {
        setError(toAppError(reason));
      }
    }
  };
  const action = async (run: () => Promise<unknown>, done?: string) => {
    setBusy(true);
    setError(null);
    try {
      await run();
      if (done) setMessage(done);
      await refresh();
    } catch (reason) {
      setError(toAppError(reason));
    } finally {
      setBusy(false);
    }
  };
  const toggleRtsp = () =>
    action(() =>
      status.rtsp_running
        ? call('stop_rtsp')
        : call('start_rtsp', { url: settings.rtsp_url }),
    );
  const toggleLive = () =>
    action(() =>
      status.livelink_listening
        ? call('stop_livelink')
        : call('start_livelink', { port: settings.livelink_port }),
    );
  const calibrate = (kind: string) =>
    action(
      async () => {
        if (kind === 'neutral') await call('calibrate_neutral');
        else if (kind === 'reset') {
          await call('calibrate_reset');
          setRecording(false);
        } else {
          await call('set_calibration_recording', { enabled: !recording });
          setRecording(!recording);
        }
      },
      kind === 'neutral'
        ? 'ニュートラルを取得しました'
        : kind === 'reset'
          ? 'キャリブレーションをリセットしました'
          : undefined,
    );
  const checkUpdate = () =>
    action(async () => {
      const result = isTauri ? await check() : null;
      setPendingUpdate(result);
      setUpdate(
        result
          ? {
              version: result.version,
              release_url: `https://github.com/Harukoto-Project/EasyFT/releases/tag/v${result.version}`,
              notes: result.body ?? '',
              asset_name: '',
              download_url: '',
              sha256_url: '',
            }
          : null,
      );
      if (!result) setMessage('最新バージョンを使用しています');
    }, '更新を確認しました');
  const installUpdate = () =>
    update &&
    pendingUpdate &&
    action(async () => {
      if (status.rtsp_running) await call('stop_rtsp');
      if (status.livelink_listening) await call('stop_livelink');
      await pendingUpdate.downloadAndInstall();
      await relaunch();
    }, '更新インストーラーを起動しました');
  const setField = <K extends keyof Settings>(key: K, value: Settings[K]) => {
    const next = { ...settingsRef.current, [key]: value };
    void save(next, true);
  };
  const nav = [
    ['概要', Activity],
    ['表情調整', SlidersHorizontal],
    ['設定', Settings2],
    ['セットアップ', Check],
  ] as const;
  const connection = (
    name: string,
    connected: boolean,
    detail: string,
    icon: React.ElementType,
  ) => {
    const Icon = icon;
    return (
      <div className="connection">
        <Icon size={16} strokeWidth={1.5} />
        <div className="connection-copy">
          <strong>{name}</strong>
          <span>{detail}</span>
        </div>
        <span className={`state ${connected ? 'on' : ''}`}>
          <i />
          {connected ? '接続中' : '未接続'}
        </span>
      </div>
    );
  };
  const toggle = (
    label: string,
    checked: boolean,
    change: (value: boolean) => void,
  ) => (
    <label className="toggle-row">
      <span>{label}</span>
      <input
        type="checkbox"
        checked={checked}
        onChange={(event) => change(event.target.checked)}
      />
      <i />
    </label>
  );
  const calibrationControls = (
    <div className="actions">
      <button onClick={() => calibrate('neutral')} disabled={busy}>
        ニュートラル取得
      </button>
      <button
        className={recording ? 'selected' : ''}
        onClick={() => {
          const next = !recording;
          setRecording(next);
          if (isTauri)
            void action(() =>
              call('set_calibration_recording', { enabled: next }).catch(
                (reason) => {
                  setRecording(!next);
                  throw reason;
                },
              ),
            );
        }}
      >
        範囲記録{recording ? '中' : ''}
      </button>
      <button onClick={() => calibrate('reset')} disabled={busy}>
        リセット
      </button>
    </div>
  );
  return (
    <main className="app-shell">
      <header className="header">
        <a
          className="brand"
          href="#"
          onClick={(event) => {
            event.preventDefault();
            setPage('概要');
          }}
        >
          <span className="brand-mark">E</span>
          <span>EasyFT</span>
        </a>
        <nav aria-label="メインナビゲーション">
          {nav.map(([name, Icon]) => (
            <button
              key={name}
              className={page === name ? 'active' : ''}
              aria-current={page === name ? 'page' : undefined}
              onClick={() => setPage(name)}
            >
              <Icon size={16} strokeWidth={1.5} />
              {name}
            </button>
          ))}
        </nav>
        <span className="version">v1.0.0</span>
      </header>
      {(error ||
        status.settings_error ||
        status.avatar_change_error ||
        status.rtsp_error ||
        status.livelink_error ||
        status.osc_error ||
        status.send_error) && (
        <section className="error-area" aria-live="polite">
          {error && (
            <div>
              <strong>{error.title}</strong>
              <p>{error.cause}</p>
              <p>{error.action}</p>
              <button onClick={() => setError(null)}>閉じる</button>
            </div>
          )}
          {status.settings_error && (
            <div>
              <strong>設定ファイルを読み込めませんでした</strong>
              <p>{status.settings_error}</p>
              <p>退避した設定ファイルを確認し、設定を保存し直してください。</p>
            </div>
          )}
          {status.avatar_change_error && (
            <div>
              <strong>アバター変更を即時検出できません</strong>
              <p>
                UDP
                9001を別のアプリが使用中です。10秒ごとのOSCQuery再検出は継続しています。
              </p>
            </div>
          )}
          {status.rtsp_error && (
            <div>
              <strong>{statusError(status.rtsp_error).title}</strong>
              <p>{statusError(status.rtsp_error).cause}</p>
              <p>{statusError(status.rtsp_error).action}</p>
            </div>
          )}
          {status.livelink_error && (
            <div>
              <strong>{statusError(status.livelink_error).title}</strong>
              <p>{statusError(status.livelink_error).cause}</p>
              <p>{statusError(status.livelink_error).action}</p>
            </div>
          )}
          {status.osc_error && (
            <div>
              <strong>{statusError(status.osc_error).title}</strong>
              <p>{statusError(status.osc_error).cause}</p>
              <p>{statusError(status.osc_error).action}</p>
            </div>
          )}
          {status.send_error && (
            <div>
              <strong>{statusError(status.send_error).title}</strong>
              <p>{statusError(status.send_error).cause}</p>
              <p>{statusError(status.send_error).action}</p>
            </div>
          )}
        </section>
      )}
      {page === '概要' && (
        <>
          <section className="status-strip">
            {connection(
              'RTSPカメラ',
              status.rtsp_running,
              status.rtsp_running
                ? `${status.rtsp_fps.toFixed(0)}fps受信中`
                : '停止中',
              Camera,
            )}
            {connection(
              'Live Link Face',
              status.livelink_running,
              liveLinkSummary(status),
              Wifi,
            )}
            {connection(
              'VRChat OSC',
              status.osc_available,
              status.osc_available
                ? `${status.supported_parameter_count}件対応`
                : status.detected_parameter_count > 0
                  ? '対応パラメータなし'
                  : '未検出',
              Activity,
            )}
          </section>
          <section className="dashboard">
            <article className="panel camera-panel">
              <div className="panel-head">
                <div>
                  <h1>RTSPカメラ</h1>
                  <p>仮想カメラへ映像を送信します</p>
                </div>
                <Video size={19} strokeWidth={1.5} />
              </div>
              <div className="inline-fields">
                <label className="field">
                  RTSP URL
                  <input
                    type="text"
                    value={settings.rtsp_url}
                    placeholder="rtsp://192.168.1.10:8554/live"
                    onChange={(e) => setField('rtsp_url', e.target.value)}
                  />
                </label>
                <button
                  className={status.rtsp_running ? 'secondary' : 'primary'}
                  onClick={() => void toggleRtsp()}
                  disabled={
                    busy || (!status.rtsp_running && !settings.rtsp_url)
                  }
                >
                  {status.rtsp_running ? '停止' : '開始'}
                </button>
              </div>
              <div className="preview">
                {status.rtsp_running &&
                (previewSrc || mockMode === 'normal') ? (
                  <img
                    src={previewSrc || preview}
                    alt="RTSPカメラのプレビュー"
                  />
                ) : (
                  <div>
                    <Camera size={22} strokeWidth={1.5} />
                    <span>映像プレビュー</span>
                    <small>16:9</small>
                  </div>
                )}
              </div>
              <div className="control-grid">
                <label className="field">
                  回転
                  <select
                    value={settings.rotation}
                    onChange={(e) => setField('rotation', e.target.value)}
                  >
                    <option value="none">0°</option>
                    <option value="rotate_90">90°</option>
                    <option value="rotate_180">180°</option>
                    <option value="rotate_270">270°</option>
                  </select>
                </label>
                <div className="switches">
                  {toggle('左右反転', settings.flip_horizontal, (v) =>
                    setField('flip_horizontal', v),
                  )}
                  {toggle('低遅延', settings.low_latency, (v) =>
                    setField('low_latency', v),
                  )}
                  {toggle('自動再接続', settings.auto_reconnect, (v) =>
                    setField('auto_reconnect', v),
                  )}
                </div>
              </div>
            </article>
            <article className="panel live-panel">
              <div className="panel-head">
                <div>
                  <h1>Live Link FaceからVRChat FT</h1>
                  <p>表情データをOSCで送信します</p>
                </div>
                <Activity size={19} strokeWidth={1.5} />
              </div>
              <div className="inline-fields">
                <label className="field">
                  待受ポート
                  <input
                    type="number"
                    min="1"
                    max="65535"
                    value={settings.livelink_port}
                    onChange={(e) =>
                      setField('livelink_port', Number(e.target.value))
                    }
                  />
                </label>
                <button
                  className={
                    status.livelink_listening ? 'secondary' : 'primary'
                  }
                  onClick={() => void toggleLive()}
                  disabled={busy}
                >
                  {status.livelink_listening ? '停止' : '開始'}
                </button>
              </div>
              <div className="parameter-stats">
                <div>
                  <span>検出パラメータ</span>
                  <strong>
                    {status.detected_parameter_count}
                    <small>件</small>
                  </strong>
                </div>
                <div>
                  <span>送信中パラメータ</span>
                  <strong>
                    {status.sending_parameter_count}
                    <small>件</small>
                  </strong>
                </div>
                <button
                  onClick={() =>
                    action(async () => {
                      const count = await call<number>('refresh_oscquery');
                      if (count === 0)
                        throw new Error(
                          'OSCQueryからアバターパラメータを取得できません。',
                        );
                    }, 'OSCQueryを再検出しました')
                  }
                  disabled={busy}
                >
                  <RefreshCw size={15} strokeWidth={1.5} />
                  OSCQuery再検出
                </button>
              </div>
              {status.detected_parameter_count > 0 &&
                status.supported_parameter_count === 0 && (
                  <p className="notice">
                    このアバターに対応するUnified
                    Expressionsパラメータがありません。VRCFT
                    v2対応アバターを読み込んでください。
                  </p>
                )}
              <div className="calibration">
                <h2>キャリブレーション</h2>
                <p>
                  自然な表情でニュートラルを取得し、表情の範囲を記録します。
                </p>
                {calibrationControls}
              </div>
              <div className="network-note">
                <Globe size={16} strokeWidth={1.5} />
                <span>送信先</span>
                <strong>
                  {settings.vrchat_osc_host}:{settings.vrchat_osc_port}
                </strong>
              </div>
            </article>
          </section>
          {update && (
            <section className="update-bar">
              <div>
                <strong>バージョン{update.version}が利用できます</strong>
                <span>署名を検証して更新します</span>
              </div>
              <button className="primary" onClick={() => void installUpdate()}>
                <Download size={15} />
                更新を実行
              </button>
            </section>
          )}
        </>
      )}
      {page === '表情調整' && (
        <section className="page-content">
          <div className="page-title">
            <div>
              <h1>表情調整</h1>
              <p>入力された表情の反応を調整します。</p>
            </div>
            <button onClick={() => void save(settings)}>保存</button>
          </div>
          <div className="adjustment">
            <label className="slider-row">
              <span>全体スムージング</span>
              <strong>{settings.smoothing.toFixed(2)}</strong>
              <input
                type="range"
                min="0"
                max="0.95"
                step="0.01"
                value={settings.smoothing}
                onChange={(e) => setField('smoothing', Number(e.target.value))}
              />
            </label>
            {groups.map(([name, keys]) => (
              <label className="slider-row" key={name}>
                <span>{name}ゲイン</span>
                <strong>
                  {(settings.expression_gains[keys[0]] ?? 1).toFixed(1)}
                </strong>
                <input
                  type="range"
                  min="0"
                  max="2"
                  step="0.1"
                  value={settings.expression_gains[keys[0]] ?? 1}
                  onChange={(e) =>
                    setField('expression_gains', {
                      ...settings.expression_gains,
                      ...Object.fromEntries(
                        keys.map((key) => [key, Number(e.target.value)]),
                      ),
                    })
                  }
                />
              </label>
            ))}
          </div>
          <section className="calibration-page">
            <h2>キャリブレーション</h2>
            <p>ニュートラル取得と範囲記録で、アバターの表情を調整します。</p>
            {calibrationControls}
          </section>
        </section>
      )}
      {page === '設定' && (
        <section className="page-content">
          <div className="page-title">
            <div>
              <h1>設定</h1>
              <p>接続先とアプリの動作を設定します。</p>
            </div>
            <button onClick={() => void save(settings)}>保存</button>
          </div>
          <div className="settings-list">
            <h2>RTSPカメラ</h2>
            <label className="field">
              既定URL
              <input
                type="text"
                value={settings.rtsp_url}
                onChange={(e) => setField('rtsp_url', e.target.value)}
              />
            </label>
            {toggle('自動再接続', settings.auto_reconnect, (v) =>
              setField('auto_reconnect', v),
            )}
            {toggle('低遅延', settings.low_latency, (v) =>
              setField('low_latency', v),
            )}
            <h2>Live Link Face</h2>
            <label className="field">
              待受ポート
              <input
                type="number"
                value={settings.livelink_port}
                onChange={(e) =>
                  setField('livelink_port', Number(e.target.value))
                }
              />
            </label>
            <h2>VRChat OSC</h2>
            <div className="inline-fields">
              <label className="field">
                ホスト
                <input
                  value={settings.vrchat_osc_host}
                  onChange={(e) => setField('vrchat_osc_host', e.target.value)}
                />
              </label>
              <label className="field">
                ポート
                <input
                  type="number"
                  value={settings.vrchat_osc_port}
                  onChange={(e) =>
                    setField('vrchat_osc_port', Number(e.target.value))
                  }
                />
              </label>
            </div>
            <h2>アプリ</h2>
            <label className="field">
              言語
              <select value="ja" disabled aria-label="表示言語">
                <option value="ja">日本語</option>
              </select>
            </label>
            <div className="version-row">
              <span>現在のバージョン</span>
              <strong>1.0.0</strong>
              <button onClick={() => void checkUpdate()} disabled={busy}>
                <RefreshCw size={15} />
                更新を確認
              </button>
            </div>
          </div>
        </section>
      )}
      {page === 'セットアップ' && (
        <section className="page-content setup-page">
          <div className="page-title">
            <div>
              <h1>セットアップ</h1>
              <p>4つの手順で接続を準備します。</p>
            </div>
          </div>
          <div className="setup-steps">
            <article>
              <h2>OBS Virtual Cameraを準備</h2>
              <p>
                OBSを初めて起動したときに仮想カメラを開始し、その後停止してください。未登録の場合はvirtualcam-install.batを管理者として実行します。
              </p>
            </article>
            <article>
              <h2>iPhoneでRTSP配信を開始</h2>
              <p>
                「IP Camera
                Lite」を起動してRTSPサーバーを開始し、アプリに表示されたURLをコピーします。
              </p>
              <label className="field">
                RTSP URL
                <input
                  type="text"
                  value={settings.rtsp_url}
                  placeholder="rtsp://192.168.1.10:8554/live"
                  onChange={(e) => setField('rtsp_url', e.target.value)}
                />
              </label>
            </article>
            <article>
              <h2>Live Link Faceを接続</h2>
              <p>
                iPhoneのターゲットにこのPCのIPアドレスと待受ポートを設定します。
              </p>
              <div className="setup-value">
                <span>このPCのIPアドレス</span>
                <strong>{ip || 'デスクトップアプリで表示されます'}</strong>
              </div>
              <div className="setup-value">
                <span>待受ポート</span>
                <strong>{settings.livelink_port}</strong>
              </div>
            </article>
            <article>
              <h2>VRChatでOSCを有効化</h2>
              <p>
                VRChatのAction
                MenuからOSCを有効にし、アバターを読み込んでください。
              </p>
            </article>
          </div>
          <button
            className="primary finish"
            onClick={() => {
              void save({ ...settings, setup_completed: true });
              setPage('概要');
            }}
          >
            セットアップを完了して概要へ
          </button>
        </section>
      )}
      {message && (
        <div className="toast" role="status">
          {message}
          <button onClick={() => setMessage('')} aria-label="閉じる">
            <X size={14} />
          </button>
        </div>
      )}
    </main>
  );
}

createRoot(document.getElementById('app')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
