use serde::Serialize;

#[derive(Clone, Debug, Serialize, thiserror::Error)]
#[error("{title}: {cause}")]
pub struct AppError {
    pub code: String,
    pub title: String,
    pub cause: String,
    pub action: String,
}

impl AppError {
    pub fn new(code: &str, title: &str, cause: &str, action: &str) -> Self {
        Self {
            code: code.into(),
            title: title.into(),
            cause: cause.into(),
            action: action.into(),
        }
    }

    pub fn rtsp_invalid_url() -> Self {
        Self::new(
            "RtspInvalidUrl",
            "RTSP URLが不正です",
            "URLの形式またはホスト名を確認できません。",
            "rtsp://またはrtsps://で始まるURLとカメラのホスト名を入力してください。",
        )
    }
    pub fn rtsp_connect_failed() -> Self {
        Self::new(
            "RtspConnectFailed",
            "RTSPに接続できません",
            "カメラから応答がないか、接続がタイムアウトしました。",
            "カメラとPCが同じネットワークにあること、URLとポートを確認してください。",
        )
    }
    pub fn ffmpeg_not_found() -> Self {
        Self::new(
            "FfmpegNotFound",
            "FFmpegが見つかりません",
            "同梱ファイルまたは実行ファイルを確認できません。",
            "EasyFTを再インストールして、同梱ファイルを復元してください。",
        )
    }
    pub fn ffmpeg_crashed() -> Self {
        Self::new(
            "FfmpegCrashed",
            "FFmpegが停止しました",
            "映像処理プロセスが異常終了しました。",
            "RTSP接続とFFmpegの出力ログを確認してから再接続してください。",
        )
    }
    pub fn virtualcam_not_registered() -> Self {
        Self::new(
            "VirtualCamNotRegistered",
            "仮想カメラが見つかりません",
            "OBS Virtual Cameraを利用できません。",
            "OBSをインストールし、OBS Virtual Cameraを登録してください。",
        )
    }
    pub fn virtualcam_in_use() -> Self {
        Self::new(
            "VirtualCamInUse",
            "仮想カメラを開始できません",
            "仮想カメラが別のアプリで使用中です。",
            "カメラを使用しているアプリを閉じて再試行してください。",
        )
    }
    pub fn livelink_port_in_use() -> Self {
        Self::new(
            "LiveLinkPortInUse",
            "Live Linkポートを使用できません",
            "指定したUDPポートはすでに使用中です。",
            "別のポート番号を設定するか、ポートを使用中のアプリを終了してください。",
        )
    }
    pub fn livelink_no_data() -> Self {
        Self::new(
            "LiveLinkNoData",
            "Live Linkデータがありません",
            "設定時間内にLive Link Faceのパケットを受信しませんでした。",
            "iPhoneとPCのネットワーク、Live Link Faceの送信先IPとポートを確認してください。",
        )
    }
    pub fn livelink_socket_error(cause: &str) -> Self {
        Self::new(
            "LiveLinkSocketError",
            "Live Link受信を継続できません",
            cause,
            "ネットワークアダプターとUDPポートを確認して再試行してください。",
        )
    }
    pub fn osc_disabled() -> Self {
        Self::new(
            "OscDisabledOrNoResponse",
            "VRChat OSCに応答がありません",
            "OSCQueryサービスを検出できないか、VRChatが応答していません。",
            "VRChatのOSCを有効にしてアバターを読み込み、再スキャンしてください。",
        )
    }
    pub fn osc_send_failed() -> Self {
        Self::new(
            "OscSendFailed",
            "VRChat OSCへの送信に失敗しました",
            "VRChatのOSCポートへ表情パラメータを送信できませんでした。",
            "VRChatのOSC設定と接続先ポートを確認してください。",
        )
    }
    pub fn settings(cause: &str) -> Self {
        Self::new(
            "SettingsError",
            "設定を処理できません",
            cause,
            "設定ファイルの保存先と内容を確認してください。",
        )
    }
    pub fn update(cause: &str) -> Self {
        Self::new(
            "UpdateError",
            "更新を処理できません",
            cause,
            "ネットワーク接続と更新ファイルを確認して再試行してください。",
        )
    }

    pub fn local_ip() -> Self {
        Self::new(
            "LocalIpUnavailable",
            "ローカルIPアドレスを取得できません",
            "ネットワークアダプターから外向きのIPアドレスを取得できません。",
            "ネットワーク接続を確認し、Live Link Faceの送信先IPを手動で確認してください。",
        )
    }
}
