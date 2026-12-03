# インストールと自動更新

Velopack で配布し、GitHub Releases（https://github.com/khlizard/vesta ）から自動で更新する。

## インストール

- `Vesta-win-Setup.exe`（Velopack の Setup、x64）で入れる。インストールしない `Vesta-win-Portable.zip` も出す（こちらも同じように更新する）。ユーザーごとに `%LocalAppData%\Vesta\` へ入り、管理者権限は要らない
- WebView2 ランタイムが無い PC では、Setup が一緒に入れる
- デスクトップとスタートメニューにショートカットを作る
- 設定と状態（`%APPDATA%\io.github.khlizard.vesta\` の usr/ と var/）はインストール先と別なので、更新・再インストールで消えない
- パッケージ ID は `Vesta`。アプリの識別子（`io.github.khlizard.vesta`）と分ける（`%LocalAppData%\io.github.khlizard.vesta\` は WebView2 のデータ置き場で、アンインストールで消されないようにするため）

## 更新の流れ

1. 起動して少し後（5 秒）と、その後 6 時間ごとに、GitHub Releases に新しい版があるか調べる
2. あれば裏でダウンロードする（前の版との差分があれば差分だけ）
3. ダウンロードが済んだら、ステータスバーの左端に「Vesta {版} に更新」のボタンを出す
   - 押す（`System.Update`）：タブと設定を保存してから、更新して再起動する
   - 押さない：アプリを終了したときに更新する（次に起動したときは新しい版になっている）
4. 調べるのに失敗しても（オフラインなど）何も表示しない。次の機会に調べ直す

- 起動したときには更新を当てない。2 つ目の起動（`vesta.exe <フォルダ>` など）が更新を当てると、動いている Vesta を保存の前に止めてしまうため。前回ダウンロードして当てていない更新は、1 の確認でボタンに出す

- Velopack で入れていないとき（`npm run tauri dev` など）は、更新を調べない
- `System.Update` は Vesta だけのコマンド。更新が無いときは押せない

## リリース

- バージョンは `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`package.json` の3か所をそろえて上げる（SemVer）
- `CHANGELOG.md` に `## {版}` の節を書き、変更点を箇条書きにする。リリースはこの節を、パッケージの説明（Velopack の release notes）と GitHub の Release の本文に使う。節が無い・空ならリリースを止める
- `v{版}` のタグを push すると、GitHub Actions（`.github/workflows/release.yml`）がビルドして Releases に公開する
- 手元でも `scripts/release.ps1` で同じことができる（`GITHUB_TOKEN` に contents の書き込み権限のあるトークン）。`-NoUpload` で、公開せずに `build/velopack/releases/` に作るだけにする
- vpk（Velopack の CLI）は `dotnet-tools.json` で版を固定し、`scripts/vpk.ps1` から呼ぶ（CI は `dotnet tool restore`）。vpk と `src-tauri/Cargo.toml` の velopack は同じ版にする（インストールと更新のフックが両者の間でやりとりするため）。違えば `vpk.ps1` が止める

## 開発用の更新元（開発者の PC だけ）

GitHub に Release を出さずに、開発者の PC（Dropbox で同期している自宅・会社の PC）のインストール版を最新にする。公開版には入らない。

- cargo の feature `dev-feed` を付けたビルドだけが、GitHub Releases の代わりに Dropbox のフォルダ `<Dropbox>\.vesta\releases\` から更新を取る（Velopack の `FileSource`）。Dropbox の場所は、Dropbox アプリの `%LOCALAPPDATA%\Dropbox\info.json`（無ければ `%APPDATA%\Dropbox\info.json`）の `personal.path`、無ければ `business.path`
- 公開版のビルド（`release.ps1`、CI）には `dev-feed` を付けない。公開版の exe が利用者の Dropbox の設定を読みに行かないようにするため
- `scripts/dist-dev.ps1` を動かすと：
  1. 版を決める。`package.json` の版の patch を 1 つ上げ、ビルドした日時（UTC、年から秒まで）を付ける（`0.1.1` → `0.1.2-dev.20261203081450`）。作るたびに前より上の版になり、今の公開版より上、次の公開版より下になる
  2. `dev-feed` を付けてビルドする。版は環境変数 `VESTA_PACK_VERSION` で exe に入り、バージョン情報とログに出る
  3. `vpk pack --channel dev` でパッケージにする（`Vesta-dev-Setup.exe`、`releases.dev.json` など。差分は作らない）
  4. Dropbox のフォルダの中身を消してから置く。前の版は残さない。一覧の `releases.dev.json` は最後に置く（先に届くと、ほかの PC がまだ届いていないパッケージを取りに行く）。フォルダそのものは消さない（同期の途中は Dropbox が掴んでいる）
  5. この PC に入れる：インストール先から動いている Vesta を閉じ、`Vesta-dev-Setup.exe --silent` を実行する。`-NoInstall` で省く
- ほかの PC では、一度だけ `<Dropbox>\.vesta\releases\Vesta-dev-Setup.exe` を実行する（公開版の `win` チャネルから `dev` チャネルに入れ替える）。以後は自分で更新を見つける
- `dev-feed` のビルドの更新の流れ（上の「更新の流れ」との違い）
  - 確かめるのは起動の 20 秒後と、その後 10 分ごと（手元のフォルダを読むだけなので）
  - 同期の途中に当たっても、Velopack がパッケージの大きさとハッシュを確かめるので、壊れた版は入らない。失敗はログに 1 度だけ書き（同じ失敗は続けて書かない）、次の確認でやり直す。フォルダがまだ無いときも同じ
  - 終了したときには更新しない。ステータスバーのボタンでだけ更新する（`dist-dev.ps1` が Vesta を閉じてから Setup を動かすので、終了時の更新とぶつかるため）
- `dist-dev.ps1` の置いたファイルを人に配らない。配るのは CI で作った Releases のもの

## 手元の確認用の上書き

- どちらのスクリプトも、exe は `scripts/build-exe.ps1` で作る。ビルドした人の Windows のユーザー名が exe に入らないよう、埋め込まれるパス（ホーム、cargo の置き場所、リポジトリ、ビルド出力）を固定の文字に置き換え、できた exe にユーザー名が残っていれば失敗させる
- `scripts/install-local.ps1`：リリース版を `dev-feed` 付きでビルドし、インストール済みの `%LocalAppData%\Vesta\current\vesta.exe` を上書きする。Velopack のパッケージは作らず、バージョンも変えない。この PC だけで確かめるときに使う（ほかの PC にも届けるなら `dist-dev.ps1`）
- インストール先から起動している Vesta があれば（`scripts/close-vesta.ps1`。`dist-dev.ps1` も同じ）、ウィンドウを閉じて（タブと設定は保存される）終わるのを待ってから上書きする。10 秒で終わらなければ強制終了する。開発用の `tauri dev` のものは止めない
- Velopack でインストールしていない（`current\vesta.exe` が無い）ときは止める
