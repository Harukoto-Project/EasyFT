# EasyFT

EasyFTはiPhoneのLive Link FaceとRTSPカメラ映像を受け取り、VRChatのOSCへ表情パラメータを送るWindows向けデスクトップアプリです。OBS Virtual Cameraへ映像を出力しながら、アバターの表情トラッキングを調整できます。

## 主な機能

- RTSP映像の受信とOBS Virtual Cameraへの出力
- Live Link Faceの表情データ受信とVRChat OSCへの送信
- OSCQueryによるアバターパラメータの検出
- 表情ごとのゲイン、全体スムージング、キャリブレーション
- 接続状態、受信フレームレート、送信パラメータ数の表示
- SHA-256検証付き更新確認

## 動作環境

- Windows 10またはWindows 11、64ビット
- OBS StudioとOBS Virtual Camera
- Live Link Faceを利用するiPhoneとPCが通信できるネットワーク
- Node.js 22、pnpm 9、Rust stable（開発とビルド時）

## 初回セットアップ

1. EasyFTを起動し、セットアップ画面の案内に従ってOBS Virtual Cameraを準備します。OBSを初めて起動したときに仮想カメラを開始してから停止します。仮想カメラが登録されていない場合は`virtualcam-install.bat`を管理者として実行します。
2. iPhoneで「IP Camera Lite」を起動してRTSPサーバーを開始し、表示されたURLをEasyFTに入力します。
3. iPhoneの「Live Link Face」でターゲットのIPアドレスにEasyFTが表示するPCのIPアドレス、ポートに`11111`を設定します。iPhoneとPCが同じネットワークにあることを確認してください。
4. VRChatのAction MenuからOSCを有効化し、アバターを読み込みます。
5. EasyFTの概要画面でRTSPとLive Link Faceを開始し、OSCQueryを再検出します。必要に応じてニュートラル取得と範囲記録を行います。

## ビルド

依存パッケージをインストールしてWeb画面を確認する場合:

```sh
pnpm install --frozen-lockfile
pnpm dev:web
```

Windowsデスクトップアプリをビルドする場合:

```powershell
pnpm install --frozen-lockfile
./scripts/download-ffmpeg.ps1
pnpm build
```

## ライセンス

EasyFT本体はApache License 2.0で提供します。依存するソフトウェアと同梱FFmpegのライセンスおよび配布条件は[THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES)を参照してください。
