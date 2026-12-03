# Vesta（avesta-tauri-tabbed-filer）

## やりたいこと

タブ型ファイラ "Avesta" を参考に、Tauri で作り直す。アプリの名前は Vesta（識別子 `io.github.khlizard.vesta`）

## 方針

- Avesta（C++/WTL）のコードは移植しない。挙動を仕様として取り出し、Rust と Web UI で作り直す
- シンプルな複数タブ型のファイラにする。使われない機能は足さない。そのかわり、設定ファイル（usr/*.xml）で変えられる範囲は広く保つ
- 仕様は `docs/spec/` が正。実装する前に該当する仕様を読み、仕様を変えたら先に `docs/spec/` を直す
- Avesta の挙動を確かめるときは `reference/Avestan/` を読む（git 管理外。なければ `git clone https://github.com/takechi/Avestan reference/Avestan`）
- Windows 専用。表示モードは詳細と縮小版、ペインは横並びだけ（多いときに2段に分けるオプションがある）
- 設定ファイルは Avesta と同じ XML 書式（`docs/spec/config.md`）
- コマンド名は Avesta と同じ（`Current.Go.Up` など）。メニュー、ツールバー、キー操作はすべて `src/commands/` のコマンドを通す

## 使うスキル

- Rust と Tauri の設定は `tauri-app`、WebView の中は `webview2-app` スキルに従う。作業を始める前に両方を読み込む

## 構成

| パス | 中身 |
|---|---|
| `src/` | フロントエンド（React + TypeScript + Vite、zustand） |
| `src-tauri/src/` | バックエンド（Rust、`windows` crate で Shell API を呼ぶ） |
| `src-tauri/resources/usr/` | 既定の設定ファイル |
| `docs/spec/` | 仕様（コマンドの一覧は `docs/spec/commands.md`） |
| `docs/development.md` | 同期フォルダでのビルド、検証、リリースの手順 |
| `docs/poc.md` | 技術検証の結果 |
| `docs/checklist.md` | 手動で確認する項目 |

## コマンド

| 目的 | コマンド |
|---|---|
| 開発用に起動 | `npm run tauri dev` |
| 配布物を作る（Velopack、公開しない） | `./scripts/release.ps1 -NoUpload` |
| 自宅・会社の PC へ届ける（Dropbox 経由、Release なし） | `./scripts/dist-dev.ps1`（この PC にも入れる） |
| インストール済みの Vesta を上書き（この PC だけ） | `./scripts/install-local.ps1` |
| リリース | `v{版}` タグを push（`.github/workflows/release.yml`）。手元からは `./scripts/release.ps1` |
| 整形 | `npm run format`（確認だけなら `npm run format:check`）。Rust は `src-tauri` の中で `cargo fmt` |
| 型チェック | `npm run typecheck` |
| lint | `npm run lint` |
| フロントのテスト | `npm test` |
| Rust のテスト | `src-tauri` の中で `cargo test` |
| Rust の lint | `src-tauri` の中で `cargo clippy --all-targets -- -D warnings` |

- cargo は `src-tauri` の中で実行する。`src-tauri/.cargo/config.toml`（ビルド出力の場所を変える設定。git 管理外）は、そこで実行したときだけ読まれる
- インストール済みの Vesta で確かめたいときは `./scripts/dist-dev.ps1`（ビルドして Dropbox の `.vesta\releases` に置き、この PC に入れる。ほかの PC は同期で届いた版に自分で更新する）。この PC だけなら `./scripts/install-local.ps1`（インストール先の exe を上書きする）。どちらも `dev-feed` の feature 付きで、公開版には使わない
- `npm run tauri dev` で起動したままソースを書き換えると、ホットリロードで状態が食い違うことがある。おかしいときは起動し直す

## 書き方

- Rust の Win32/COM 呼び出しは、モジュールの中に閉じ込める。Tauri のコマンドは薄くし、ロジックはテストできる関数に分ける
- 判断のロジック（タブの操作、開き方の表、ラベル、ステータスの文字、キーマップ）は、UI から切り離した純粋な関数にして vitest でテストする
- フロントの層：`src/model/`（純粋関数）← `src/api/`（backend の呼び出しと型）・`src/config/`（設定ファイルの型、設定のストア、使えない項目を落とす純粋関数）← `src/state/`（ストアと backend を使う処理）← `src/commands/`（コマンドの表、設定の項目を実行する処理）← `src/root/`（ルート）・`src/presenters/` ← `src/components/`
  - 層は、自分より左の層だけを import する（lint で止めている。テストは除く）。上の層が持つものが要るときは、引数で受け取る（例：`config/prune.ts` は、コマンドがあるかどうかの関数を受け取る）
  - **ルート（`src/root/`）が唯一の判断の場所。** いまのモード（`src/model/mode.ts`、仕様は `docs/spec/ui.md`「モード」）を見て、入力を受け付けるか・何をするかを決める。`window` に常に付けておくリスナー（キー、ポインタ、リサイズ）は `root/input.ts` だけに置く（ドラッグの間だけ付けるものは `components/pane/pointer.ts`）
  - **ビュー（`src/components/`）は受け身。** プレゼンタ（`src/presenters/`、ストア → 表示用の値の純粋関数）の結果を描き、起きたことを `dispatch`（`root/dispatch.ts`）へ送るだけ。ストアを書かない、backend を呼ばない、ほかの部品の DOM を探さない（lint で止めている）
  - ビューに持ってよい状態は、操作の途中だけの見た目（範囲選択の枠、ドラッグ中の線、入力途中の文字、メニューで選んでいる項目、表示範囲）。確定した結果は `dispatch` で送る
- COM はスレッドの種類に注意する。右クリックメニューとドラッグはメインスレッド、ファイル操作・クリップボード・「開く」はそれぞれ専用の STA スレッドで呼ぶ。どこで何を呼ぶかの表は `src-tauri/src/com.rs` の冒頭にある
