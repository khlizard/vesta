# 開発

準備と起動は README の「開発」を参照。

## 同期フォルダに置くとき

このリポジトリを Dropbox などの同期フォルダに置く場合は、Rust のビルド出力を同期の外に出す。
`src-tauri/.cargo/config.toml`（git 管理外）に次のように書く。この設定は `src-tauri` の中で実行した cargo だけが読む。

```toml
[build]
target-dir = "C:/Users/<ユーザー名>/.cargo-target/vesta"
```

## 検証

```
npm run format:check   # 整形の確認（直すのは npm run format）
npm run typecheck
npm run lint
npm test
cd src-tauri
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

## リリース

1. `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`package.json` のバージョンをそろえて上げる
2. `CHANGELOG.md` に、その版の節（`## 0.1.1` など）と変更点を書く。これが Releases の説明と更新の説明になる
3. コミットして `v{版}` のタグを push する。GitHub Actions がビルドして Releases に公開する

手元から出すときは `scripts/release.ps1`（.NET が要る。[Velopack](https://velopack.io) の `vpk` は `dotnet-tools.json` で版を固定してあり、`scripts/vpk.ps1` が `dotnet tool restore` してから呼ぶ）。

```
$env:GITHUB_TOKEN = "<contents に書き込めるトークン>"
./scripts/release.ps1             # ビルド → パッケージ → Releases に公開
./scripts/release.ps1 -NoUpload   # build/velopack/releases に作るだけ
```

exe は `scripts/build-exe.ps1` でビルドする。Rust は依存ライブラリの場所（`C:\Users\<ユーザー名>\.cargo\...`）を exe に埋め込むので、このスクリプトがそれを固定の文字に置き換え、ユーザー名が残っていればビルドを失敗させる。配布する exe を `npm run tauri build` で直接作らない。

## 開発者の PC へ届ける（Release を出さずに）

Dropbox で同期している自分の PC（自宅・会社）のインストール版を、Release を出さずに最新にする。仕組みは [docs/spec/update.md](spec/update.md)「開発用の更新元」。

```
./scripts/dist-dev.ps1              # ビルド → Dropbox の .vesta\releases に置く → この PC に入れる
./scripts/dist-dev.ps1 -NoInstall   # Dropbox に置くだけ
./scripts/install-local.ps1         # この PC の exe だけを上書きする（パッケージを作らない）
```

- 初めての PC では、`<Dropbox>\.vesta\releases\Vesta-dev-Setup.exe` を一度実行する。以後はその PC の Vesta が新しい版を見つけて、ステータスバーに更新のボタンを出す
- 版は `0.1.2-dev.<日時>` のようになる（`package.json` の patch + 1）。`package.json` の版は上げなくてよい
- このビルドは `dev-feed` の feature 付き。公開するもの（`release.ps1`、CI）には付けない。Dropbox のフォルダのファイルを人に配らない
